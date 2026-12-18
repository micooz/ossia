use super::*;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[test]
fn same_size_corruption_is_not_installed() {
    if !ossia_backend::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let release = ossia_backend::duet::target();
    let dir = ossia_backend::duet::release_dir(home.path(), release);
    fs::create_dir_all(&dir).unwrap();
    for (name, size, _) in release.files {
        File::create(dir.join(name))
            .unwrap()
            .set_len(*size)
            .unwrap();
    }
    let status = Manager::new(Model::Duet).status(home.path()).unwrap();
    assert!(!status.installed && status.error.unwrap().contains("checksum mismatch"));
    assert_eq!(status.installed_version.as_deref(), Some(release.revision));
}

async fn test_server() -> (String, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        for body in [b"one".as_slice(), b"two".as_slice(), b"three".as_slice()] {
            let (mut stream, _) = tokio::time::timeout(Duration::from_secs(6), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let mut request = [0; 1024];
            assert!(stream.read(&mut request).await.unwrap() > 0);
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(headers.as_bytes()).await.unwrap();
            stream.write_all(body).await.unwrap();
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
async fn validates_all_files_before_replacing_existing_model() {
    let home = tempfile::tempdir().unwrap();
    let destination = ossia_backend::duet::model_dir(home.path());
    fs::create_dir_all(&destination).unwrap();
    fs::write(destination.join("old"), b"old").unwrap();
    let (url, server) = test_server().await;
    let good = digest(b"one");
    let second = digest(b"two");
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
            hash: &second,
            url: url.clone(),
        },
        DownloadFile {
            name: "third",
            size: 5,
            hash: "invalid",
            url,
        },
    ];
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let result = install_files(
        Model::Duet,
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        &files,
    )
    .await;
    let error = result.unwrap_err();
    assert!(error.message.contains("checksum"), "{error}");
    server.await.unwrap();
    assert_eq!(fs::read(destination.join("old")).unwrap(), b"old");
    assert!(!destination.join("first").exists());
}

#[tokio::test]
async fn installs_three_verified_files_together() {
    let home = tempfile::tempdir().unwrap();
    let (url, server) = test_server().await;
    let first = digest(b"one");
    let second = digest(b"two");
    let third = digest(b"three");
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
            url: url.clone(),
        },
        DownloadFile {
            name: "third",
            size: 5,
            hash: &third,
            url,
        },
    ];
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State::default()));
    install_files(Model::Duet, home.path(), receiver, state.clone(), 0, &files)
        .await
        .unwrap();
    server.await.unwrap();
    let destination = ossia_backend::duet::model_dir(home.path());
    assert_eq!(fs::read(destination.join("first")).unwrap(), b"one");
    assert_eq!(fs::read(destination.join("second")).unwrap(), b"two");
    assert_eq!(fs::read(destination.join("third")).unwrap(), b"three");
    assert_eq!(state.lock().unwrap().progress, 100);
}

#[tokio::test]
async fn cancellation_preserves_an_existing_model_before_download() {
    let home = tempfile::tempdir().unwrap();
    let destination = ossia_backend::duet::model_dir(home.path());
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
        Model::Duet,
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

#[tokio::test]
#[ignore = "downloads the full DuET model from the public Ossia mirror"]
async fn installs_from_ossia_mirror() {
    install_from_mirror(Model::Duet).await;
}

#[tokio::test]
#[ignore = "downloads the full Dettato model from the public Ossia mirror"]
async fn installs_dettato_from_ossia_mirror() {
    install_from_mirror(Model::Dettato).await;
}

async fn install_from_mirror(kind: Model) {
    let home = tempfile::tempdir().unwrap();
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.update_source = ossia_types::UpdateSource::Ossia;
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State::default()));
    install(kind, home.path(), receiver, state.clone(), 0)
        .await
        .unwrap();
    let status = Manager::new(kind).status(home.path()).unwrap();
    assert!(status.installed, "{:?}", status.error);
    assert_eq!(
        status.installed_version.as_deref(),
        Some(kind.bundle().target().revision)
    );
    assert_eq!(state.lock().unwrap().progress, 100);
}

#[tokio::test]
#[ignore = "downloads the full DuET model from Hugging Face into OSSIA_DUET_TEST_HOME"]
async fn installs_from_default_source() {
    install_from_source(Model::Duet, "OSSIA_DUET_TEST_HOME").await;
}

#[tokio::test]
#[ignore = "downloads the full Dettato model into OSSIA_DETTATO_TEST_HOME"]
async fn installs_dettato_from_default_source() {
    install_from_source(Model::Dettato, "OSSIA_DETTATO_TEST_HOME").await;
}

async fn install_from_source(kind: Model, variable: &str) {
    let home = PathBuf::from(std::env::var_os(variable).expect("set an empty isolated test home"));
    fs::create_dir_all(&home).unwrap();
    assert_eq!(
        fs::read_dir(&home).unwrap().count(),
        0,
        "test home must be empty"
    );
    let mut preferences = ossia_backend::preferences::load(&home).unwrap();
    assert_eq!(preferences.update_source, ossia_types::UpdateSource::Github);
    *kind.enabled(&mut preferences) = true;
    ossia_backend::preferences::save(&home, &preferences).unwrap();
    let manager = Manager::new(kind);
    manager.install(home.clone());
    let status = tokio::time::timeout(Duration::from_secs(600), async {
        loop {
            let status = manager.status(&home).unwrap();
            if !status.downloading {
                break status;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    })
    .await
    .expect("installation timed out");
    assert!(
        status.error.is_none(),
        "installation failed: {:?}",
        status.error
    );
    assert!(status.enabled && status.installed);
    assert_eq!(status.progress, 100);
    assert_eq!(
        status.installed_version.as_deref(),
        Some(kind.bundle().target().revision)
    );
}

#[tokio::test]
async fn dettato_deletion_respects_the_worker_lease_and_preserves_duet() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path();
    let duet = ossia_backend::duet::model_dir(path);
    let dettato = ossia_backend::dettato::release_dir(path, ossia_backend::dettato::target());
    fs::create_dir_all(&duet).unwrap();
    fs::create_dir_all(&dettato).unwrap();
    let mut prefs = ossia_backend::preferences::load(path).unwrap();
    prefs.dettato_enabled = true;
    prefs.duet_enabled = true;
    ossia_backend::preferences::save(path, &prefs).unwrap();
    let manager = Manager::new(Model::Dettato);
    let status = manager.status(path).unwrap();
    assert!(status.enabled && !status.installed && status.recommended);
    assert_eq!(status.target_source, "ossia-music/dettato-onnx");
    let guard = ossia_backend::model_lease::shared(path, "dettato").unwrap();
    assert!(manager.delete(path).await.is_err());
    assert!(dettato.is_dir());
    drop(guard);
    manager.delete(path).await.unwrap();
    assert!(!dettato.exists());
    assert!(duet.is_dir());
    let prefs = ossia_backend::preferences::load(path).unwrap();
    assert!(prefs.duet_enabled && !prefs.dettato_enabled);
}
