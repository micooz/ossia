use super::*;

fn write(home: &Path, path: &str, bytes: &[u8]) {
    let path = home.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn migrates_models_and_keeps_job_data() {
    let home = tempfile::tempdir().unwrap();
    for path in [
        "audio/muscriptor/v1/model",
        "audio/muscriptor/v2/model",
        "audio/beat-this/v1/model",
        "audio/mobimml-piano/v1/model",
        "omr/audiveris/5.11.0/app",
        "omr/tessdata/eng.traineddata",
        "omr/jobs/local/input",
        "imports/audio/muscriptor/cache",
    ] {
        write(home.path(), path, path.as_bytes());
    }
    migrate_desktop(home.path()).unwrap();
    for path in [
        "audio/muscriptor/v1/model",
        "audio/muscriptor/v2/model",
        "audio/beat-this/v1/model",
        "audio/mobimml-piano/v1/model",
        "omr/audiveris/5.11.0/app",
        "omr/tessdata/eng.traineddata",
    ] {
        assert_eq!(
            fs::read(home.path().join("models").join(path)).unwrap(),
            path.as_bytes()
        );
    }
    assert!(home.path().join("omr/jobs/local/input").exists());
    assert!(home.path().join("imports/audio/muscriptor/cache").exists());
    assert!(!home.path().join("audio").exists());
    migrate_desktop(home.path()).unwrap();
}

#[test]
fn merges_disjoint_entries_and_preserves_conflicts_for_retry() {
    let home = tempfile::tempdir().unwrap();
    write(home.path(), "audio/muscriptor/v1/model", b"old");
    write(home.path(), "models/audio/muscriptor/v1/model", b"new");
    write(home.path(), "audio/muscriptor/v2/model", b"other");
    let error = migrate_desktop(home.path()).unwrap_err().to_string();
    assert!(error.contains("destination already exists"));
    let model_path = ["audio", "muscriptor", "v1", "model"]
        .iter()
        .collect::<std::path::PathBuf>();
    assert!(error.contains(&*model_path.to_string_lossy()));
    assert_eq!(
        fs::read(home.path().join("audio/muscriptor/v1/model")).unwrap(),
        b"old"
    );
    assert_eq!(
        fs::read(home.path().join("models/audio/muscriptor/v1/model")).unwrap(),
        b"new"
    );
    fs::remove_file(home.path().join("models/audio/muscriptor/v1/model")).unwrap();
    migrate_desktop(home.path()).unwrap();
    assert_eq!(
        fs::read(home.path().join("models/audio/muscriptor/v1/model")).unwrap(),
        b"old"
    );
    assert_eq!(
        fs::read(home.path().join("models/audio/muscriptor/v2/model")).unwrap(),
        b"other"
    );
}

#[test]
fn rejects_migration_while_backend_owns_library() {
    let home = tempfile::tempdir().unwrap();
    write(home.path(), "audio/beat-this/v1/model", b"model");
    let library = ossia_library::Library::open(home.path()).unwrap();
    assert!(!library_lock_available(home.path()).unwrap());
    let error = migrate_desktop(home.path()).unwrap_err().to_string();
    assert!(error.contains("Exit the running Ossia backend"));
    assert!(home.path().join("audio/beat-this/v1/model").exists());
    migrate_backend(home.path()).unwrap();
    drop(library);
    assert!(library_lock_available(home.path()).unwrap());
    assert!(home.path().join("models/audio/beat-this/v1/model").exists());
}

#[test]
fn no_legacy_data_requires_no_changes() {
    let home = tempfile::tempdir().unwrap();
    migrate_desktop(home.path()).unwrap();
    assert!(!home.path().join("models").exists());
}

#[test]
fn migrated_files_remain_installed() {
    use crate::{beat_this, mobimml_piano, muscriptor, ocr_data};
    let home = tempfile::tempdir().unwrap();
    let sparse = |path: &Path, size: u64| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::File::create(path).unwrap().set_len(size).unwrap();
    };
    let variant = ossia_types::MuscriptorVariant::SmallFp32;
    for (name, size, _) in muscriptor::model(variant).files {
        sparse(
            &home
                .path()
                .join("audio/muscriptor")
                .join(muscriptor::model(variant).revision)
                .join(variant.id())
                .join(name),
            *size,
        );
    }
    for (name, size, _) in beat_this::FILES {
        sparse(
            &home
                .path()
                .join("audio/beat-this")
                .join(beat_this::REVISION)
                .join(name),
            size,
        );
    }
    sparse(
        &home
            .path()
            .join("audio/mobimml-piano")
            .join(mobimml_piano::REVISION)
            .join(mobimml_piano::FILENAME),
        mobimml_piano::SIZE,
    );
    sparse(
        &home.path().join("omr/tessdata/eng.traineddata"),
        ocr_data::target().english.0,
    );
    migrate_desktop(home.path()).unwrap();
    assert_eq!(
        muscriptor::installed(home.path(), variant),
        crate::audio_models::supported()
    );
    assert_eq!(
        beat_this::installed(home.path()),
        crate::audio_models::supported()
    );
    assert_eq!(
        mobimml_piano::installed(home.path()),
        crate::audio_models::supported()
    );
    assert!(ocr_data::installed(
        home.path(),
        ossia_types::AudiverisLanguage::Eng
    ));
}

#[test]
fn destination_parent_error_preserves_source() {
    let home = tempfile::tempdir().unwrap();
    write(home.path(), "audio/beat-this/v1/model", b"model");
    write(home.path(), "models", b"not a directory");
    let error = migrate_desktop(home.path()).unwrap_err().to_string();
    assert!(error.contains("models"));
    assert!(error.contains("not a directory"));
    assert_eq!(
        fs::read(home.path().join("audio/beat-this/v1/model")).unwrap(),
        b"model"
    );
}

#[cfg(unix)]
#[test]
fn preserves_executable_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    write(home.path(), "omr/audiveris/5.11.0/app", b"binary");
    let old = home.path().join("omr/audiveris/5.11.0/app");
    fs::set_permissions(old, fs::Permissions::from_mode(0o755)).unwrap();
    migrate_desktop(home.path()).unwrap();
    assert_eq!(
        fs::metadata(home.path().join("models/omr/audiveris/5.11.0/app"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o755
    );
}

#[test]
fn concurrent_migration_never_overwrites_data() {
    let home = tempfile::tempdir().unwrap();
    write(home.path(), "audio/beat-this/v1/model", b"model");
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            let barrier = &barrier;
            let path = home.path();
            scope.spawn(move || {
                barrier.wait();
                // A competing desktop may report the library as busy; retry as on restart.
                let _ = migrate_desktop(path);
            });
        }
    });
    migrate_desktop(home.path()).unwrap();
    assert_eq!(
        fs::read(home.path().join("models/audio/beat-this/v1/model")).unwrap(),
        b"model"
    );
    assert!(!home.path().join("audio").exists());
}

#[test]
fn atomic_rename_does_not_replace_a_new_destination() {
    let home = tempfile::tempdir().unwrap();
    write(home.path(), "source", b"old");
    write(home.path(), "target", b"new");
    assert!(
        rename_without_replacing(&home.path().join("source"), &home.path().join("target")).is_err()
    );
    assert_eq!(fs::read(home.path().join("source")).unwrap(), b"old");
    assert_eq!(fs::read(home.path().join("target")).unwrap(), b"new");
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_model_paths_without_moving_files() {
    use std::os::unix::fs::symlink;
    let home = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();
    write(home.path(), "audio/beat-this/v1/model", b"model");
    symlink(external.path(), home.path().join("models")).unwrap();
    let error = migrate_desktop(home.path()).unwrap_err().to_string();
    assert!(error.contains("symbolic link"));
    assert!(home.path().join("audio/beat-this/v1/model").exists());
    assert_eq!(fs::read_dir(external.path()).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_locks() {
    use std::os::unix::fs::symlink;
    let home = tempfile::tempdir().unwrap();
    let external = tempfile::NamedTempFile::new().unwrap();
    write(home.path(), "audio/beat-this/v1/model", b"model");
    symlink(external.path(), home.path().join("library.lock")).unwrap();
    assert!(migrate_desktop(home.path())
        .unwrap_err()
        .to_string()
        .contains("not a regular file"));
    assert!(home.path().join("audio/beat-this/v1/model").exists());
}
