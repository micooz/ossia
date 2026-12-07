use super::*;

#[tokio::test]
async fn language_replacement_waits_for_active_recognition_and_can_be_cancelled() {
    let home = tempfile::tempdir().unwrap();
    let recognition = ossia_backend::model_lease::shared(home.path(), "audiveris").unwrap();
    let (cancel, mut receiver) = tokio::sync::watch::channel(false);
    let mut waiting = Box::pin(wait_for_mutation(home.path(), &mut receiver));
    assert!(
        tokio::time::timeout(Duration::from_millis(100), &mut waiting)
            .await
            .is_err()
    );
    cancel.send(true).unwrap();
    assert!(waiting.await.unwrap_err().message.contains("cancelled"));
    drop(recognition);
    let (_cancel, mut receiver) = tokio::sync::watch::channel(false);
    assert!(wait_for_mutation(home.path(), &mut receiver).await.is_ok());
}

#[test]
fn failed_initial_download_disables_only_its_language() {
    let home = tempfile::tempdir().unwrap();
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.audiveris_languages = vec![AudiverisLanguage::Eng, AudiverisLanguage::ChiSim];
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let tasks = Mutex::new(HashMap::from([(
        AudiverisLanguage::Eng,
        Task {
            generation: 2,
            downloading: true,
            ..Default::default()
        },
    )]));
    finish_download(
        home.path(),
        &tasks,
        AudiverisLanguage::Eng,
        1,
        Err(failure("stale")),
        true,
    );
    assert_eq!(
        ossia_backend::preferences::load(home.path())
            .unwrap()
            .audiveris_languages
            .len(),
        2
    );
    finish_download(
        home.path(),
        &tasks,
        AudiverisLanguage::Eng,
        2,
        Err(failure("failed")),
        true,
    );
    assert_eq!(
        ossia_backend::preferences::load(home.path())
            .unwrap()
            .audiveris_languages,
        vec![AudiverisLanguage::ChiSim]
    );
    assert_eq!(
        tasks.lock().unwrap()[&AudiverisLanguage::Eng]
            .error
            .as_deref(),
        Some("failed")
    );
}

#[test]
fn failed_update_preserves_selection_and_existing_data() {
    let home = tempfile::tempdir().unwrap();
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.audiveris_languages = vec![AudiverisLanguage::Eng];
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    let path = ocr_data::path(home.path(), AudiverisLanguage::Eng);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"existing").unwrap();
    let tasks = Mutex::new(HashMap::from([(
        AudiverisLanguage::Eng,
        Task {
            generation: 1,
            downloading: true,
            ..Default::default()
        },
    )]));
    finish_download(
        home.path(),
        &tasks,
        AudiverisLanguage::Eng,
        1,
        Err(failure("update failed")),
        false,
    );
    assert_eq!(
        ossia_backend::preferences::load(home.path())
            .unwrap()
            .audiveris_languages,
        vec![AudiverisLanguage::Eng]
    );
    assert_eq!(fs::read(path).unwrap(), b"existing");
}

#[test]
fn cancel_downloading_stops_only_active_languages() {
    let manager = AudiverisLanguageManager::default();
    let (cancel, receiver) = tokio::sync::watch::channel(false);
    manager.tasks.lock().unwrap().insert(
        AudiverisLanguage::Eng,
        Task {
            downloading: true,
            cancel: Some(cancel),
            ..Default::default()
        },
    );
    assert_eq!(manager.cancel_downloading(), vec![AudiverisLanguage::Eng]);
    assert!(*receiver.borrow());
    assert!(manager.cancel_downloading().is_empty());
}

#[test]
fn status_tracks_enabled_and_existing_files_independently() {
    let home = tempfile::tempdir().unwrap();
    let manager = AudiverisLanguageManager::default();
    let states = manager.status(home.path(), &[AudiverisLanguage::Eng]);
    assert!(states[0].enabled);
    assert!(!states[0].installed);
    assert!(!states[1].enabled);
}

#[tokio::test]
async fn cancelled_download_does_not_create_language_data() {
    let home = tempfile::tempdir().unwrap();
    let (cancel, receiver) = tokio::sync::watch::channel(false);
    cancel.send(true).unwrap();
    let tasks = Arc::new(Mutex::new(HashMap::new()));
    assert!(
        download(home.path(), AudiverisLanguage::Eng, receiver, tasks, 0)
            .await
            .is_err()
    );
    assert!(!installed(home.path(), AudiverisLanguage::Eng));
}

#[tokio::test]
#[ignore = "downloads upstream OCR language data"]
async fn downloads_and_checks_both_languages() {
    let home = tempfile::tempdir().unwrap();
    let tasks = Arc::new(Mutex::new(HashMap::new()));
    for language in LANGUAGES {
        tasks.lock().unwrap().insert(language, Task::default());
        let (_cancel, receiver) = tokio::sync::watch::channel(false);
        download(home.path(), language, receiver, tasks.clone(), 0)
            .await
            .unwrap();
        assert!(installed(home.path(), language));
    }
}

#[test]
fn identifies_older_data_by_checksum_until_replaced() {
    static RELEASES: &[ocr_data::Release] = &[
        ocr_data::Release {
            version: "old",
            english: (
                3,
                "cba06b5736faf67e54b07b561eae94395e774c517a7d910a54369e1263ccfbd4",
            ),
            chinese: (0, ""),
        },
        ocr_data::Release {
            version: "new",
            english: (
                3,
                "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437",
            ),
            chinese: (0, ""),
        },
    ];
    let home = tempfile::tempdir().unwrap();
    let path = ocr_data::path(home.path(), AudiverisLanguage::Eng);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"old").unwrap();
    assert_eq!(
        version_from(home.path(), AudiverisLanguage::Eng, RELEASES),
        Some("old")
    );
    fs::write(&path, b"new").unwrap();
    assert_eq!(
        version_from(home.path(), AudiverisLanguage::Eng, RELEASES),
        Some("new")
    );
    fs::write(&path, b"bad").unwrap();
    assert_eq!(
        version_from(home.path(), AudiverisLanguage::Eng, RELEASES),
        None
    );
}

#[tokio::test]
async fn cancelled_update_keeps_existing_file() {
    let home = tempfile::tempdir().unwrap();
    let path = ocr_data::path(home.path(), AudiverisLanguage::Eng);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"old data").unwrap();
    let (cancel, receiver) = tokio::sync::watch::channel(false);
    cancel.send(true).unwrap();
    let tasks = Arc::new(Mutex::new(HashMap::new()));
    assert!(
        download(home.path(), AudiverisLanguage::Eng, receiver, tasks, 0)
            .await
            .is_err()
    );
    assert_eq!(fs::read(path).unwrap(), b"old data");
}
#[test]
fn delete_removes_only_the_selected_language_and_disables_it() {
    let home = tempfile::tempdir().unwrap();
    let directory = home.path().join("models/omr/tessdata");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        ocr_data::path(home.path(), AudiverisLanguage::Eng),
        b"english",
    )
    .unwrap();
    std::fs::write(
        ocr_data::path(home.path(), AudiverisLanguage::ChiSim),
        b"chinese",
    )
    .unwrap();
    let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
    preferences.audiveris_languages = vec![AudiverisLanguage::Eng, AudiverisLanguage::ChiSim];
    ossia_backend::preferences::save(home.path(), &preferences).unwrap();
    AudiverisLanguageManager::default()
        .delete(home.path(), AudiverisLanguage::Eng)
        .unwrap();
    assert!(!ocr_data::path(home.path(), AudiverisLanguage::Eng).exists());
    assert!(ocr_data::path(home.path(), AudiverisLanguage::ChiSim).exists());
    assert_eq!(
        ossia_backend::preferences::load(home.path())
            .unwrap()
            .audiveris_languages,
        vec![AudiverisLanguage::ChiSim]
    );
}
