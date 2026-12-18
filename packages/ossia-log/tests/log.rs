use super::{files::append_locked_at, *};
use std::fs::OpenOptions;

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
        event(
            "warn",
            "http.response",
            json!({"status":500,"operation":"edit","secret":"do-not-log"}),
        );
    });
    with_request(Some("request-second".into()), || {
        event(
            "warn",
            "http.response",
            json!({"status":500,"operation":"edit"}),
        );
    });
    for id in ["poll-a", "poll-b"] {
        event(
            "warn",
            "http.response",
            json!({"status":404,"operation":"job-status","requestId":id}),
        );
    }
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
    let records: Vec<Value> = data
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(records
        .iter()
        .any(|r| r["event"] == "http.response" && r["requestId"] == "request-example"));
    assert!(records
        .iter()
        .any(|r| r["event"] == "http.response" && r["requestId"] == "request-second"));
    assert!(!data.contains("do-not-log"));
    assert!(data.contains("poll-a"));
    assert!(!data.contains("poll-b"));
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
    let event: Value =
        serde_json::from_slice(&fs::read(directory.join("ossia-2026-12-01.0001.jsonl")).unwrap())
            .unwrap();
    assert_eq!(event["event"], "test");
}

#[test]
fn dated_logs_keep_fourteen_utc_days() {
    let home = tempfile::tempdir().unwrap();
    let directory = ensure_directory(home.path()).unwrap();
    fs::write(directory.join("relaunch.log"), b"keep").unwrap();
    fs::write(directory.join("ossia.jsonl"), b"legacy").unwrap();
    for day in 1..=16 {
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        append_locked_at(&directory, &json!({"day":day}), date).unwrap();
    }
    for day in 1..=16 {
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

#[test]
fn relaunch_log_is_limited_before_reuse() {
    let home = tempfile::tempdir().unwrap();
    let path = prepare_relaunch_log(home.path()).unwrap();
    let file = OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(MAX_SIZE).unwrap();
    drop(file);
    assert_eq!(prepare_relaunch_log(home.path()).unwrap(), path);
    assert_eq!(fs::metadata(path).unwrap().len(), 0);
}

#[test]
fn reports_write_failures_on_flush_after_recovery() {
    const VARIABLE: &str = "OSSIA_TEST_LOG_FAILURE_HOME";
    if let Some(home) = std::env::var_os(VARIABLE) {
        let home = PathBuf::from(home);
        init(&home, "test");
        let lock = home.join("logs/.ossia.lock");
        fs::create_dir(&lock).unwrap();
        event("info", "test.lost", json!({}));
        flush();
        fs::remove_dir(lock).unwrap();
        flush();
        let text = fs::read_to_string(home.join("logs").join(format!(
            "ossia-{}.0000.jsonl",
            chrono::Utc::now().date_naive()
        )))
        .unwrap();
        let record: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(record["event"], "diagnostics.dropped");
        assert_eq!(record["count"], 1);
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let name = format!(
        "{}::reports_write_failures_on_flush_after_recovery",
        module_path!().split_once("::").unwrap().1
    );
    assert!(std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &name])
        .env(VARIABLE, home.path())
        .status()
        .unwrap()
        .success());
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

#[test]
fn size_budget_counts_the_incoming_line_and_ignores_unrelated_logs() {
    let home = tempfile::tempdir().unwrap();
    let dir = ensure_directory(home.path()).unwrap();
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
    for n in 0..5 {
        let path = dir.join(format!("ossia-2026-12-18.{n:04}.jsonl"));
        fs::File::create(path).unwrap().set_len(MAX_SIZE).unwrap();
    }
    let other = dir.join("ossia-2026-1-1.0000.jsonl");
    fs::write(&other, b"keep").unwrap();
    append_locked_at(&dir, &json!({"event":"test"}), date).unwrap();
    assert!(!dir.join("ossia-2026-12-18.0000.jsonl").exists());
    assert!(dir.join("ossia-2026-12-18.0001.jsonl").exists());
    assert!(dir.join("ossia-2026-12-18.0005.jsonl").exists());
    assert!(other.exists());
}
