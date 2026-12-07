//! Local, bounded diagnostic event recording.
use fs2::FileExt;
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, SyncSender},
        Arc, OnceLock,
    },
    time::Duration,
};

const MAX_SIZE: u64 = 5 * 1024 * 1024;
static LOGGER: OnceLock<Logger> = OnceLock::new();
thread_local! { static REQUEST_ID: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) }; }
thread_local! { static JOB_ID: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) }; }

pub(crate) fn with_job<T>(job_id: String, f: impl FnOnce() -> T) -> T {
    struct Reset(Option<String>);
    impl Drop for Reset {
        fn drop(&mut self) {
            JOB_ID.with(|id| *id.borrow_mut() = self.0.take());
        }
    }
    let previous = JOB_ID.with(|id| id.replace(Some(job_id)));
    let _reset = Reset(previous);
    f()
}

/// Run synchronous work with a request identifier for diagnostic events.
pub fn with_request<T>(request_id: Option<String>, f: impl FnOnce() -> T) -> T {
    struct Reset(Option<String>);
    impl Drop for Reset {
        fn drop(&mut self) {
            REQUEST_ID.with(|id| *id.borrow_mut() = self.0.take());
        }
    }
    let previous = REQUEST_ID.with(|id| id.replace(request_id));
    let _reset = Reset(previous);
    f()
}

/// Return the current synchronous request context.
pub fn request_id() -> Option<String> {
    REQUEST_ID.with(|id| id.borrow().clone())
}

pub(crate) fn rpc_source() -> crate::RpcSource {
    match LOGGER.get().map(|logger| logger.role) {
        Some("mcp") => crate::RpcSource::Mcp,
        Some("desktop") => crate::RpcSource::Desktop,
        Some("backend") => crate::RpcSource::Backend,
        _ => crate::RpcSource::Cli,
    }
}

struct Logger {
    sender: SyncSender<Message>,
    dropped: Arc<AtomicU64>,
    role: &'static str,
    session: String,
    debug: bool,
}

enum Message {
    Event(Value),
    Flush(mpsc::Sender<()>),
}

/// Start recording events for this process. Failure leaves the application usable.
pub fn init(home: &Path, role: &'static str) {
    let level = std::env::var("OSSIA_LOG").unwrap_or_default();
    if level == "off" || LOGGER.get().is_some() {
        return;
    }
    let directory = home.join("logs");
    if prepare_directory(home, &directory).is_err() {
        return;
    }
    let (sender, receiver) = mpsc::sync_channel::<Message>(1024);
    let dropped = Arc::new(AtomicU64::new(0));
    let worker_dropped = dropped.clone();
    let session = uuid::Uuid::new_v4().to_string();
    let worker_session = session.clone();
    std::thread::spawn(move || {
        while let Ok(message) = receiver.recv() {
            let event = match message {
                Message::Event(event) => event,
                Message::Flush(done) => {
                    let _ = done.send(());
                    continue;
                }
            };
            let lost = worker_dropped.swap(0, Ordering::Relaxed);
            if lost > 0 && append(&directory, &json!({"timestamp": chrono::Utc::now().to_rfc3339(), "level":"warn", "event":"diagnostics.dropped", "count":lost, "role":role, "sessionId":worker_session, "version":env!("CARGO_PKG_VERSION")})).is_err() {
                worker_dropped.fetch_add(lost, Ordering::Relaxed);
            }
            if append(&directory, &event).is_err() {
                worker_dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
    let _ = LOGGER.set(Logger {
        sender,
        dropped,
        role,
        session,
        debug: level == "debug",
    });
    use tracing_subscriber::prelude::*;
    let _ = tracing::subscriber::set_global_default(
        tracing_subscriber::registry().with(DiagnosticLayer),
    );
}

struct DiagnosticLayer;

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for DiagnosticLayer {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        if event.metadata().target() != "ossia_diagnostics" {
            return;
        }
        #[derive(Default)]
        struct Fields {
            name: Option<String>,
            fields: Option<Value>,
        }
        impl tracing::field::Visit for Fields {
            fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
                match field.name() {
                    "event_name" => self.name = Some(value.to_owned()),
                    "event_fields" => self.fields = serde_json::from_str(value).ok(),
                    _ => {}
                }
            }
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                if field.name() == "event_fields" {
                    self.fields = serde_json::from_str(&format!("{value:?}")).ok();
                }
            }
        }
        let mut fields = Fields::default();
        event.record(&mut fields);
        if let (Some(name), Some(fields)) = (fields.name, fields.fields) {
            enqueue(event.metadata().level().as_str(), &name, fields);
        }
    }
}

/// Record a diagnostic event. Callers supply only safe, explicitly selected fields.
pub fn event(level: &'static str, name: &'static str, mut fields: Value) {
    if level == "warn"
        && matches!(
            name,
            "http.response" | "ipc.operation" | "http.rejected" | "watch.error"
        )
    {
        static RECENT: OnceLock<
            std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, u64)>>,
        > = OnceLock::new();
        let operation = fields
            .get("operation")
            .and_then(Value::as_str)
            .unwrap_or("other");
        let status = fields.get("status").and_then(Value::as_u64).unwrap_or(0);
        let phase = fields.get("phase").and_then(Value::as_str).unwrap_or("");
        let code = fields
            .get("errorCode")
            .and_then(Value::as_str)
            .unwrap_or("");
        let key = format!("{name}:{operation}:{status}:{phase}:{code}");
        let mut recent = RECENT
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let now = std::time::Instant::now();
        if recent.len() > 256 {
            recent.retain(|_, (time, _)| now.duration_since(*time) < Duration::from_secs(30));
        }
        if let Some((at, suppressed)) = recent.get_mut(&key) {
            if now.duration_since(*at) < Duration::from_secs(30) {
                *suppressed += 1;
                return;
            }
            if let Some(object) = fields.as_object_mut() {
                object.insert("suppressed".into(), (*suppressed).into());
            }
        }
        recent.insert(key, (now, 0));
    }
    let fields = fields.to_string();
    match level {
        "debug" => {
            tracing::debug!(target: "ossia_diagnostics", event_name = name, event_fields = fields.as_str())
        }
        "warn" => {
            tracing::warn!(target: "ossia_diagnostics", event_name = name, event_fields = fields.as_str())
        }
        "error" => {
            tracing::error!(target: "ossia_diagnostics", event_name = name, event_fields = fields.as_str())
        }
        _ => {
            tracing::info!(target: "ossia_diagnostics", event_name = name, event_fields = fields.as_str())
        }
    }
}

fn enqueue(level: &str, name: &str, fields: Value) {
    let Some(logger) = LOGGER.get() else {
        return;
    };
    if level.eq_ignore_ascii_case("debug") && !logger.debug {
        return;
    }
    let mut record = json!({"timestamp":chrono::Utc::now().to_rfc3339(), "level":level.to_ascii_lowercase(), "event":name, "role":logger.role, "version":env!("CARGO_PKG_VERSION"), "sessionId":logger.session});
    if let (Some(target), Some(fields)) = (record.as_object_mut(), fields.as_object()) {
        if let Some(request_id) = request_id() {
            target.insert("requestId".into(), request_id.into());
        }
        if let Some(job_id) = JOB_ID.with(|id| id.borrow().clone()) {
            target.insert("jobId".into(), job_id.into());
        }
        for (key, value) in fields {
            if matches!(
                key.as_str(),
                "requestId"
                    | "instanceId"
                    | "documentId"
                    | "jobId"
                    | "kind"
                    | "preview"
                    | "state"
                    | "phase"
                    | "errorCode"
                    | "durationMs"
                    | "operation"
                    | "source"
                    | "status"
                    | "mode"
                    | "action"
                    | "failure"
                    | "format"
                    | "tool"
                    | "success"
                    | "exitCode"
                    | "channel"
                    | "suppressed"
            ) {
                target.insert(key.clone(), value.clone());
            }
        }
    }
    if logger.sender.try_send(Message::Event(record)).is_err() {
        logger.dropped.fetch_add(1, Ordering::Relaxed);
    }
}

fn prepare_directory(home: &Path, directory: &Path) -> io::Result<()> {
    fs::create_dir_all(home)?;
    match fs::create_dir(directory) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let meta = fs::symlink_metadata(directory)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(io::Error::other("invalid diagnostic directory"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(windows)]
    secure_windows_directory(directory)?;
    Ok(())
}

#[cfg(windows)]
fn secure_windows_directory(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::{
            Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, SetFileSecurityW,
            DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
        },
    };
    let descriptor = crate::ipc::current_user_descriptor().map_err(io::Error::other)?;
    let inherited = descriptor
        .to_string_lossy()
        .replace("(A;;GA;;;", "(A;OICI;GA;;;");
    let inherited = widestring::U16CString::from_str(inherited).map_err(io::Error::other)?;
    let path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        let mut security = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            inherited.as_ptr(),
            1,
            &mut security,
            std::ptr::null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let result = SetFileSecurityW(
            path.as_ptr(),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            security,
        );
        let error = if result == 0 {
            Some(io::Error::last_os_error())
        } else {
            None
        };
        LocalFree(security.cast());
        if let Some(error) = error {
            return Err(error);
        }
    }
    Ok(())
}

/// Create and return the diagnostic log directory.
pub fn ensure_directory(home: &Path) -> io::Result<PathBuf> {
    let directory = home.join("logs");
    prepare_directory(home, &directory)?;
    Ok(directory)
}

fn open_file(path: &Path) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.create(true).read(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() || fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(io::Error::other("invalid diagnostic file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

fn append(directory: &Path, event: &Value) -> io::Result<()> {
    let lock = open_file(&directory.join(".ossia.lock"))?;
    lock.lock_exclusive()?;
    let result = append_locked(directory, event);
    let _ = FileExt::unlock(&lock);
    result
}

fn append_locked(directory: &Path, event: &Value) -> io::Result<()> {
    append_locked_at(directory, event, chrono::Utc::now().date_naive())
}

fn append_locked_at(directory: &Path, event: &Value, date: chrono::NaiveDate) -> io::Result<()> {
    let mut data = serde_json::to_vec(event)?;
    data.push(b'\n');
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(stem) = name
            .strip_prefix("ossia-")
            .and_then(|s| s.strip_suffix(".jsonl"))
        else {
            continue;
        };
        let Some((day, sequence)) = stem.rsplit_once('.') else {
            continue;
        };
        let (Ok(day), Ok(number)) = (
            chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d"),
            sequence.parse::<u32>(),
        ) else {
            continue;
        };
        if format!("{number:04}") != sequence {
            continue;
        }
        files.push((day, number, entry.path()));
    }
    files.sort_unstable();
    let mut number = files
        .iter()
        .filter(|(day, _, _)| *day == date)
        .map(|(_, number, _)| *number)
        .max()
        .unwrap_or(0);
    let mut path = directory.join(format!("ossia-{date}.{number:04}.jsonl"));
    let mut file = open_file(&path)?;
    if file.metadata()?.len() + data.len() as u64 > MAX_SIZE {
        number = number
            .checked_add(1)
            .ok_or_else(|| io::Error::other("log sequence overflow"))?;
        path = directory.join(format!("ossia-{date}.{number:04}.jsonl"));
        file = open_file(&path)?;
    }
    if !files.iter().any(|(_, _, existing)| *existing == path) {
        files.push((date, number, path.clone()));
    }
    files.sort_unstable();
    while files.len() > 5 {
        let index = files
            .iter()
            .position(|(_, _, candidate)| *candidate != path)
            .ok_or_else(|| io::Error::other("no removable log file"))?;
        let (_, _, old) = files.remove(index);
        fs::remove_file(old)?;
    }
    file.write_all(&data)
}

/// Give the writer a bounded opportunity to persist queued events.
pub fn flush() {
    if let Some(logger) = LOGGER.get() {
        let (sender, receiver) = mpsc::channel();
        let deadline = std::time::Instant::now() + Duration::from_millis(250);
        let mut message = Message::Flush(sender);
        loop {
            match logger.sender.try_send(message) {
                Ok(()) => break,
                Err(mpsc::TrySendError::Disconnected(_)) => return,
                Err(mpsc::TrySendError::Full(pending)) => {
                    if std::time::Instant::now() >= deadline {
                        return;
                    }
                    message = pending;
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
        let _ =
            receiver.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_process_writer() {
        const VARIABLE: &str = "OSSIA_TEST_LOG_DIRECTORY";
        if let Some(directory) = std::env::var_os(VARIABLE) {
            let directory = PathBuf::from(directory);
            for index in 0..100 {
                append(&directory, &json!({"index":index})).unwrap();
            }
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let directory = ensure_directory(home.path()).unwrap();
        let executable = std::env::current_exe().unwrap();
        let test_name = format!(
            "{}::concurrent_process_writer",
            module_path!().split_once("::").unwrap().1
        );
        let mut children: Vec<_> = (0..4)
            .map(|_| {
                std::process::Command::new(&executable)
                    .args(["--exact", &test_name])
                    .env(VARIABLE, &directory)
                    .spawn()
                    .unwrap()
            })
            .collect();
        for child in &mut children {
            assert!(child.wait().unwrap().success());
        }
        let text = fs::read_to_string(directory.join(format!(
            "ossia-{}.0000.jsonl",
            chrono::Utc::now().date_naive()
        )))
        .unwrap();
        let records: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(records.len(), 400);
    }

    #[test]
    fn tracing_events_are_written_with_request_context() {
        let home = tempfile::tempdir().unwrap();
        init(home.path(), "test");
        with_request(Some("request-example".into()), || {
            event("info", "test.event", json!({"jobId":"job-example"}));
        });
        flush();
        let data = fs::read_to_string(home.path().join("logs").join(format!(
            "ossia-{}.0000.jsonl",
            chrono::Utc::now().date_naive()
        )))
        .unwrap();
        let record: Value = serde_json::from_str(data.lines().next().unwrap()).unwrap();
        assert_eq!(record["event"], "test.event");
        assert_eq!(record["requestId"], "request-example");
        assert_eq!(record["jobId"], "job-example");
        assert_eq!(record["role"], "test");
    }

    #[test]
    fn rotates_and_preserves_json_records() {
        let home = tempfile::tempdir().unwrap();
        let directory = home.path().join("logs");
        prepare_directory(home.path(), &directory).unwrap();
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let active = directory.join("ossia-2026-12-01.0000.jsonl");
        drop(open_file(&active).unwrap());
        let file = OpenOptions::new().write(true).open(&active).unwrap();
        file.set_len(MAX_SIZE).unwrap();
        drop(file);
        append_locked_at(&directory, &json!({"event":"test"}), date).unwrap();
        assert_eq!(fs::metadata(&active).unwrap().len(), MAX_SIZE);
        let event: Value = serde_json::from_slice(
            &fs::read(directory.join("ossia-2026-12-01.0001.jsonl")).unwrap(),
        )
        .unwrap();
        assert_eq!(event["event"], "test");
    }

    #[test]
    fn dated_logs_keep_five_files_across_days() {
        let home = tempfile::tempdir().unwrap();
        let directory = ensure_directory(home.path()).unwrap();
        fs::write(directory.join("relaunch.log"), b"keep").unwrap();
        fs::write(directory.join("ossia.jsonl"), b"legacy").unwrap();
        for day in 1..=7 {
            let date = chrono::NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
            append_locked_at(&directory, &json!({"day":day}), date).unwrap();
        }
        for day in 1..=7 {
            assert_eq!(
                directory
                    .join(format!("ossia-2026-12-{day:02}.0000.jsonl"))
                    .exists(),
                day >= 3
            );
        }
        assert!(directory.join("relaunch.log").exists());
        assert!(directory.join("ossia.jsonl").exists());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_log_file() {
        use std::os::unix::fs::symlink;
        let home = tempfile::tempdir().unwrap();
        let directory = home.path().join("logs");
        prepare_directory(home.path(), &directory).unwrap();
        let target = home.path().join("target");
        fs::write(&target, b"unchanged").unwrap();
        symlink(
            &target,
            directory.join(format!(
                "ossia-{}.0000.jsonl",
                chrono::Utc::now().date_naive()
            )),
        )
        .unwrap();
        assert!(append(&directory, &json!({"event":"test"})).is_err());
        assert_eq!(fs::read(target).unwrap(), b"unchanged");
    }
}
