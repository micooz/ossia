use super::*;
use sha2::{Digest, Sha256};

#[test]
fn same_size_corruption_is_not_installed() {
    if !ossia_backend::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let release = ossia_backend::beat_this::target();
    let dir = ossia_backend::beat_this::release_dir(home.path(), release);
    fs::create_dir_all(&dir).unwrap();
    for (name, size, _) in release.files {
        File::create(dir.join(name))
            .unwrap()
            .set_len(*size)
            .unwrap();
    }
    let status = Manager::default().status(home.path()).unwrap();
    assert!(!status.installed);
    assert!(status.error.unwrap().contains("checksum mismatch"));
}

#[test]
fn status_does_not_recommend_beat_this() {
    let home = tempfile::tempdir().unwrap();
    assert!(!Manager::default().status(home.path()).unwrap().recommended);
}

#[test]
fn old_release_with_corrupt_files_keeps_its_identity_and_reports_error() {
    if !ossia_backend::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let old = &ossia_backend::beat_this::RELEASES[0];
    let dir = ossia_backend::beat_this::release_dir(home.path(), old);
    fs::create_dir_all(&dir).unwrap();
    for (name, size, _) in old.files {
        File::create(dir.join(name))
            .unwrap()
            .set_len(*size)
            .unwrap();
    }
    let status = Manager::default().status(home.path()).unwrap();
    assert!(!status.installed && !status.update_available);
    assert!(status
        .error
        .as_deref()
        .unwrap()
        .contains("checksum mismatch"));
    assert_eq!(status.installed_version.as_deref(), Some(old.revision));
    assert_eq!(status.installed_source.as_deref(), Some(old.repository));
    assert_eq!(
        status.target_source,
        ossia_backend::beat_this::target().repository
    );
    assert!(!status.downloading);
}

#[tokio::test]
async fn cleanup_failure_reports_a_separate_error_and_keeps_the_old_release() {
    if !ossia_backend::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    for release in ossia_backend::beat_this::RELEASES {
        let dir = ossia_backend::beat_this::release_dir(home.path(), release);
        fs::create_dir_all(&dir).unwrap();
        for (name, size, _) in release.files {
            File::create(dir.join(name))
                .unwrap()
                .set_len(*size)
                .unwrap();
        }
    }
    let old =
        ossia_backend::beat_this::release_dir(home.path(), &ossia_backend::beat_this::RELEASES[0]);
    let manager = Manager::default();
    manager.cleanup(home.path().to_owned());
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let status = manager.status(home.path()).unwrap();
        if status.cleanup_error.is_some() {
            assert!(!status.installed);
            assert!(status
                .error
                .as_deref()
                .unwrap()
                .contains("checksum mismatch"));
            assert!(old.exists());
            break;
        }
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
#[ignore = "downloads the current Beat This! models and needs OSSIA_TEST_LEGACY_BEAT_THIS_DIR"]
async fn upgrades_a_real_legacy_model_without_interrupting_an_active_user() {
    let source = PathBuf::from(std::env::var_os("OSSIA_TEST_LEGACY_BEAT_THIS_DIR").unwrap());
    let home = tempfile::tempdir().unwrap();
    let old = &ossia_backend::beat_this::RELEASES[0];
    let old_dir = ossia_backend::beat_this::release_dir(home.path(), old);
    fs::create_dir_all(&old_dir).unwrap();
    for (name, _, _) in old.files {
        fs::hard_link(source.join(name), old_dir.join(name)).unwrap();
    }
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.update_source = ossia_types::UpdateSource::Github;
    preferences.beat_this_enabled = true;
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let user = ossia_backend::model_lease::shared(home.path(), "beat-this").unwrap();
    let manager = Manager::default();
    assert!(manager.status(home.path()).unwrap().update_available);
    manager.install(home.path().to_owned());
    let deadline = tokio::time::Instant::now() + Duration::from_secs(180);
    loop {
        let status = manager.status(home.path()).unwrap();
        if !status.downloading {
            assert!(status.error.is_none(), "{:?}", status.error);
            assert!(!status.update_available);
            break;
        }
        assert!(old_dir.exists());
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(old_dir.exists());
    drop(user);
    while old_dir.exists() {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[tokio::test]
#[ignore = "downloads the pinned Beat This! models from Hugging Face"]
async fn downloads_official_source_and_runs_inference() {
    download_and_infer(ossia_types::UpdateSource::Github).await;
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[tokio::test]
#[ignore = "downloads the pinned Beat This! models from the Ossia mirror"]
async fn downloads_ossia_mirror_and_runs_inference() {
    download_and_infer(ossia_types::UpdateSource::Ossia).await;
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
async fn download_and_infer(source: ossia_types::UpdateSource) {
    let home = tempfile::tempdir().unwrap();
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.update_source = source;
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State::default()));
    install(home.path(), receiver, state.clone(), 0)
        .await
        .unwrap();
    assert!(ossia_backend::beat_this::installed(home.path()));
    assert_eq!(state.lock().unwrap().progress, 100);

    let dir = ossia_backend::beat_this::model_dir(home.path());
    let mut model = ossia_models::beat_this::BeatThis::load(
        &dir.join(ossia_types::BEAT_THIS_LOGMEL_FILE),
        &dir.join(ossia_types::BEAT_THIS_MODEL_FILE),
    )
    .unwrap();
    let audio: Vec<f32> = (0..44_100)
        .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / 22_050.0).sin() * 0.1)
        .collect();
    let result = model.infer(&audio).unwrap();
    assert_eq!(result.views.len(), ossia_types::BEAT_THIS_SCALES.len());
    assert!(result.frames > 0);
}
use std::io::{Read, Write};

fn test_server() -> (String, std::thread::JoinHandle<()>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        for body in [b"one".as_slice(), b"two".as_slice()] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 1024];
            assert!(stream.read(&mut request).unwrap() > 0);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(body).unwrap();
        }
    });
    (format!("http://{address}"), handle)
}

fn digest(value: &[u8]) -> String {
    Sha256::digest(value)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[tokio::test]
async fn validates_both_files_before_replacing_existing_model() {
    let home = tempfile::tempdir().unwrap();
    let destination = ossia_backend::beat_this::model_dir(home.path());
    fs::create_dir_all(&destination).unwrap();
    fs::write(destination.join("old"), b"old").unwrap();
    let (url, server) = test_server();
    let good = digest(b"one");
    let files = [
        DownloadFile {
            name: "first",
            size: 3,
            hash: &good,
            url: url.clone(),
        },
        DownloadFile {
            name: "second",
            size: 3,
            hash: "invalid",
            url,
        },
    ];
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let result = install_files(
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        &files,
    )
    .await;
    server.join().unwrap();
    assert!(result.unwrap_err().message.contains("checksum"));
    assert_eq!(fs::read(destination.join("old")).unwrap(), b"old");
    assert!(!destination.join("first").exists());
}

#[tokio::test]
async fn installs_verified_pair_together() {
    let home = tempfile::tempdir().unwrap();
    let (url, server) = test_server();
    let first = digest(b"one");
    let second = digest(b"two");
    let files = [
        DownloadFile {
            name: "first",
            size: 3,
            hash: &first,
            url: url.clone(),
        },
        DownloadFile {
            name: "second",
            size: 3,
            hash: &second,
            url,
        },
    ];
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State::default()));
    install_files(home.path(), receiver, state.clone(), 0, &files)
        .await
        .unwrap();
    server.join().unwrap();
    let destination = ossia_backend::beat_this::model_dir(home.path());
    assert_eq!(fs::read(destination.join("first")).unwrap(), b"one");
    assert_eq!(fs::read(destination.join("second")).unwrap(), b"two");
    assert_eq!(state.lock().unwrap().progress, 100);
}

#[tokio::test]
async fn cancellation_preserves_an_existing_model_before_download() {
    let home = tempfile::tempdir().unwrap();
    let destination = ossia_backend::beat_this::model_dir(home.path());
    fs::create_dir_all(&destination).unwrap();
    fs::write(destination.join("old"), b"old").unwrap();
    let (sender, receiver) = tokio::sync::watch::channel(false);
    sender.send(true).unwrap();
    let files = [DownloadFile {
        name: "first",
        size: 3,
        hash: "unused",
        url: "http://127.0.0.1:1".into(),
    }];
    let error = install_files(
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        &files,
    )
    .await
    .unwrap_err();
    assert!(error.message.contains("cancelled"));
    assert_eq!(fs::read(destination.join("old")).unwrap(), b"old");
}
