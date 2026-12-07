use super::*;

#[test]
fn status_marks_beat_this_as_recommended() {
    let home = tempfile::tempdir().unwrap();
    assert!(Manager::default().status(home.path()).unwrap().recommended);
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
