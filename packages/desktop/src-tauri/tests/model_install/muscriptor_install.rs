use super::*;

#[test]
fn same_size_corruption_is_reported_per_variant() {
    if !ossia_backend::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    for variant in ossia_backend::muscriptor::VARIANTS {
        let model = ossia_backend::muscriptor::model(variant);
        let dir = ossia_backend::muscriptor::release_dir(home.path(), variant, &model);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, size, _) in model.files {
            std::fs::File::create(dir.join(name))
                .unwrap()
                .set_len(*size)
                .unwrap();
        }
    }
    for model in Manager::default().status(home.path()).unwrap().models {
        assert!(!model.installed && model.error.unwrap().contains("checksum mismatch"));
        assert!(model.installed_version.is_some());
    }
}

#[test]
fn status_marks_medium_fp16_as_recommended() {
    let home = tempfile::tempdir().unwrap();
    let status = Manager::default().status(home.path()).unwrap();
    let recommended: Vec<_> = status
        .models
        .iter()
        .filter(|model| model.recommended)
        .map(|model| model.model)
        .collect();
    assert_eq!(recommended, vec![MuscriptorVariant::MediumFp16]);
}

#[test]
fn cancel_downloading_stops_active_and_waiting_models_only() {
    let manager = Manager::default();
    let (cancel, receiver) = tokio::sync::watch::channel(false);
    let task = manager.task(MuscriptorVariant::SmallFp32);
    *task.lock().unwrap() = State {
        downloading: true,
        waiting: true,
        cancel: Some(cancel),
        ..Default::default()
    };
    assert_eq!(
        manager.cancel_downloading(),
        vec![MuscriptorVariant::SmallFp32]
    );
    assert!(*receiver.borrow());
    assert!(!task.lock().unwrap().downloading);
    assert!(manager.cancel_downloading().is_empty());
}

#[test]
fn failed_download_disables_only_its_model_and_ignores_stale_failures() {
    let home = tempfile::tempdir().unwrap();
    let preferences = ossia_types::UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![
            MuscriptorVariant::SmallFp32,
            MuscriptorVariant::MediumFp8,
        ]),
        ..Default::default()
    };
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let state = Mutex::new(State {
        generation: 2,
        downloading: true,
        ..Default::default()
    });
    finish_install(
        home.path(),
        &state,
        1,
        MuscriptorVariant::SmallFp32,
        Err(failure("stale")),
    );
    assert_eq!(
        ossia_backend::preferences::load(home.path())
            .unwrap()
            .muscriptor_models()
            .len(),
        2
    );
    finish_install(
        home.path(),
        &state,
        2,
        MuscriptorVariant::SmallFp32,
        Err(failure("download failed")),
    );
    let saved = ossia_backend::preferences::load(home.path()).unwrap();
    assert!(saved.muscriptor_enabled);
    assert_eq!(
        saved.muscriptor_models(),
        vec![MuscriptorVariant::MediumFp8]
    );
    assert_eq!(
        state.lock().unwrap().error.as_deref(),
        Some("download failed")
    );
}

#[test]
fn failed_reinstall_keeps_existing_model_enabled() {
    if !ossia_backend::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let model = MuscriptorVariant::SmallFp32;
    let preferences = ossia_types::UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![model]),
        ..Default::default()
    };
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let dir = ossia_backend::muscriptor::model_dir(home.path(), model);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, size, _) in ossia_backend::muscriptor::model(model).files {
        std::fs::File::create(dir.join(name))
            .unwrap()
            .set_len(*size)
            .unwrap();
    }
    let state = Mutex::new(State::default());
    finish_install(
        home.path(),
        &state,
        0,
        model,
        Err(failure("download failed")),
    );
    assert_eq!(
        ossia_backend::preferences::load(home.path())
            .unwrap()
            .muscriptor_models(),
        vec![model]
    );
    assert_eq!(
        state.lock().unwrap().error.as_deref(),
        Some("download failed")
    );
}

#[test]
fn corrupt_old_model_keeps_identity_and_selection() {
    if !ossia_backend::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let variant = MuscriptorVariant::SmallFp32;
    let previous = ossia_backend::muscriptor::releases(variant)[0];
    let dir = ossia_backend::muscriptor::release_dir(home.path(), variant, &previous);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, size, _) in previous.files {
        std::fs::File::create(dir.join(name))
            .unwrap()
            .set_len(*size)
            .unwrap();
    }
    let preferences = ossia_types::UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![variant]),
        ..Default::default()
    };
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let status = Manager::default().status(home.path()).unwrap();
    let model = status
        .models
        .iter()
        .find(|entry| entry.model == variant)
        .unwrap();
    assert!(!model.installed);
    assert!(!model.update_available);
    assert!(model
        .error
        .as_deref()
        .unwrap()
        .contains("checksum mismatch"));
    assert_eq!(model.installed_version.as_deref(), Some(previous.revision));
    assert_eq!(model.installed_source.as_deref(), Some(previous.repository));
    assert_eq!(
        model.target_source,
        ossia_backend::muscriptor::model(variant).repository
    );
    assert!(!model.downloading);
    assert_eq!(
        ossia_backend::muscriptor::active(home.path(), variant).worker,
        Some("small-fp32")
    );
    let state = Mutex::new(State::default());
    finish_install(
        home.path(),
        &state,
        0,
        variant,
        Err(failure("network failed")),
    );
    assert_eq!(
        ossia_backend::preferences::load(home.path())
            .unwrap()
            .muscriptor_models(),
        vec![variant]
    );
    assert!(dir.exists());
}

#[tokio::test]
#[ignore = "downloads the current Small FP32 model and needs OSSIA_TEST_LEGACY_MUSCRIPTOR_DIR"]
async fn upgrades_a_real_legacy_model_and_cleans_it_after_the_user_finishes() {
    let old_source =
        std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_LEGACY_MUSCRIPTOR_DIR").unwrap());
    let home = tempfile::tempdir().unwrap();
    let variant = MuscriptorVariant::SmallFp32;
    let previous = ossia_backend::muscriptor::releases(variant)[0];
    let old_dir = ossia_backend::muscriptor::release_dir(home.path(), variant, &previous);
    std::fs::create_dir_all(&old_dir).unwrap();
    for (name, _, _) in previous.files {
        std::fs::hard_link(old_source.join(name), old_dir.join(name)).unwrap();
    }
    let preferences = ossia_types::UiPreferences {
        update_source: ossia_types::UpdateSource::Github,
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![variant]),
        ..Default::default()
    };
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let user = ossia_backend::model_lease::shared(
        home.path(),
        ossia_backend::muscriptor::lease_name(variant),
    )
    .unwrap();
    let manager = Manager::default();
    assert!(manager.status(home.path()).unwrap().models[0].update_available);
    manager.reinstall(home.path().to_owned(), variant);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(300);
    loop {
        let status = manager.status(home.path()).unwrap();
        let current = status
            .models
            .iter()
            .find(|model| model.model == variant)
            .unwrap();
        if !current.downloading {
            assert!(current.error.is_none(), "{:?}", current.error);
            assert!(!current.update_available);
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
    assert!(ossia_backend::muscriptor::installed(home.path(), variant));
}

#[tokio::test]
async fn different_models_download_at_the_same_time() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let server = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut streams = Vec::new();
        while streams.len() < 2 && std::time::Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    stream
                        .set_read_timeout(Some(Duration::from_secs(2)))
                        .unwrap();
                    let mut request = [0u8; 1024];
                    assert!(stream.read(&mut request).unwrap() > 0);
                    streams.push(stream);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => panic!("accept failed: {error}"),
            }
        }
        assert_eq!(
            streams.len(),
            2,
            "both downloads should reach the server before either finishes"
        );
        for mut stream in streams {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ntest")
                .unwrap();
        }
    });
    let home = tempfile::tempdir().unwrap();
    let (sender_a, receiver_a) = tokio::sync::watch::channel(false);
    let (sender_b, receiver_b) = tokio::sync::watch::channel(false);
    let base = format!("http://{address}");
    let files = [(
        "model.onnx",
        4,
        "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
    )];
    let download = |receiver, variant| {
        install_from(
            home.path(),
            receiver,
            Arc::new(Mutex::new(State::default())),
            0,
            &base,
            &files,
            variant,
            |path: &Path| File::create(path),
        )
    };
    let (first, second) = tokio::join!(
        download(receiver_a, MuscriptorVariant::SmallFp32),
        download(receiver_b, MuscriptorVariant::MediumFp16),
    );
    first.unwrap();
    second.unwrap();
    drop((sender_a, sender_b));
    server.join().unwrap();
    for variant in [MuscriptorVariant::SmallFp32, MuscriptorVariant::MediumFp16] {
        assert_eq!(
            fs::read(ossia_backend::muscriptor::model_dir(home.path(), variant).join("model.onnx"))
                .unwrap(),
            b"test"
        );
    }
}

#[tokio::test]
async fn queued_download_can_be_cancelled_without_affecting_the_active_download() {
    let home = tempfile::tempdir().unwrap();
    let guard = install_lock(MuscriptorVariant::SmallFp32).lock().await;
    let (sender, receiver) = tokio::sync::watch::channel(false);
    let state = Arc::new(Mutex::new(State::default()));
    let path = home.path().to_path_buf();
    let waiting = tokio::spawn(async move {
        install_from(
            &path,
            receiver,
            state,
            0,
            "http://127.0.0.1:1",
            &[],
            MuscriptorVariant::SmallFp32,
            |path: &Path| File::create(path),
        )
        .await
    });
    sender.send(true).unwrap();
    assert!(waiting
        .await
        .unwrap()
        .unwrap_err()
        .message
        .contains("cancelled"));
    assert!(
        !ossia_backend::muscriptor::model_dir(home.path(), MuscriptorVariant::SmallFp32).exists()
    );
    drop(guard);
}

#[tokio::test]
async fn cancellation_before_download_leaves_no_model() {
    let home = tempfile::tempdir().unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(true);
    let result = install(
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        MuscriptorVariant::MediumFp8,
    )
    .await;
    assert!(result.is_err());
    assert!(
        !ossia_backend::muscriptor::model_dir(home.path(), MuscriptorVariant::MediumFp8).exists()
    );
}

#[tokio::test]
#[ignore = "downloads the pinned Medium FP8 model"]
async fn downloads_and_checks_the_pinned_model() {
    let home = tempfile::tempdir().unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    install(
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        MuscriptorVariant::MediumFp8,
    )
    .await
    .unwrap();
    assert!(ossia_backend::muscriptor::installed(
        home.path(),
        MuscriptorVariant::MediumFp8
    ));
}

#[tokio::test]
async fn checksum_failure_does_not_install_partial_model() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let _ = stream.read(&mut request);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ntest")
            .unwrap();
    });
    let home = tempfile::tempdir().unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let error = install_from(
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        &format!("http://{address}"),
        &[("model.onnx", 4, "wrong")],
        MuscriptorVariant::MediumFp8,
        |path: &Path| File::create(path),
    )
    .await
    .unwrap_err();
    server.join().unwrap();
    assert!(error.message.contains("checksum"));
    assert!(
        !ossia_backend::muscriptor::model_dir(home.path(), MuscriptorVariant::MediumFp8).exists()
    );
    assert_eq!(
        std::fs::read_dir(home.path().join("models/audio/muscriptor"))
            .unwrap()
            .count(),
        0
    );
}

#[tokio::test]
async fn cancellation_during_download_removes_staging_files() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let _ = stream.read(&mut request);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\na")
            .unwrap();
        std::thread::sleep(Duration::from_millis(500));
    });
    let home = tempfile::tempdir().unwrap();
    let (sender, receiver) = tokio::sync::watch::channel(false);
    let cancel = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let _ = sender.send(true);
    });
    let error = install_from(
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        &format!("http://{address}"),
        &[("model.onnx", 100, "unused")],
        MuscriptorVariant::MediumFp8,
        |path: &Path| File::create(path),
    )
    .await
    .unwrap_err();
    cancel.await.unwrap();
    server.join().unwrap();
    assert!(error.message.contains("cancelled"));
    assert_eq!(
        std::fs::read_dir(home.path().join("models/audio/muscriptor"))
            .unwrap()
            .count(),
        0
    );
}

#[tokio::test]
async fn model_variants_install_independently() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        for _ in 0..3 {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 1024];
            let _ = stream.read(&mut request);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ntest")
                .unwrap();
        }
    });
    let home = tempfile::tempdir().unwrap();
    for variant in ossia_backend::muscriptor::VARIANTS {
        let (_sender, receiver) = tokio::sync::watch::channel(false);
        install_from(
            home.path(),
            receiver,
            Arc::new(Mutex::new(State::default())),
            0,
            &format!("http://{address}"),
            &[(
                "test.onnx",
                4,
                "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
            )],
            variant,
            |path: &Path| File::create(path),
        )
        .await
        .unwrap();
    }
    server.join().unwrap();
    for variant in ossia_backend::muscriptor::VARIANTS {
        assert_eq!(
            std::fs::read(
                ossia_backend::muscriptor::model_dir(home.path(), variant).join("test.onnx")
            )
            .unwrap(),
            b"test"
        );
    }
}

#[tokio::test]
#[ignore = "downloads the pinned Small FP32 and Medium FP16 models"]
async fn downloads_and_checks_additional_models() {
    let home = tempfile::tempdir().unwrap();
    for variant in [MuscriptorVariant::SmallFp32, MuscriptorVariant::MediumFp16] {
        let (_sender, receiver) = tokio::sync::watch::channel(false);
        install(
            home.path(),
            receiver,
            Arc::new(Mutex::new(State::default())),
            0,
            variant,
        )
        .await
        .unwrap();
        assert!(ossia_backend::muscriptor::installed(home.path(), variant));
    }
}

#[tokio::test]
async fn interrupted_download_preserves_existing_model() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let _ = stream.read(&mut request);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nshort")
            .unwrap();
    });
    let home = tempfile::tempdir().unwrap();
    let variant = MuscriptorVariant::SmallFp32;
    let installed = ossia_backend::muscriptor::model_dir(home.path(), variant);
    std::fs::create_dir_all(&installed).unwrap();
    std::fs::write(installed.join("existing"), b"keep").unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    assert!(install_from(
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        &format!("http://{address}"),
        &[("model.onnx", 100, "unused")],
        variant,
        |path: &Path| File::create(path)
    )
    .await
    .is_err());
    server.join().unwrap();
    assert_eq!(std::fs::read(installed.join("existing")).unwrap(), b"keep");
    assert_eq!(
        std::fs::read_dir(home.path().join("models/audio/muscriptor"))
            .unwrap()
            .count(),
        1
    );
}

#[tokio::test]
async fn disk_full_preserves_existing_model_and_cleans_staging() {
    use std::io::{Read, Write};
    struct FullDisk;
    impl Write for FullDisk {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from_raw_os_error(28))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let _ = stream.read(&mut request);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\ntest")
            .unwrap();
    });
    let home = tempfile::tempdir().unwrap();
    let variant = MuscriptorVariant::MediumFp16;
    let installed = ossia_backend::muscriptor::model_dir(home.path(), variant);
    std::fs::create_dir_all(&installed).unwrap();
    std::fs::write(installed.join("existing"), b"keep").unwrap();
    let (_sender, receiver) = tokio::sync::watch::channel(false);
    let error = install_from(
        home.path(),
        receiver,
        Arc::new(Mutex::new(State::default())),
        0,
        &format!("http://{address}"),
        &[("model.onnx", 4, "unused")],
        variant,
        |_| Ok(FullDisk),
    )
    .await
    .unwrap_err();
    server.join().unwrap();
    assert_eq!(error.code, ErrorCode::StorageError);
    assert!(error.message.contains("space") || error.message.contains("28"));
    assert_eq!(std::fs::read(installed.join("existing")).unwrap(), b"keep");
    assert_eq!(
        std::fs::read_dir(home.path().join("models/audio/muscriptor"))
            .unwrap()
            .count(),
        1
    );
}
#[tokio::test]
async fn delete_removes_only_the_selected_model_and_disables_it() {
    let home = tempfile::tempdir().unwrap();
    let selected = MuscriptorVariant::MediumFp16;
    let other = MuscriptorVariant::MediumFp8;
    for model in [selected, other] {
        std::fs::create_dir_all(ossia_backend::muscriptor::model_dir(home.path(), model)).unwrap();
    }
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.muscriptor_models = Some(vec![selected, other]);
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    Manager::default()
        .delete(home.path(), selected)
        .await
        .unwrap();
    assert!(!ossia_backend::muscriptor::model_dir(home.path(), selected).exists());
    assert!(ossia_backend::muscriptor::model_dir(home.path(), other).exists());
    assert_eq!(
        ossia_backend::preferences::load(home.path())
            .unwrap()
            .muscriptor_models(),
        vec![other]
    );
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
async fn live_download_and_infer(source: ossia_types::UpdateSource) {
    let home = tempfile::tempdir().unwrap();
    let worker = std::env::var_os("OSSIA_TEST_DESKTOP").expect("OSSIA_TEST_DESKTOP is required");
    let audio = std::env::var_os("OSSIA_TEST_MUSCRIPTOR_WAV")
        .expect("OSSIA_TEST_MUSCRIPTOR_WAV is required");
    for variant in ossia_backend::muscriptor::VARIANTS {
        let (_sender, receiver) = tokio::sync::watch::channel(false);
        let state = Arc::new(Mutex::new(State::default()));
        install_from_source(home.path(), receiver, state, 0, variant, source)
            .await
            .unwrap();
        assert!(ossia_backend::muscriptor::installed(home.path(), variant));
        let model = ossia_backend::muscriptor::model(variant);
        let output = home.path().join(format!("{}.mid", variant.id()));
        let status = std::process::Command::new(&worker)
            .arg("__audio_worker")
            .arg("muscriptor")
            .arg(model.worker.unwrap())
            .arg(ossia_backend::muscriptor::model_dir(home.path(), variant))
            .arg(&audio)
            .arg(&output)
            .status()
            .unwrap();
        assert!(status.success(), "{}", variant.id());
        assert!(fs::read(output).unwrap().starts_with(b"MThd"));
    }
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[tokio::test]
#[ignore = "downloads three MuScriptor variants and requires OSSIA_TEST_DESKTOP and OSSIA_TEST_MUSCRIPTOR_WAV"]
async fn downloads_official_models_and_runs_inference() {
    live_download_and_infer(ossia_types::UpdateSource::Github).await;
}

#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
#[tokio::test]
#[ignore = "downloads three MuScriptor variants and requires OSSIA_TEST_DESKTOP and OSSIA_TEST_MUSCRIPTOR_WAV"]
async fn downloads_mirrored_models_and_runs_inference() {
    live_download_and_infer(ossia_types::UpdateSource::Ossia).await;
}
