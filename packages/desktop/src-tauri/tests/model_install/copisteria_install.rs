use super::*;
use sha2::{Digest, Sha256};

use std::io::{Read, Write};

fn test_server() -> (String, std::thread::JoinHandle<()>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        for body in [
            b"one".as_slice(),
            b"two".as_slice(),
            b"six".as_slice(),
            b"ten".as_slice(),
        ] {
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

#[test]
fn corrupt_same_size_model_is_reported_as_recoverable() {
    if !ossia_backend::copisteria::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let directory = ossia_backend::copisteria::model_dir(home.path());
    fs::create_dir_all(&directory).unwrap();
    for (name, size, _) in ossia_backend::copisteria::FILES {
        File::create(directory.join(name))
            .unwrap()
            .set_len(size)
            .unwrap();
    }
    let status = Manager::default().status(home.path()).unwrap();
    assert!(!status.installed);
    assert!(status.error.unwrap().contains("checksum"));
}

#[tokio::test]
async fn validates_every_file_before_replacing_existing_model() {
    let home = tempfile::tempdir().unwrap();
    let destination = ossia_backend::copisteria::model_dir(home.path());
    fs::create_dir_all(&destination).unwrap();
    fs::write(destination.join("old"), b"old").unwrap();
    let (url, server) = test_server();
    let good = digest(b"one");
    let second = digest(b"two");
    let third = digest(b"six");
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
            size: 3,
            hash: &third,
            url: url.clone(),
        },
        DownloadFile {
            name: "fourth",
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
async fn installs_verified_files_together() {
    let home = tempfile::tempdir().unwrap();
    let (url, server) = test_server();
    let first = digest(b"one");
    let second = digest(b"two");
    let third = digest(b"six");
    let fourth = digest(b"ten");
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
            size: 3,
            hash: &third,
            url: url.clone(),
        },
        DownloadFile {
            name: "fourth",
            size: 3,
            hash: &fourth,
            url,
        },
    ];
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State::default()));
    install_files(home.path(), receiver, state.clone(), 0, &files)
        .await
        .unwrap();
    server.join().unwrap();
    let destination = ossia_backend::copisteria::model_dir(home.path());
    assert_eq!(fs::read(destination.join("first")).unwrap(), b"one");
    assert_eq!(fs::read(destination.join("second")).unwrap(), b"two");
    assert_eq!(fs::read(destination.join("third")).unwrap(), b"six");
    assert_eq!(fs::read(destination.join("fourth")).unwrap(), b"ten");
    assert_eq!(state.lock().unwrap().progress, 100);
}

#[tokio::test]
async fn cancellation_preserves_an_existing_model_before_download() {
    let home = tempfile::tempdir().unwrap();
    let destination = ossia_backend::copisteria::model_dir(home.path());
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

#[tokio::test]
async fn superseded_download_cannot_replace_the_installed_revision() {
    let home = tempfile::tempdir().unwrap();
    let destination = ossia_backend::copisteria::model_dir(home.path());
    fs::create_dir_all(&destination).unwrap();
    fs::write(destination.join("old"), b"old").unwrap();
    let (url, server) = test_server();
    let hashes = [
        digest(b"one"),
        digest(b"two"),
        digest(b"six"),
        digest(b"ten"),
    ];
    let files: Vec<_> = ["first", "second", "third", "fourth"]
        .into_iter()
        .zip(&hashes)
        .map(|(name, hash)| DownloadFile {
            name,
            size: 3,
            hash,
            url: url.clone(),
        })
        .collect();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State {
        generation: 1,
        ..State::default()
    }));
    let result = install_files(home.path(), receiver, state, 0, &files).await;
    server.join().unwrap();
    assert!(result.unwrap_err().message.contains("cancelled"));
    assert_eq!(fs::read(destination.join("old")).unwrap(), b"old");
    assert!(!destination.join("first").exists());
}

#[tokio::test]
#[ignore = "downloads the pinned Copisteria model files from Hugging Face"]
async fn installs_pinned_model_from_hugging_face() {
    let home = tempfile::tempdir().unwrap();
    let (sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State::default()));
    install(home.path(), receiver, state.clone(), 0)
        .await
        .unwrap();
    drop(sender);
    ossia_backend::copisteria::verify_with(home.path(), &|| Ok(())).unwrap();
    assert!(ossia_backend::copisteria::installed(home.path()));
    assert_eq!(state.lock().unwrap().progress, 100);
}
