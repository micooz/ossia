#[cfg(unix)]
use super::*;

#[cfg(unix)]
#[test]
fn cancellation_terminates_the_worker_process() {
    let temp = tempfile::tempdir().unwrap();
    let log = temp.path().join("worker.log");
    fs::write(&log, b"").unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "sleep 30"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = ossia_process::ProcessTree::spawn(&mut command).unwrap();
    let context = RunContext::new(Duration::from_secs(10));
    let cancellation = context.cancellation.clone();
    let cancel = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        cancellation.cancel();
    });
    let error = wait_worker(&mut child, &log, &context).unwrap_err();
    cancel.join().unwrap();
    assert_eq!(error.code, ErrorCode::Cancelled);
    assert!(child.try_wait().unwrap().is_some());
}

#[cfg(unix)]
#[test]
fn oversized_worker_log_terminates_the_worker() {
    let temp = tempfile::tempdir().unwrap();
    let log = temp.path().join("worker.log");
    fs::File::create(&log)
        .unwrap()
        .set_len(MAX_LOG + 1)
        .unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "sleep 30"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = ossia_process::ProcessTree::spawn(&mut command).unwrap();
    let context = RunContext::new(Duration::from_secs(10));
    let error = wait_worker(&mut child, &log, &context).unwrap_err();
    assert!(error.message.contains("log exceeded"));
    assert!(child.try_wait().unwrap().is_some());
}

#[cfg(unix)]
#[test]
fn timeout_terminates_the_worker() {
    let temp = tempfile::tempdir().unwrap();
    let log = temp.path().join("worker.log");
    fs::write(&log, b"").unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "sleep 30"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = ossia_process::ProcessTree::spawn(&mut command).unwrap();
    let context = RunContext::new(Duration::from_millis(50));
    let error = wait_worker(&mut child, &log, &context).unwrap_err();
    assert_eq!(error.detail.unwrap()["reason"], "timeout");
    assert!(child.try_wait().unwrap().is_some());
}
