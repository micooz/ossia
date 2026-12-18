use super::*;
use sha2::{Digest, Sha256};

#[test]
fn same_size_corruption_is_not_installed() {
    if !ossia_backend::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let release = ossia_backend::mobimml_piano::target();
    let dir = ossia_backend::mobimml_piano::release_dir(home.path(), release);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::File::create(dir.join(release.filename))
        .unwrap()
        .set_len(release.size)
        .unwrap();
    let status = Manager::default().status(home.path()).unwrap();
    assert!(!status.installed && status.error.unwrap().contains("checksum mismatch"));
    assert_eq!(status.installed_version.as_deref(), Some(release.revision));
}

#[test]
fn corrupt_old_release_keeps_its_identity_and_reports_error() {
    if !ossia_backend::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let old = &ossia_backend::mobimml_piano::RELEASES[0];
    let dir = ossia_backend::mobimml_piano::release_dir(home.path(), old);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::File::create(dir.join(old.filename))
        .unwrap()
        .set_len(old.size)
        .unwrap();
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
        ossia_backend::mobimml_piano::target().repository
    );
    assert!(!status.downloading);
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
    assert!(ossia_backend::mobimml_piano::installed(home.path()));
    assert_eq!(state.lock().unwrap().progress, 100);
    let model = ossia_backend::mobimml_piano::model_dir(home.path())
        .join(ossia_backend::mobimml_piano::FILENAME);
    let input = std::env::var_os("OSSIA_TEST_PIANO_WAV").expect("OSSIA_TEST_PIANO_WAV is required");
    let output = home.path().join("output.mid");
    ossia_models::mobimml_piano::run(&[
        model.into_os_string(),
        input,
        output.clone().into_os_string(),
    ])
    .unwrap();
    assert!(fs::read(output).unwrap().starts_with(b"MThd"));
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[tokio::test]
#[ignore = "downloads the piano model and requires OSSIA_TEST_PIANO_WAV"]
async fn downloads_official_source_and_runs_inference() {
    download_and_infer(ossia_types::UpdateSource::Github).await;
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[tokio::test]
#[ignore = "downloads the piano model and requires OSSIA_TEST_PIANO_WAV"]
async fn downloads_ossia_mirror_and_runs_inference() {
    download_and_infer(ossia_types::UpdateSource::Ossia).await;
}

#[tokio::test]
async fn cancellation_before_download_preserves_existing_model() {
    let home = tempfile::tempdir().unwrap();
    let dir = ossia_backend::mobimml_piano::model_dir(home.path());
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(ossia_backend::mobimml_piano::FILENAME), b"old").unwrap();
    let (tx, rx) = tokio::sync::watch::channel(false);
    tx.send(true).unwrap();
    let result = install_from(
        home.path(),
        rx,
        Arc::new(Mutex::new(State::default())),
        0,
        "http://127.0.0.1:1",
        3,
        "unused",
    )
    .await;
    assert!(result.is_err());
    assert_eq!(
        fs::read(dir.join(ossia_backend::mobimml_piano::FILENAME)).unwrap(),
        b"old"
    );
}

#[tokio::test]
async fn checksum_failure_preserves_existing_model() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0; 1024];
        let _ = stream.read(&mut buf).unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad")
            .unwrap();
    });
    let home = tempfile::tempdir().unwrap();
    let dir = ossia_backend::mobimml_piano::model_dir(home.path());
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(ossia_backend::mobimml_piano::FILENAME), b"old").unwrap();
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let result = install_from(
        home.path(),
        rx,
        Arc::new(Mutex::new(State::default())),
        0,
        &format!("http://{address}/model"),
        3,
        "not-the-hash",
    )
    .await;
    server.join().unwrap();
    assert!(result.unwrap_err().message.contains("checksum"));
    assert_eq!(
        fs::read(dir.join(ossia_backend::mobimml_piano::FILENAME)).unwrap(),
        b"old"
    );
}

#[tokio::test]
async fn verified_download_is_installed() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0; 1024];
        let _ = stream.read(&mut buf).unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nnew")
            .unwrap();
    });
    let home = tempfile::tempdir().unwrap();
    let dir = ossia_backend::mobimml_piano::model_dir(home.path());
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(ossia_backend::mobimml_piano::FILENAME), b"old").unwrap();
    let (_tx, rx) = tokio::sync::watch::channel(false);
    let expected = Sha256::digest(b"new")
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let state = Arc::new(Mutex::new(State::default()));
    install_from(
        home.path(),
        rx,
        state.clone(),
        0,
        &format!("http://{address}/model"),
        3,
        &expected,
    )
    .await
    .unwrap();
    server.join().unwrap();
    assert_eq!(
        fs::read(dir.join(ossia_backend::mobimml_piano::FILENAME)).unwrap(),
        b"new"
    );
    assert_eq!(state.lock().unwrap().progress, 100);
}

#[tokio::test]
async fn cancellation_during_download_removes_staging_file() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0; 1024];
        let _ = stream.read(&mut buf).unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\na")
            .unwrap();
        std::thread::sleep(Duration::from_millis(500));
    });
    let home = tempfile::tempdir().unwrap();
    let (sender, receiver) = tokio::sync::watch::channel(false);
    let cancel = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        sender.send(true).unwrap();
    });
    let result = install_from(
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        &format!("http://{address}/model"),
        100,
        "unused",
    )
    .await;
    cancel.await.unwrap();
    server.join().unwrap();
    assert!(result.unwrap_err().message.contains("cancelled"));
    assert_eq!(
        fs::read_dir(home.path().join("models/audio/mobimml-piano"))
            .unwrap()
            .count(),
        0
    );
}
