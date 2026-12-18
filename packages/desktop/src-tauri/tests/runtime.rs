use super::*;

#[test]
fn quit_request_is_single_flight_and_waits_for_approval() {
    let quit = QuitState::new();
    assert!(quit.request());
    assert!(!quit.request());
    assert!(quit.stopping());
    assert!(!quit.approved());
    quit.approve();
    assert!(quit.approved());
}

#[tokio::test]
async fn status_before_runtime_discovery_is_not_an_error() {
    let root = tempfile::tempdir().unwrap();
    let config = server::Config {
        home: root.path().into(),
        port: 0,
        engine_root: root.path().join("engine"),
        docs_root: root.path().join("docs"),
        static_dir: None,
        dev_origin: None,
        listen: None,
        public_url: None,
    };
    let status = snapshot(&config).await;
    assert!(status.runtime.is_none());
    assert!(status.error.is_none(), "{:?}", status.error);

    // Invalid discovery data must still surface as a real configuration error.
    std::fs::create_dir(root.path().join("run")).unwrap();
    std::fs::write(root.path().join("run/runtime.json"), b"invalid").unwrap();
    let status = snapshot(&config).await;
    assert_eq!(status.error.unwrap().code, ErrorCode::StorageError);
}

#[tokio::test]
async fn snapshot_reports_normalized_data_paths() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("library");
    let engine = root.path().join("engine");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&engine).unwrap();
    let home = home.canonicalize().unwrap();
    let engine = engine.canonicalize().unwrap();
    let config = server::Config {
        home: home.clone(),
        port: 0,
        engine_root: engine.clone(),
        docs_root: root.path().join("docs"),
        static_dir: None,
        dev_origin: None,
        listen: None,
        public_url: None,
    };

    let status = snapshot(&config).await;

    assert_eq!(status.home, path_text(&home));
    assert_eq!(status.engine_root, path_text(&engine));
    assert!(!status.home.contains(r"\\?\"));
    assert!(!status.engine_root.contains(r"\\?\"));
}

#[tokio::test]
#[ignore = "requires OSSIA_TEST_EXECUTABLE and OSSIA_TEST_LILYPOND_ROOT"]
async fn changing_lan_access_restarts_the_running_backend() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().canonicalize().unwrap();
    let executable = std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let engine = std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let config = server::Config {
        home: home.clone(),
        port: 0,
        engine_root: engine,
        docs_root: root.path().join("docs"),
        static_dir: None,
        dev_origin: None,
        listen: None,
        public_url: None,
    };
    let mut runtime = server::ensure_runtime_owned(&config, &executable, std::process::id())
        .await
        .unwrap();
    for enabled in [true, false] {
        let guard = ossia_backend::preferences::lock(&home).unwrap();
        let mut settings = ossia_backend::preferences::load(&home).unwrap();
        settings.lan_access = enabled;
        ossia_backend::preferences::save(&home, &settings).unwrap();
        let previous_id = runtime.runtime.instance_id;
        runtime = restart_after_preferences_save(&config, guard, &executable, std::process::id())
            .await
            .unwrap();
        assert_ne!(runtime.runtime.instance_id, previous_id);
        assert_eq!(
            ossia_backend::preferences::load(&home).unwrap().lan_access,
            enabled
        );
        assert_eq!(
            ipc::connect(&home).await.unwrap().runtime.instance_id,
            runtime.runtime.instance_id
        );
    }
    stop_runtime(&config).await.unwrap();
}

#[tokio::test]
#[ignore = "requires OSSIA_TEST_EXECUTABLE and OSSIA_TEST_LILYPOND_ROOT"]
async fn startup_migrates_when_an_agent_started_the_backend() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().canonicalize().unwrap();
    let library = ossia_library::Library::open(&home).unwrap();
    library.finish_initial_documents().unwrap();
    drop(library);
    let executable = std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_EXECUTABLE").unwrap());
    let engine = std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let config = server::Config {
        home: home.clone(),
        port: 0,
        engine_root: engine,
        docs_root: home.join("docs"),
        static_dir: None,
        dev_origin: None,
        listen: None,
        public_url: None,
    };
    let old = server::ensure_runtime(&config, &executable).await.unwrap();
    let source = home.join("audio/beat-this/revision/model");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, b"model").unwrap();
    let database = rusqlite::Connection::open(home.join("library.sqlite")).unwrap();
    let job_id = ossia_backend::JobId::new().to_string();
    let body = json!({"jobId":job_id,"documentId":null,"kind":"test","state":"queued",
        "sourceHash":null,"phase":"queued","result":null,"error":null});
    database.execute("INSERT INTO jobs(job_id,kind,state,body,created_at,updated_at) VALUES (?1,'test','queued',?2,0,0)", rusqlite::params![job_id, body.to_string()]).unwrap();
    let error = prepare_model_migration_with_timeout(&config, Duration::from_millis(250))
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::LibraryBusy);
    assert!(ipc::connect(&home).await.is_ok());
    assert!(source.exists());
    database
        .execute("DELETE FROM jobs WHERE job_id=?1", [&job_id])
        .unwrap();
    drop(database);
    prepare_model_migration(&config).await.unwrap();
    assert_eq!(
        std::fs::read(home.join("models/audio/beat-this/revision/model")).unwrap(),
        b"model"
    );
    let new = server::ensure_runtime_owned(&config, &executable, std::process::id())
        .await
        .unwrap();
    assert_ne!(old.runtime.instance_id, new.runtime.instance_id);
    assert!(ipc::call(&old.endpoint, "status", json!({})).await.is_ok());
    stop_runtime(&config).await.unwrap();
}

#[tokio::test]
async fn migration_waits_for_library_lock_release() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().canonicalize().unwrap();
    let library = ossia_library::Library::open(&home).unwrap();
    let source = home.join("audio/model/file");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, b"data").unwrap();
    let config = server::Config {
        home: home.clone(),
        port: 0,
        engine_root: home.join("engine"),
        docs_root: home.join("docs"),
        static_dir: None,
        dev_origin: None,
        listen: None,
        public_url: None,
    };
    let release = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(250)).await;
        drop(library);
    });
    prepare_model_migration_with_timeout(&config, Duration::from_secs(3))
        .await
        .unwrap();
    release.await.unwrap();
    assert_eq!(
        std::fs::read(home.join("models/audio/model/file")).unwrap(),
        b"data"
    );
}

#[tokio::test]
async fn migration_timeout_preserves_files_while_library_is_busy() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().canonicalize().unwrap();
    let _library = ossia_library::Library::open(&home).unwrap();
    let source = home.join("audio/model/file");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, b"data").unwrap();
    let config = server::Config {
        home: home.clone(),
        port: 0,
        engine_root: home.join("engine"),
        docs_root: home.join("docs"),
        static_dir: None,
        dev_origin: None,
        listen: None,
        public_url: None,
    };
    let error = prepare_model_migration_with_timeout(&config, Duration::from_millis(150))
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::LibraryBusy);
    assert_eq!(std::fs::read(source).unwrap(), b"data");
}

#[test]
fn exit_flushes_the_last_event_before_process_termination() {
    const CHILD: &str = "OSSIA_TEST_DESKTOP_EXIT";
    if std::env::var_os(CHILD).is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("exit_flushes_the_last_event_before_process_termination")
            .env(CHILD, "1")
            .env_remove("OSSIA_LOG")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let home = tempfile::tempdir().unwrap();
    ossia_backend::diagnostics::init(home.path(), "desktop");
    let quit = QuitState::new();
    quit.approve_update();
    assert!(quit.approved());
    quit.record_exit();
    let path = std::fs::read_dir(home.path().join("logs"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .unwrap();
    let records = std::fs::read_to_string(path).unwrap();
    assert!(records.lines().any(|line| {
        let event: serde_json::Value = serde_json::from_str(line).unwrap();
        event["event"] == "desktop.stop" && event["action"] == "update"
    }));
}
