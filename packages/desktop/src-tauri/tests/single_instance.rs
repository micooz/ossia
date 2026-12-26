use super::*;

#[test]
fn listener_starts_from_a_synchronous_desktop_thread() {
    let root = tempfile::tempdir().unwrap();
    let _listener = listen(root.path()).unwrap();
}

#[test]
fn lock_owner_process() {
    let Some(home) = std::env::var_os("OSSIA_TEST_DESKTOP_LOCK_HOME") else {
        return;
    };
    let home = PathBuf::from(home);
    let _owner = acquire(&home).unwrap().unwrap();
    let marker =
        std::env::var_os("OSSIA_TEST_DESKTOP_LOCK_MARKER").unwrap_or_else(|| "ready".into());
    std::fs::write(home.join(marker), b"ready").unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !home.join("release").exists() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
fn updater_relaunch_waits_for_the_previous_lock_owner() {
    let root = tempfile::tempdir().unwrap();
    let executable = std::env::current_exe().unwrap();
    let test_name = "single_instance::tests::lock_owner_process";
    let mut old = std::process::Command::new(&executable)
        .args(["--exact", test_name])
        .env("OSSIA_TEST_DESKTOP_LOCK_HOME", root.path())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !root.path().join("ready").exists() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
    let script = crate::update::install::relaunch_script(
        &executable,
        old.id(),
        &root.path().join("relaunch.log"),
        &["--exact".into(), test_name.into()],
    );
    let mut restart = std::process::Command::new("/bin/sh")
        .args(["-c", &script])
        .env("OSSIA_TEST_DESKTOP_LOCK_HOME", root.path())
        .env("OSSIA_TEST_DESKTOP_LOCK_MARKER", "restarted")
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(restart.try_wait().unwrap().is_none());
    assert!(!root.path().join("restarted").exists());
    old.kill().unwrap();
    old.wait().unwrap();
    while !root.path().join("restarted").exists() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
    std::fs::write(root.path().join("release"), b"release").unwrap();
    assert!(restart.wait().unwrap().success());
}

#[test]
fn lock_excludes_another_process_and_recovers_after_exit() {
    let root = tempfile::tempdir().unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("--exact")
        .arg("single_instance::tests::lock_owner_process")
        .env("OSSIA_TEST_DESKTOP_LOCK_HOME", root.path())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while !root.path().join("ready").exists() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(acquire(root.path()).unwrap().is_none());
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(acquire(root.path()).unwrap().is_some());
}

#[test]
fn locks_are_per_home_and_released_on_drop() {
    let root = tempfile::tempdir().unwrap();
    let first = root.path().join("first");
    let second = root.path().join("second");
    let owner = acquire(&first).unwrap().unwrap();
    assert!(acquire(&first).unwrap().is_none());
    assert!(acquire(&second).unwrap().is_some());
    drop(owner);
    assert!(acquire(&first).unwrap().is_some());
}

#[tokio::test]
async fn activation_waits_for_listener_and_receives_acknowledgement() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_path_buf();
    let target = home.clone();
    let request =
        tokio::spawn(async move { activate(&target, Duration::from_secs(3), None).await });
    tokio::time::sleep(Duration::from_millis(150)).await;
    let listener = listen(&home).unwrap();
    let received = tokio::spawn(async move {
        let mut stream = listener.accept().await.unwrap();
        handle(&mut stream, |url| {
            assert!(url.is_none());
            Ok(())
        })
        .await
        .unwrap();
    });
    request.await.unwrap().unwrap();
    received.await.unwrap();
}

#[tokio::test]
async fn activation_reports_missing_primary() {
    let root = tempfile::tempdir().unwrap();
    assert!(activate(root.path(), Duration::from_millis(150), None)
        .await
        .is_err());
}

#[tokio::test]
async fn hot_activation_forwards_the_url_to_the_primary_owner() {
    let root = tempfile::tempdir().unwrap();
    let listener = listen(root.path()).unwrap();
    let link = "ossia://import/canon?v=1";
    let (request, ()) = tokio::join!(
        activate(root.path(), Duration::from_secs(3), Some(link)),
        async {
            let mut stream = listener.accept().await.unwrap();
            handle(&mut stream, |url| {
                assert_eq!(url.as_deref(), Some(link));
                Ok(())
            })
            .await
            .unwrap();
        }
    );
    request.unwrap();
}
