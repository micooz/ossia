use super::{InstallOutcome, Staged, UpdateService, UpdateState};
use std::fs;

fn ready(service: &UpdateService, version: &str) {
    let mut snapshot = service.snapshot.lock().unwrap();
    snapshot.state = UpdateState::Ready;
    snapshot.latest = Some(version.to_owned());
    snapshot.error = None;
}

#[tokio::test]
async fn a_different_staged_version_cannot_be_installed() {
    let service = UpdateService::for_build("http://127.0.0.1:9", "micooz/ossia", "v0.1.0");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("update.zip");
    fs::write(&path, b"download").unwrap();
    *service.staged.lock().unwrap() = Some(Staged {
        path: path.clone(),
        version: "0.3.0".into(),
    });
    ready(&service, "0.3.0");
    let result = service
        .install_with(
            "0.2.0",
            dir.path(),
            async { panic!("unexpected backend shutdown") },
            |_| panic!("unexpected installation"),
        )
        .await;
    let InstallOutcome::NotStarted(snapshot) = result else {
        panic!("different version should require a new confirmation");
    };
    assert_eq!(snapshot.state, UpdateState::Ready);
    assert_eq!(snapshot.latest.as_deref(), Some("0.3.0"));
    assert!(path.exists());
    assert!(!service.is_installing());
}

#[tokio::test]
async fn a_matching_confirmation_reaches_the_installer_and_allows_retry_on_failure() {
    let service = UpdateService::for_build("http://127.0.0.1:9", "micooz/ossia", "v0.1.0");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("update.zip");
    fs::write(&path, b"download").unwrap();
    *service.staged.lock().unwrap() = Some(Staged {
        path: path.clone(),
        version: "0.2.0".into(),
    });

    for _ in 0..2 {
        ready(&service, "0.2.0");
        let expected = path.clone();
        let result = service
            .install_with(
                "0.2.0",
                dir.path(),
                async {
                    assert!(service.is_installing());
                    assert_eq!(service.snapshot().state, UpdateState::Installing);
                    assert!(!service.begin());
                    Ok(())
                },
                move |staged| {
                    assert_eq!(staged, expected);
                    Err(super::Error::other("mock install failure"))
                },
            )
            .await;
        let InstallOutcome::Failed(snapshot) = result else {
            panic!("expected the mock installer to run");
        };
        assert_eq!(snapshot.error.as_deref(), Some("mock install failure"));
        assert_eq!(snapshot.state, UpdateState::Error);
        assert!(!service.is_installing());
        assert!(path.exists());
    }
}

#[tokio::test]
async fn failed_shutdown_releases_the_install_claim_without_replacing_the_app() {
    let service = UpdateService::for_build("http://127.0.0.1:9", "micooz/ossia", "v0.1.0");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("update.zip");
    fs::write(&path, b"download").unwrap();
    *service.staged.lock().unwrap() = Some(Staged {
        path: path.clone(),
        version: "0.2.0".into(),
    });
    ready(&service, "0.2.0");
    let result = service
        .install_with(
            "0.2.0",
            dir.path(),
            async { Err(super::Error::other("shutdown failed")) },
            |_| panic!("unexpected installation"),
        )
        .await;
    let InstallOutcome::Failed(snapshot) = result else {
        panic!("expected shutdown failure");
    };
    assert_eq!(snapshot.error.as_deref(), Some("shutdown failed"));
    assert!(snapshot.staged);
    assert!(!service.is_installing());
    assert!(!service.is_in_flight());
    assert!(path.exists());
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn failed_relaunch_publishes_the_manual_restart_and_releases_the_install_claim() {
    use super::Installation;
    let service = UpdateService::for_build("http://127.0.0.1:9", "micooz/ossia", "v0.1.0");
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("logs"), b"not a directory").unwrap();
    let dir = tempfile::tempdir().unwrap();
    *service.staged.lock().unwrap() = Some(Staged {
        version: "0.2.0".into(),
        path: dir.path().join("package"),
    });
    ready(&service, "0.2.0");
    let (sender, events) = std::sync::mpsc::channel();
    service.announce(move |s| sender.send(s.clone()).unwrap());
    let outcome = service
        .install_with("0.2.0", home.path(), async { Ok(()) }, |_| {
            Ok(Installation::Mac {
                bundle: "/unused".into(),
                executable: "/bin/echo".into(),
            })
        })
        .await;
    let InstallOutcome::Failed(failed) = outcome else {
        panic!()
    };
    assert_eq!(failed.state, UpdateState::RestartRequired);
    assert!(!service.begin());
    let snapshot = service.snapshot();
    assert!(!service.is_in_flight());
    assert!(!service.is_installing());
    assert!(!snapshot.staged);
    assert_eq!(snapshot.latest, None);
    assert_eq!(events.try_iter().last().unwrap().state, snapshot.state);
    assert!(snapshot.error.unwrap().contains("start Ossia again"));
}
