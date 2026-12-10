use super::*;

#[tokio::test]
async fn update_does_not_publish_for_an_incompatible_backend() {
    use fs2::FileExt;
    let home = tempfile::tempdir().unwrap();
    let root = ossia_backend::homr::model_root(home.path());
    std::fs::create_dir_all(&root).unwrap();
    let old = root.join("old");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(old.join("model"), b"old").unwrap();
    let library = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(home.path().join("library.lock"))
        .unwrap();
    library.lock_exclusive().unwrap();
    let stage = tempfile::tempdir_in(&root).unwrap();
    std::fs::write(stage.path().join("model"), b"new").unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State::default()));
    let destination = root.join("new");
    assert!(
        publish(home.path(), stage, receiver, state, 0, &destination)
            .await
            .is_err()
    );
    assert!(!destination.exists());
    assert_eq!(std::fs::read(old.join("model")).unwrap(), b"old");
}

#[tokio::test]
async fn update_publishes_new_revision_while_old_is_used_and_cancel_preserves_it() {
    let home = tempfile::tempdir().unwrap();
    let root = ossia_backend::homr::model_root(home.path());
    std::fs::create_dir_all(&root).unwrap();
    let old = root.join("old");
    let new = root.join("new");
    std::fs::create_dir(&old).unwrap();
    std::fs::write(old.join("model"), b"old").unwrap();
    let user = ossia_backend::model_lease::shared(home.path(), "homr").unwrap();
    let stage = tempfile::tempdir_in(&root).unwrap();
    std::fs::write(stage.path().join("model"), b"new").unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State::default()));
    publish(home.path(), stage, receiver, state.clone(), 0, &new)
        .await
        .unwrap();
    assert_eq!(std::fs::read(old.join("model")).unwrap(), b"old");
    assert_eq!(std::fs::read(new.join("model")).unwrap(), b"new");
    let stage = tempfile::tempdir_in(&root).unwrap();
    std::fs::write(stage.path().join("model"), b"replacement").unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    assert!(
        publish(home.path(), stage, receiver, state.clone(), 0, &new)
            .await
            .is_err()
    );
    assert_eq!(std::fs::read(new.join("model")).unwrap(), b"new");
    let stage = tempfile::tempdir_in(&root).unwrap();
    std::fs::write(stage.path().join("model"), b"replacement").unwrap();
    let (sender, receiver) = tokio::sync::watch::channel(false);
    sender.send(true).unwrap();
    assert!(publish(home.path(), stage, receiver, state, 0, &new)
        .await
        .is_err());
    assert_eq!(std::fs::read(old.join("model")).unwrap(), b"old");
    assert_eq!(std::fs::read(new.join("model")).unwrap(), b"new");
    drop(user);
}

#[test]
fn older_verified_release_offers_update_and_corruption_does_not() {
    let models = &[ossia_backend::homr::Model {
        archive: "test.zip",
        archive_size: 1,
        archive_sha256: "test",
        file: "model.onnx",
        size: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    }];
    let old = ossia_backend::homr::Release {
        revision: "old",
        version: "old",
        models,
    };
    let target = ossia_backend::homr::Release {
        revision: "new",
        version: "new",
        models,
    };
    let home = tempfile::tempdir().unwrap();
    let directory = ossia_backend::homr::release_path(home.path(), &old);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("model.onnx"), b"abc").unwrap();
    let manager = Manager::default();
    let status = manager
        .status_for(home.path(), Some(&old), &target)
        .unwrap();
    assert!(status.installed && status.update_available);
    assert_eq!(status.installed_version.as_deref(), Some("old"));
    std::fs::write(directory.join("model.onnx"), b"xyz").unwrap();
    let status = manager
        .status_for(home.path(), Some(&old), &target)
        .unwrap();
    assert!(!status.installed && !status.update_available && status.error.is_some());
}

#[test]
fn same_size_corrupt_model_is_reported_as_not_installed() {
    let home = tempfile::tempdir().unwrap();
    let directory = ossia_backend::homr::release_dir(home.path());
    std::fs::create_dir_all(&directory).unwrap();
    for model in ossia_backend::homr::models() {
        std::fs::File::create(directory.join(model.file))
            .unwrap()
            .set_len(model.size)
            .unwrap();
    }
    let status = Manager::default().status(home.path()).unwrap();
    assert!(!status.installed);
    assert!(status.error.unwrap().contains("checksum mismatch"));
}

#[test]
#[ignore = "requires OSSIA_TEST_HOMR_MODELS with the pinned model files"]
fn detects_corruption_and_recovery_of_installed_models() {
    use std::io::{Read, Seek, SeekFrom, Write};
    let home = tempfile::tempdir().unwrap();
    let source = PathBuf::from(std::env::var_os("OSSIA_TEST_HOMR_MODELS").unwrap());
    let directory = ossia_backend::homr::release_dir(home.path());
    std::fs::create_dir_all(&directory).unwrap();
    for model in ossia_backend::homr::models() {
        std::fs::copy(source.join(model.file), directory.join(model.file)).unwrap();
    }
    let manager = Manager::default();
    assert!(manager.status(home.path()).unwrap().installed);
    let model = &ossia_backend::homr::models()[0];
    let path = directory.join(model.file);
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    let mut byte = [0];
    file.read_exact(&mut byte).unwrap();
    byte[0] ^= 0xff;
    file.seek(SeekFrom::Start(0)).unwrap();
    file.write_all(&byte).unwrap();
    drop(file);
    let damaged = manager.status(home.path()).unwrap();
    assert!(!damaged.installed && damaged.error.is_some());
    std::fs::copy(source.join(model.file), &path).unwrap();
    let repaired = manager.status(home.path()).unwrap();
    assert!(repaired.installed && repaired.error.is_none());
}

#[tokio::test]
async fn deleting_waits_for_model_users_and_disables_the_service() {
    let home = tempfile::tempdir().unwrap();
    let root = ossia_backend::homr::model_root(home.path());
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("model"), b"data").unwrap();
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.homr_enabled = true;
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();

    let manager = Manager::default();
    let lease = ossia_backend::model_lease::shared(home.path(), "homr").unwrap();
    assert!(manager.delete(home.path()).await.is_err());
    assert!(root.join("model").exists());
    assert!(
        ossia_backend::preferences::load(home.path())
            .unwrap()
            .homr_enabled
    );

    drop(lease);
    manager.delete(home.path()).await.unwrap();
    assert!(!root.exists());
    assert!(
        !ossia_backend::preferences::load(home.path())
            .unwrap()
            .homr_enabled
    );
}

#[tokio::test]
#[ignore = "downloads the pinned homr models from GitHub"]
async fn installs_and_deletes_the_real_model_release() {
    let home = tempfile::tempdir().unwrap();
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.homr_enabled = true;
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();

    let manager = Manager::default();
    manager.install(home.path().to_owned());
    let status = tokio::time::timeout(std::time::Duration::from_secs(900), async {
        loop {
            let status = manager.status(home.path()).unwrap();
            if !status.downloading {
                break status;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    })
    .await
    .expect("model download timed out");
    assert!(status.error.is_none(), "{:?}", status.error);
    assert!(status.installed && status.enabled);
    ossia_backend::homr::verify_with(home.path(), &|| Ok(())).unwrap();
    assert_eq!(
        std::fs::read_dir(ossia_backend::homr::release_dir(home.path()))
            .unwrap()
            .count(),
        3
    );
    manager.delete(home.path()).await.unwrap();
    let status = manager.status(home.path()).unwrap();
    assert!(!status.installed && !status.enabled);
}

async fn cancel_and_retry_real_source(source: ossia_types::UpdateSource) {
    let home = tempfile::tempdir().unwrap();
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.update_source = source;
    preferences.homr_enabled = true;
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let manager = Manager::default();
    manager.install(home.path().to_owned());
    tokio::time::timeout(std::time::Duration::from_secs(180), async {
        loop {
            let status = manager.status(home.path()).unwrap();
            assert!(status.error.is_none(), "{:?}", status.error);
            if status.progress > 0 {
                break;
            }
            assert!(status.downloading, "download ended before progress");
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("download did not start");
    manager.cancel();
    let cancelled = manager.status(home.path()).unwrap();
    assert!(!cancelled.downloading && !cancelled.installed);
    {
        let _guard = INSTALL.lock().await;
        let root = ossia_backend::homr::model_root(home.path());
        if root.exists() {
            std::fs::remove_dir_all(&root).unwrap();
        }
        std::fs::write(&root, b"block installation").unwrap();
    }
    manager.install(home.path().to_owned());
    let failure = tokio::time::timeout(std::time::Duration::from_secs(15), async {
        loop {
            let status = manager.status(home.path()).unwrap();
            if !status.downloading {
                break status;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("failed install did not finish");
    assert!(failure.error.is_some() && !failure.installed);
    std::fs::remove_file(ossia_backend::homr::model_root(home.path())).unwrap();
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.homr_enabled = true;
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    eprintln!("{source:?}: cancelled an active download, observed a failed install; retrying");
    manager.install(home.path().to_owned());
    let status = tokio::time::timeout(std::time::Duration::from_secs(900), async {
        let mut last = 0;
        loop {
            let status = manager.status(home.path()).unwrap();
            if status.progress >= last + 10 {
                last = status.progress;
                eprintln!("{source:?}: {}%", status.progress);
            }
            if !status.downloading {
                break status;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    })
    .await
    .expect("retry timed out");
    assert!(status.error.is_none(), "{:?}", status.error);
    assert!(status.installed && status.enabled);
    ossia_backend::homr::verify_with(home.path(), &|| Ok(())).unwrap();
    manager.delete(home.path()).await.unwrap();
    assert!(!manager.status(home.path()).unwrap().installed);
}

#[tokio::test]
#[ignore = "downloads real homr models from GitHub"]
async fn github_cancel_and_retry_real_install() {
    cancel_and_retry_real_source(ossia_types::UpdateSource::Github).await;
}

#[tokio::test]
#[ignore = "downloads real homr models from Ossia"]
async fn ossia_cancel_and_retry_real_install() {
    cancel_and_retry_real_source(ossia_types::UpdateSource::Ossia).await;
}
