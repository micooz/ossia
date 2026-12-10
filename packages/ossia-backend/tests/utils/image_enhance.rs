use super::*;

#[test]
fn enhancement_result_reports_the_selected_scale() {
    assert_eq!(
        outcome("/in.png", "/out.png", RealEsrganVariant::Fp32)["scale"],
        2
    );
    assert_eq!(
        outcome("/in.png", "/out.png", RealEsrganVariant::X4Fp32)["scale"],
        4
    );
}

#[cfg(unix)]
#[test]
fn enhancement_cancellation_and_timeout_clean_up_process_tree() {
    for cancelled in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let log = root.path().join("worker.log");
        fs::write(&log, b"").unwrap();
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", "(sleep 1; touch escaped) & wait"])
            .current_dir(root.path())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut child = ossia_process::ProcessTree::spawn(&mut command).unwrap();
        let context = RunContext::new(Duration::from_millis(if cancelled { 5000 } else { 100 }));
        let cancel = context.cancellation.clone();
        let canceller = cancelled.then(|| {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                cancel.cancel();
            })
        });
        let error = wait_worker(&mut child, &log, &context).unwrap_err();
        if let Some(canceller) = canceller {
            canceller.join().unwrap();
            assert_eq!(error.code, ErrorCode::Cancelled);
        } else {
            assert_eq!(error.detail.unwrap()["reason"], "timeout");
        }
        assert!(child.try_wait().unwrap().is_some());
        std::thread::sleep(Duration::from_millis(1050));
        assert!(!root.path().join("escaped").exists());
    }
}
