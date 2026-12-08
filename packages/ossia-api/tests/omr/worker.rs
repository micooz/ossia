use super::super::{process::ProcessConfig, queue::Queue};
use super::*;
use ossia_types::{ContentHash, OmrSourceFormat};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, time::Instant};

#[test]
fn worker_lifecycle_is_recorded_in_shared_diagnostics() {
    const VARIABLE: &str = "OSSIA_TEST_API_DIAGNOSTIC_HOME";
    if let Some(home) = std::env::var_os(VARIABLE) {
        let home = PathBuf::from(home);
        ossia_log::init(&home, "api");
        mock_audiveris_runs_through_the_worker();
        ossia_log::flush();
        let log = fs::read_dir(home.join("logs"))
            .unwrap()
            .filter_map(|entry| entry.ok())
            .find(|entry| {
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "jsonl")
            })
            .unwrap()
            .path();
        let content = fs::read_to_string(log).unwrap();
        let records: Vec<serde_json::Value> = content
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let started = records
            .iter()
            .find(|event| event["event"] == "omr.started")
            .unwrap();
        assert_eq!(started["role"], "api");
        assert!(records.iter().any(|event| event["event"] == "omr.finished"
            && event["jobId"] == started["jobId"]
            && event["success"] == true));
        assert!(!content.contains("mock warning"));
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let name = format!(
        "{}::worker_lifecycle_is_recorded_in_shared_diagnostics",
        module_path!().split_once("::").unwrap().1
    );
    assert!(std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &name])
        .env(VARIABLE, home.path())
        .status()
        .unwrap()
        .success());
}

#[test]
fn mock_audiveris_runs_through_the_worker() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("Audiveris");
    fs::write(
        &executable,
        "#!/bin/sh\n\
         out=\n\
         while [ \"$#\" -gt 0 ]; do\n\
           if [ \"$1\" = \"-output\" ]; then out=\"$2\"; shift 2; else shift; fi\n\
         done\n\
         mkdir -p \"$out\"\n\
         printf '<?xml version=\"1.0\"?><score-partwise/>' > \"$out/result.xml\"\n\
         echo 'WARN mock warning' >&2\n",
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let job = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-1", &["eng".into()], "5.11.0")
        .unwrap();
    let cancels = Arc::new(Mutex::new(HashMap::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let worker = spawn(
        queue.clone(),
        ProcessConfig {
            audiveris_bin: executable,
            tessdata_dir: PathBuf::from("/tmp"),
            languages: vec!["eng".into()],
            max_job_seconds: 10,
            log_limit_bytes: 1024 * 1024,
            temporary_log: false,
        },
        cancels,
        stop.clone(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let current = queue.get(job.job_id).unwrap();
        if current.state == JobState::Done {
            assert_eq!(
                current.output_hash,
                Some(ContentHash::of(b"<?xml version=\"1.0\"?><score-partwise/>"))
            );
            assert_eq!(current.diagnostics.len(), 1);
            break;
        }
        assert!(Instant::now() < deadline, "worker did not finish");
        thread::sleep(Duration::from_millis(25));
    }
    stop.store(true, Ordering::Release);
    worker.join().unwrap();
    let log = root
        .path()
        .join("logs")
        .join(format!("omr-{}.log", job.job_id));
    assert!(fs::read_to_string(log)
        .unwrap()
        .contains("WARN mock warning"));
    assert!(!queue.output_dir(job.job_id).join("audiveris.log").exists());
}

#[test]
fn worker_records_process_failure_and_releases_cancellation_handle() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("Audiveris");
    fs::write(
        &executable,
        "#!/bin/sh\necho 'ERROR mock failure' >&2\nexit 1\n",
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let job = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-1", &["eng".into()], "5.11.0")
        .unwrap();
    let cancels = Arc::new(Mutex::new(HashMap::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let worker = spawn(
        queue.clone(),
        ProcessConfig {
            audiveris_bin: executable,
            tessdata_dir: root.path().into(),
            languages: vec!["eng".into()],
            max_job_seconds: 10,
            log_limit_bytes: 1024 * 1024,
            temporary_log: false,
        },
        cancels.clone(),
        stop.clone(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let current = queue.get(job.job_id).unwrap();
        if current.state == JobState::Error {
            assert!(current.error.is_some());
            assert!(current.output_hash.is_none());
            break;
        }
        assert!(Instant::now() < deadline, "worker did not record failure");
        thread::sleep(Duration::from_millis(25));
    }
    stop.store(true, Ordering::Release);
    worker.join().unwrap();
    assert!(!cancels.lock().unwrap().contains_key(&job.job_id));
}
