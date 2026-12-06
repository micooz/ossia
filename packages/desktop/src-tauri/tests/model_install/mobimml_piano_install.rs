use super::*;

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
