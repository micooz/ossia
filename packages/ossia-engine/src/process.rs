use crate::{failure, io_error};
use ossia_types::{AppError, ErrorCode, JobProgress};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tempfile::TempDir;

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Clone)]
pub struct RunContext {
    pub cancellation: Cancellation,
    /// Selected model service for this operation.
    pub model_service: Option<String>,
    /// Parameters for the selected audio transcription service.
    pub audio_options: Option<ossia_types::AudioOptions>,
    /// Per-operation optional banks. Standalone engine callers can supply a complete catalog instead.
    pub sound_banks: Option<std::collections::HashMap<&'static str, Result<PathBuf, &'static str>>>,
    /// Limit WAV output to the clipped playback timeline, including a short final fade.
    pub audio_excerpt: bool,
    /// Converter for MusicXML input and intermediates.
    pub musicxml_converter: Option<ossia_types::MusicXmlConverter>,
    /// Settings for converting MIDI to notation.
    pub midi_notation: Option<ossia_types::MidiNotation>,
    /// Title for a newly imported automatically notated score.
    pub notation_title: Option<String>,
    /// Installed Beat This! model directory resolved by the backend.
    pub beat_this_model_dir: Option<PathBuf>,
    /// Installed DuET model directory resolved by the backend.
    pub duet_model_dir: Option<PathBuf>,
    /// Fingerprint of the selected service configuration at submission.
    pub model_service_config: Option<ossia_types::ContentHash>,
    /// Deadline for the entire operation, including cache lock waits and all passes.
    deadline: Instant,
    started: Instant,
    progress: Arc<Mutex<Option<(JobProgress, Instant)>>>,
    stage: Arc<Mutex<Option<(String, Instant)>>>,
}
impl RunContext {
    pub fn new(timeout: Duration) -> Self {
        Self {
            cancellation: Cancellation::default(),
            model_service: None,
            audio_options: None,
            audio_excerpt: false,
            sound_banks: None,
            midi_notation: None,
            notation_title: None,
            beat_this_model_dir: None,
            duet_model_dir: None,
            musicxml_converter: None,
            model_service_config: None,
            deadline: Instant::now() + timeout,
            started: Instant::now(),
            progress: Arc::new(Mutex::new(None)),
            stage: Arc::new(Mutex::new(None)),
        }
    }
    /// Record elapsed time when a job enters a new execution stage.
    pub fn timing_stage(&self, phase: Option<&str>) {
        let now = Instant::now();
        let mut stage = self.stage.lock().unwrap_or_else(|e| e.into_inner());
        if stage
            .as_ref()
            .is_some_and(|(current, _)| Some(current.as_str()) == phase)
        {
            return;
        }
        if let Some((previous, started)) = stage.take() {
            let fields = serde_json::json!({"phase": previous, "durationMs": now.duration_since(started).as_millis() as u64}).to_string();
            tracing::info!(target: "ossia_diagnostics", event_name = "job.stage_finished", event_fields = fields.as_str());
        }
        *stage = phase.map(|name| (name.to_owned(), now));
    }

    /// Report a stage and optional stage-local counts, limiting frequent updates.
    pub fn report_progress(&self, phase: &str, counts: Option<(u32, u32)>) {
        self.timing_stage(Some(phase));
        let mut progress = self.progress.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let (completed, total) = counts.map_or((None, None), |(c, t)| (Some(c), Some(t)));
        let next = JobProgress {
            phase: phase.into(),
            completed,
            total,
            elapsed_ms: None,
            audio_transcription_reused: if phase == "reusing-audio-transcription" {
                Some(true)
            } else {
                progress
                    .as_ref()
                    .and_then(|(previous, _)| previous.audio_transcription_reused)
            },
        };
        if let Some((previous, at)) = progress.as_ref() {
            if previous == &next
                || (previous.phase == phase
                    && now.duration_since(*at) < Duration::from_millis(200)
                    && completed != total)
            {
                return;
            }
        }
        *progress = Some((next, now));
    }

    /// Read the latest progress snapshot.
    pub fn progress(&self) -> Option<JobProgress> {
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|(p, _)| {
                let mut progress = p.clone();
                progress.elapsed_ms =
                    Some(self.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64);
                progress
            })
    }

    pub fn check(&self) -> Result<(), AppError> {
        if self.cancellation.is_cancelled() {
            Err(AppError::new(
                ErrorCode::Cancelled,
                "engine operation cancelled",
            ))
        } else if Instant::now() >= self.deadline {
            Err(failure("timeout", "engine operation timed out"))
        } else {
            Ok(())
        }
    }
}
impl Default for RunContext {
    fn default() -> Self {
        Self::new(Duration::from_secs(180))
    }
}

pub(crate) struct Scratch(pub TempDir);
impl Scratch {
    pub fn new(root: &Path) -> Result<Self, AppError> {
        fs::create_dir_all(root).map_err(io_error)?;
        let dir = tempfile::Builder::new()
            .prefix("ossia-engine-")
            .tempdir_in(root)
            .map_err(io_error)?;
        for name in ["home", "cache", "tmp"] {
            fs::create_dir(dir.path().join(name)).map_err(io_error)?;
        }
        #[cfg(windows)]
        write_fontconfig(dir.path())?;
        Ok(Self(dir))
    }
    pub fn path(&self) -> &Path {
        self.0.path()
    }
    #[cfg(windows)]
    fn fontconfig(&self) -> PathBuf {
        self.path().join("fonts.conf")
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
}

pub(crate) struct Output {
    pub success: bool,
    pub log: String,
}

pub(crate) fn run(
    program: &Path,
    prefix: &[String],
    args: &[&str],
    scratch: &Scratch,
    log_root: Option<&Path>,
    context: &RunContext,
) -> Result<Output, AppError> {
    context.check()?;
    let tool = match program.file_stem().and_then(|name| name.to_str()) {
        Some("lilypond") => "lilypond",
        Some("convert-ly") => "convert-ly",
        Some("musicxml2ly") => "musicxml2ly",
        _ => "engine-tool",
    };
    let started = Instant::now();
    let fields = serde_json::json!({"tool":tool}).to_string();
    tracing::debug!(target: "ossia_diagnostics", event_name = "engine.started", event_fields = fields.as_str());
    let mut builder = tempfile::Builder::new();
    builder.prefix("engine-").suffix(".log");
    let log_file = match log_root {
        Some(root) => builder
            .tempfile_in(root)
            .or_else(|_| builder.tempfile_in(scratch.path())),
        None => builder.tempfile_in(scratch.path()),
    }
    .map_err(io_error)?;
    let log_path = log_file.path();
    let log = log_file.reopen().map_err(io_error)?;
    let program = executable_path(program);
    let mut command = Command::new(program);
    command
        .args(prefix)
        .args(args)
        .current_dir(scratch.path())
        .env("HOME", scratch.path().join("home"))
        .env("USERPROFILE", scratch.path().join("home"))
        .env("XDG_CACHE_HOME", scratch.path().join("cache"))
        .env("TMPDIR", scratch.path().join("tmp"))
        .env("TMP", scratch.path().join("tmp"))
        .env("TEMP", scratch.path().join("tmp"))
        .env("GUILE_AUTO_COMPILE", "0")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("LC_ALL", "C.UTF-8")
        .env("LANG", "C.UTF-8")
        .env_remove("GUILE_LOAD_PATH")
        .env_remove("GUILE_LOAD_COMPILED_PATH")
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(io_error)?)
        .stderr(log);
    #[cfg(windows)]
    command.env("FONTCONFIG_FILE", scratch.fontconfig());
    let mut tree = ossia_process::ProcessTree::spawn(&mut command).map_err(|_| {
        let fields = serde_json::json!({"tool":tool,"phase":"spawn"}).to_string();
        tracing::error!(target: "ossia_diagnostics", event_name = "engine.failed", event_fields = fields.as_str());
        failure("spawn", "cannot start engine tool")
    })?;
    loop {
        if let Err(error) = context.check() {
            let phase = if error.code == ErrorCode::Cancelled {
                "cancelled"
            } else {
                "timeout"
            };
            let fields = serde_json::json!({"tool":tool,"phase":phase,"errorCode":error.code,"durationMs":started.elapsed().as_millis() as u64}).to_string();
            tracing::warn!(target: "ossia_diagnostics", event_name = "engine.interrupted", event_fields = fields.as_str());
            return Err(error);
        }
        if fs::metadata(log_path).map_err(io_error)?.len() > 16 * 1024 * 1024 {
            let fields = serde_json::json!({"tool":tool,"phase":"output-limit"}).to_string();
            tracing::warn!(target: "ossia_diagnostics", event_name = "engine.failed", event_fields = fields.as_str());
            return Err(failure("output-limit", "engine log exceeded 16 MiB"));
        }
        if let Some(status) = tree.try_wait().map_err(io_error)? {
            let fields = serde_json::json!({"tool":tool,"success":status.success(),"exitCode":status.code(),"durationMs":started.elapsed().as_millis() as u64}).to_string();
            if status.success() {
                tracing::debug!(target: "ossia_diagnostics", event_name = "engine.finished", event_fields = fields.as_str());
            } else {
                tracing::warn!(target: "ossia_diagnostics", event_name = "engine.finished", event_fields = fields.as_str());
            }
            // A successful parent may still leave descendants holding files open.
            tree.terminate();
            let bytes = fs::read(log_path).map_err(io_error)?;
            return Ok(Output {
                success: status.success(),
                log: String::from_utf8_lossy(&bytes).into_owned(),
            });
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(windows)]
fn write_fontconfig(root: &Path) -> Result<(), AppError> {
    let windows = std::env::var_os("WINDIR")
        .or_else(|| std::env::var_os("SystemRoot"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut directories = vec![windows.join("Fonts")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        directories.push(PathBuf::from(local).join("Microsoft/Windows/Fonts"));
    }
    let directories = directories
        .into_iter()
        .filter(|path| path.is_dir())
        .map(|path| {
            format!(
                "  <dir>{}</dir>\n",
                xml_escape(&path.to_string_lossy().replace('\\', "/"))
            )
        })
        .collect::<String>();
    let config = format!(
        "<?xml version=\"1.0\"?>\n\
         <!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n\
         <fontconfig>\n\
         {directories}  <cachedir prefix=\"xdg\">fontconfig</cachedir>\n\
         </fontconfig>\n"
    );
    fs::write(root.join("fonts.conf"), config).map_err(io_error)
}

#[cfg(windows)]
fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn executable_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = text.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    path.to_path_buf()
}

pub(crate) fn tool_path(root: &Path, relative: &str) -> Result<PathBuf, AppError> {
    let p = crate::cache::confined(root, relative)?;
    if !p.is_file() {
        return Err(failure("missing-tool", "engine tool is missing"));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "subprocess fixture for temporary process logs"]
    fn fixture_process_log() {
        fs::write("ready", b"ready").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        println!("process-log-test");
    }

    #[test]
    fn process_log_uses_log_directory_and_is_removed() {
        let root = tempfile::tempdir().unwrap();
        let scratch = Scratch::new(root.path()).unwrap();
        let logs = root.path().join("logs");
        fs::create_dir(&logs).unwrap();
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                run(
                    &std::env::current_exe().unwrap(),
                    &[],
                    &[
                        "--ignored",
                        "--exact",
                        "process::tests::fixture_process_log",
                        "--nocapture",
                    ],
                    &scratch,
                    Some(&logs),
                    &RunContext::new(Duration::from_secs(5)),
                )
            });
            let deadline = Instant::now() + Duration::from_secs(3);
            while !scratch.path().join("ready").exists() {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(fs::read_dir(&logs).unwrap().count(), 1);
            assert!(!scratch.path().join("process.log").exists());
            assert!(worker
                .join()
                .unwrap()
                .unwrap()
                .log
                .contains("process-log-test"));
            assert_eq!(fs::read_dir(&logs).unwrap().count(), 0);
        });
    }

    #[test]
    fn unavailable_log_directory_does_not_block_engine() {
        let root = tempfile::tempdir().unwrap();
        let scratch = Scratch::new(root.path()).unwrap();
        let missing = root.path().join("missing");
        let output = run(
            &std::env::current_exe().unwrap(),
            &[],
            &[
                "--ignored",
                "--exact",
                "process::tests::fixture_process_log",
                "--nocapture",
            ],
            &scratch,
            Some(&missing),
            &RunContext::new(Duration::from_secs(5)),
        )
        .unwrap();
        assert!(output.success);
        assert!(output.log.contains("process-log-test"));
        assert!(!missing.exists());
    }

    #[test]
    fn engine_executable_paths_do_not_use_windows_verbatim_prefixes() {
        #[cfg(windows)]
        {
            assert_eq!(
                executable_path(Path::new(r"\\?\E:\engine\bin\lilypond.exe")),
                PathBuf::from(r"E:\engine\bin\lilypond.exe")
            );
            assert_eq!(
                executable_path(Path::new(r"\\?\UNC\server\share\bin\lilypond.exe")),
                PathBuf::from(r"\\server\share\bin\lilypond.exe")
            );
        }
        #[cfg(not(windows))]
        assert_eq!(
            executable_path(Path::new("/engine/bin/lilypond")),
            PathBuf::from("/engine/bin/lilypond")
        );
    }

    #[cfg(windows)]
    #[test]
    fn scratch_fontconfig_uses_system_fonts_and_isolated_cache() {
        let root = tempfile::tempdir().unwrap();
        let scratch = Scratch::new(root.path()).unwrap();
        let config = fs::read_to_string(scratch.fontconfig()).unwrap();

        assert!(config.contains("<dir>"));
        assert!(config.contains("<cachedir prefix=\"xdg\">fontconfig</cachedir>"));
        assert!(scratch.path().join("cache").is_dir());
    }

    #[cfg(windows)]
    #[test]
    fn subprocesses_receive_the_scratch_fontconfig() {
        let root = tempfile::tempdir().unwrap();
        let scratch = Scratch::new(root.path()).unwrap();
        let output = run(
            &std::env::current_exe().unwrap(),
            &[],
            &[
                "--ignored",
                "--exact",
                "process::tests::fixture_fontconfig",
                "--nocapture",
            ],
            &scratch,
            None,
            &RunContext::new(Duration::from_secs(5)),
        )
        .unwrap();

        assert!(output.success, "{}", output.log);
        assert!(output.log.contains("fontconfig-ok"), "{}", output.log);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "subprocess fixture invoked by fontconfig regression"]
    fn fixture_fontconfig() {
        let configured = PathBuf::from(
            std::env::var_os("FONTCONFIG_FILE").expect("FONTCONFIG_FILE should be present"),
        );
        let expected = std::env::current_dir().unwrap().join("fonts.conf");
        assert_eq!(configured, expected);
        assert!(fs::read_to_string(expected)
            .unwrap()
            .contains("<cachedir prefix=\"xdg\">fontconfig</cachedir>"));
        println!("fontconfig-ok");
    }

    #[test]
    #[ignore = "subprocess fixture invoked by process-tree regression"]
    fn fixture_parent() {
        let mode = fs::read_to_string("mode").unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "process::tests::fixture_grandchild"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        fs::write("descendant.pid", child.id().to_string()).unwrap();
        let start = Instant::now();
        while !Path::new("ready").exists() {
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::sleep(Duration::from_millis(5));
        }
        match mode.as_str() {
            "normal" => {}
            "crash" => panic!("intentional fixture crash"),
            _ => {
                let _ = child.wait();
            }
        }
    }
    #[test]
    #[ignore = "subprocess fixture invoked by process-tree regression"]
    fn fixture_grandchild() {
        fs::write("ready", b"ready").unwrap();
        std::thread::sleep(Duration::from_secs(10));
    }

    fn alive(pid: u32) -> bool {
        #[cfg(unix)]
        unsafe {
            libc::kill(pid as i32, 0) == 0
        }
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::{
                Foundation::CloseHandle,
                System::Threading::{
                    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
                },
            };
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return false;
            }
            let mut code = 0;
            let ok = GetExitCodeProcess(handle, &mut code) != 0;
            CloseHandle(handle);
            ok && code == 259
        }
    }

    #[test]
    fn process_trees_are_reaped_on_success_crash_timeout_and_cancel() {
        for mode in ["normal", "crash", "timeout", "cancel"] {
            let root = tempfile::tempdir().unwrap();
            let scratch = Scratch::new(root.path()).unwrap();
            fs::write(scratch.path().join("mode"), mode).unwrap();
            let context = RunContext::new(if mode == "timeout" {
                Duration::from_millis(500)
            } else {
                Duration::from_secs(5)
            });
            let canceller = if mode == "cancel" {
                let token = context.cancellation.clone();
                let ready = scratch.path().join("ready");
                Some(std::thread::spawn(move || {
                    let start = Instant::now();
                    while !ready.exists() && start.elapsed() < Duration::from_secs(3) {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    token.cancel();
                }))
            } else {
                None
            };
            let output = run(
                &std::env::current_exe().unwrap(),
                &[],
                &[
                    "--ignored",
                    "--exact",
                    "process::tests::fixture_parent",
                    "--nocapture",
                ],
                &scratch,
                None,
                &context,
            );
            if let Some(thread) = canceller {
                thread.join().unwrap();
            }
            match mode {
                "normal" => assert!(output.unwrap().success),
                "crash" => assert!(!output.unwrap().success),
                "cancel" => assert_eq!(output.err().unwrap().code, ErrorCode::Cancelled),
                _ => assert_eq!(output.err().unwrap().detail.unwrap()["reason"], "timeout"),
            }
            let pid = fs::read_to_string(scratch.path().join("descendant.pid"))
                .unwrap()
                .parse()
                .unwrap();
            let start = Instant::now();
            while alive(pid) && start.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(!alive(pid), "descendant {pid} survived {mode}");
            drop(scratch);
            #[cfg(not(windows))]
            assert!(fs::read_dir(root.path()).unwrap().next().is_none());
        }
    }
}
