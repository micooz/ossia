use super::*;

#[test]
fn queue_preserves_fifo_order_and_positions() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let first = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-1", &["eng".into()], "5.11.0")
        .unwrap();
    let second = queue
        .create(OmrSourceFormat::Png, b"png", &["eng".into()], "5.11.0")
        .unwrap();
    assert_eq!(first.queue_position, Some(0));
    assert_eq!(second.queue_position, Some(1));
    assert_eq!(queue.claim_next().unwrap().unwrap().job_id, first.job_id);
    assert_eq!(queue.get(second.job_id).unwrap().queue_position, Some(0));
}

#[test]
fn restart_keeps_queued_and_interrupts_running() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let first = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-1", &["eng".into()], "5.11.0")
        .unwrap();
    let second = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-2", &["eng".into()], "5.11.0")
        .unwrap();
    assert_eq!(queue.claim_next().unwrap().unwrap().job_id, first.job_id);
    queue.recover_interrupted("5.11.0").unwrap();
    assert_eq!(
        queue.get(first.job_id).unwrap().state,
        JobState::Interrupted
    );
    assert_eq!(queue.get(second.job_id).unwrap().state, JobState::Queued);
}

#[test]
fn cancellation_is_idempotent() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let job = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-1", &["eng".into()], "5.11.0")
        .unwrap();
    assert_eq!(
        queue.cancel(job.job_id).unwrap().0.state,
        JobState::Cancelled
    );
    assert_eq!(
        queue.cancel(job.job_id).unwrap().0.state,
        JobState::Cancelled
    );
}

#[test]
fn removing_job_removes_its_log() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let job = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-1", &["eng".into()], "5.11.0")
        .unwrap();
    let logs = root.path().join("logs");
    fs::create_dir_all(&logs).unwrap();
    let log = logs.join(format!("omr-{}.log", job.job_id));
    fs::write(&log, b"diagnostic").unwrap();
    queue.remove_job(&job.job_id.to_string()).unwrap();
    assert!(!log.exists());
}

#[test]
fn startup_orphan_cleanup_removes_unreferenced_job_directories() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let orphan = root.path().join("jobs/orphan");
    fs::create_dir_all(&orphan).unwrap();
    queue.remove_orphans().unwrap();
    assert!(!orphan.exists());
}

#[test]
fn running_cancellation_signals_once_and_terminal_jobs_stay_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let job = queue
        .create(OmrSourceFormat::Pdf, b"%PDF-1", &["eng".into()], "5.11.0")
        .unwrap();
    queue.claim_next().unwrap().unwrap();
    let (cancelling, signal) = queue.cancel(job.job_id).unwrap();
    assert!(signal);
    assert_eq!(cancelling.state, JobState::Running);
    assert_eq!(cancelling.phase, "cancelling");
    assert!(!queue.cancel(job.job_id).unwrap().1);
    queue
        .finish(
            job.job_id,
            JobState::Cancelled,
            "cancelled",
            None,
            &[],
            None,
        )
        .unwrap();
    let (finished, signal) = queue.cancel(job.job_id).unwrap();
    assert!(!signal);
    assert_eq!(finished.state, JobState::Cancelled);
    assert_eq!(
        queue.cancel(JobId::new()).unwrap_err().code,
        ErrorCode::NotFound
    );
}

#[test]
fn finished_job_round_trips_metadata_and_survives_reopen() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let job = queue
        .create(
            OmrSourceFormat::Jpeg,
            b"jpeg bytes",
            &["eng".into(), "fra".into()],
            "5.11.0",
        )
        .unwrap();
    let record = queue.claim_next().unwrap().unwrap();
    assert_eq!(fs::read(queue.input_path(&record)).unwrap(), b"jpeg bytes");
    queue.set_phase(job.job_id, "validating").unwrap();
    assert_eq!(queue.get(job.job_id).unwrap().phase, "validating");
    let output_hash = ContentHash::of(b"result");
    queue
        .finish(
            job.job_id,
            JobState::Done,
            "finished",
            Some(output_hash.clone()),
            &[],
            None,
        )
        .unwrap();
    drop(queue);
    let queue = Queue::open(root.path()).unwrap();
    let saved = queue.get(job.job_id).unwrap();
    assert_eq!(saved.state, JobState::Done);
    assert_eq!(saved.queue_position, None);
    assert_eq!(saved.output_hash, Some(output_hash));
    assert_eq!(saved.input_hash, ContentHash::of(b"jpeg bytes"));
    assert_eq!(saved.languages, ["eng", "fra"]);
    assert_eq!(saved.source_format, OmrSourceFormat::Jpeg);
    assert!(queue.claim_next().unwrap().is_none());
}

#[test]
fn pruning_removes_expired_terminal_jobs_but_preserves_active_and_recent_jobs() {
    let root = tempfile::tempdir().unwrap();
    let queue = Queue::open(root.path()).unwrap();
    let old = queue
        .create(OmrSourceFormat::Pdf, b"old", &[], "5.11.0")
        .unwrap();
    let recent = queue
        .create(OmrSourceFormat::Pdf, b"recent", &[], "5.11.0")
        .unwrap();
    let active = queue
        .create(OmrSourceFormat::Pdf, b"active", &[], "5.11.0")
        .unwrap();
    queue
        .finish(old.job_id, JobState::Done, "finished", None, &[], None)
        .unwrap();
    queue
        .finish(recent.job_id, JobState::Error, "finished", None, &[], None)
        .unwrap();
    queue
        .conn
        .lock()
        .unwrap()
        .execute(
            "UPDATE jobs SET finished_at=?1 WHERE id=?2",
            params![
                now_millis() - MAX_FINISHED_AGE_MS - 1000,
                old.job_id.to_string()
            ],
        )
        .unwrap();
    let old_dir = queue.job_dir(old.job_id);
    queue.prune_terminal().unwrap();
    assert_eq!(queue.get(old.job_id).unwrap_err().code, ErrorCode::NotFound);
    assert!(!old_dir.exists());
    assert_eq!(queue.get(recent.job_id).unwrap().state, JobState::Error);
    assert_eq!(queue.get(active.job_id).unwrap().state, JobState::Queued);
}
