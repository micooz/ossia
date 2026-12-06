use super::*;
use ossia_types::{JobState, OmrSourceFormat};

#[test]
fn cancelling_running_job_notifies_its_worker() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let job = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-1", &["eng".into()], "5.11.0")
        .unwrap();
    queue.claim_next().unwrap().unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancels = Arc::new(Mutex::new(HashMap::from([(job.job_id, cancel.clone())])));
    let service = Service {
        queue,
        token: Arc::from("token"),
        capabilities: OmrCapabilities {
            service_version: "test".into(),
            audiveris_version: "5.11.0".into(),
            formats: vec![OmrSourceFormat::Pdf],
            languages: vec!["eng".into()],
            max_upload_bytes: 100,
            max_job_seconds: 10,
        },
        cancels,
        process: process::ProcessConfig {
            audiveris_bin: root.path().join("Audiveris"),
            tessdata_dir: root.path().into(),
            languages: vec!["eng".into()],
            max_job_seconds: 10,
            log_limit_bytes: 100,
            temporary_log: false,
        },
    };
    let job = service.cancel(job.job_id).unwrap();
    assert_eq!(job.state, JobState::Running);
    assert_eq!(job.phase, "cancelling");
    assert!(cancel.load(Ordering::Acquire));
}

#[test]
fn startup_recovers_running_jobs_and_removes_orphans() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("audiveris/bin/Audiveris");
    let cfg = root.path().join("audiveris/lib/app/Audiveris.cfg");
    std::fs::create_dir_all(executable.parent().unwrap()).unwrap();
    std::fs::create_dir_all(cfg.parent().unwrap()).unwrap();
    std::fs::write(&executable, b"").unwrap();
    std::fs::write(cfg, "java-options=-Xmx1G").unwrap();
    let tessdata = root.path().join("tessdata");
    std::fs::create_dir_all(&tessdata).unwrap();
    std::fs::write(tessdata.join("eng.traineddata"), b"data").unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let job = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-1", &["eng".into()], "5.11.0")
        .unwrap();
    queue.claim_next().unwrap().unwrap();
    std::fs::create_dir_all(root.path().join("jobs/orphan")).unwrap();
    drop(queue);
    let config = Config {
        home: root.path().into(),
        listen: "127.0.0.1:0".parse().unwrap(),
        audiveris_bin: executable,
        audiveris_version: "5.11.0".into(),
        token: "token".into(),
        languages: vec!["eng".into()],
        tessdata_dir: tessdata,
        max_upload_bytes: 100,
        max_job_seconds: 10,
        log_limit_bytes: 1024,
    };
    let running = start(&config).unwrap();
    let recovered = running.service.queue.get(job.job_id).unwrap();
    assert_eq!(recovered.state, JobState::Interrupted);
    assert_eq!(recovered.phase, "service-restarted");
    assert!(!root.path().join("jobs/orphan").exists());
    running.stop();
}
