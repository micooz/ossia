use super::*;
use std::fs;

#[test]
fn homr_update_requires_a_verified_older_release() {
    let models = &[homr::Model {
        archive: "model.zip",
        archive_size: 1,
        archive_sha256: "x",
        file: "model",
        size: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    }];
    let old = homr::Release {
        revision: "old",
        version: "old",
        models,
    };
    let target = homr::Release {
        revision: "new",
        version: "new",
        models,
    };
    let home = tempfile::tempdir().unwrap();
    let directory = homr::release_path(home.path(), &old);
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("model"), b"abc").unwrap();
    assert!(homr_update_available(home.path(), Some(&old), &target));
    assert!(!homr_update_available(home.path(), Some(&old), &old));
    fs::write(directory.join("model"), b"xyz").unwrap();
    assert!(!homr_update_available(home.path(), Some(&old), &target));
}

#[cfg(unix)]
#[test]
fn model_verification_retries_transient_permission_errors() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("model");
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    fs::write(&path, b"abc").unwrap();
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(model_error(dir.path(), &[("model", 3, hash)]).is_some());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
    assert!(model_error(dir.path(), &[("model", 3, hash)]).is_none());
}

#[test]
fn model_verification_tracks_corruption_repair_and_manifest_changes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("model");
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    fs::write(&file, b"abc").unwrap();
    assert!(model_error(dir.path(), &[("model", 3, hash)]).is_none());
    assert!(model_error(dir.path(), &[("model", 3, "wrong")]).is_some());
    fs::write(&file, b"xyz").unwrap();
    assert!(model_error(dir.path(), &[("model", 3, hash)]).is_some());
    fs::write(&file, b"abc").unwrap();
    assert!(model_error(dir.path(), &[("model", 3, hash)]).is_none());
}

#[cfg(windows)]
#[test]
fn model_verification_detects_corruption_with_unchanged_modification_time() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("model");
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    fs::write(&file, b"abc").unwrap();
    let modified = fs::metadata(&file).unwrap().modified().unwrap();
    assert!(model_error(dir.path(), &[("model", 3, hash)]).is_none());
    fs::write(&file, b"xyz").unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(modified))
        .unwrap();
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), modified);
    assert!(model_error(dir.path(), &[("model", 3, hash)]).is_some());
}

#[test]
fn every_dependency_has_descriptions_in_both_ui_languages() {
    for key in [
        "audioModelDescription",
        "beatThisDescription",
        "mobimmlPianoDescription",
        "realesrganDescription",
        "copisteriaDescription",
        "omrLocalLicense",
        "omrLanguageEnglishInstalledDescription",
        "omrLanguageChineseInstalledDescription",
    ] {
        assert!(!description(key, Some(UiLanguage::ZhCn)).is_empty());
        assert!(!description(key, Some(UiLanguage::EnUs)).is_empty());
    }
}

#[test]
fn corrupt_old_model_does_not_offer_an_update() {
    assert!(!is_update(None, "new"));
    assert!(!is_update(Some("new"), "new"));
    assert!(is_update(Some("old"), "new"));
    if !crate::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    assert!(available(home.path(), None).is_empty());
    let old = &beat_this::RELEASES[0];
    let target = beat_this::target();
    let install = |release: &beat_this::Release| {
        let dir = beat_this::release_dir(home.path(), release);
        fs::create_dir_all(&dir).unwrap();
        for (name, size, _) in release.files {
            fs::File::create(dir.join(name))
                .unwrap()
                .set_len(*size)
                .unwrap();
        }
    };
    install(old);
    assert!(available(home.path(), None).is_empty());
    install(target);
    assert!(available(home.path(), None).is_empty());
    fs::remove_dir_all(beat_this::release_dir(home.path(), target)).unwrap();
    fs::remove_dir_all(beat_this::release_dir(home.path(), old)).unwrap();
    assert!(available(home.path(), None).is_empty());
}

#[test]
fn ocr_unknown_file_does_not_offer_update() {
    let home = tempfile::tempdir().unwrap();
    let path = ocr_data::path(home.path(), AudiverisLanguage::Eng);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"unknown").unwrap();
    assert_eq!(ocr_version(home.path(), AudiverisLanguage::Eng), None);
    assert!(available(home.path(), None).is_empty());
}

#[test]
fn copisteria_verification_cache_tracks_changed_files() {
    static RELEASE: copisteria::Release = copisteria::Release {
        repository: "test",
        revision: "test",
        adapter_version: "test",
        files: &[(
            "model",
            3,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        )],
    };
    let home = tempfile::tempdir().unwrap();
    let path = copisteria::release_dir(home.path(), &RELEASE).join("model");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"abc").unwrap();
    assert!(copisteria_error(home.path(), &RELEASE).is_none());
    fs::write(&path, b"broken").unwrap();
    assert!(copisteria_error(home.path(), &RELEASE).is_some());
}

#[test]
fn corrupt_models_and_variants_do_not_offer_updates() {
    if !crate::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    for variant in [
        ossia_types::MuscriptorVariant::SmallFp32,
        ossia_types::MuscriptorVariant::MediumFp16,
    ] {
        let release = muscriptor::releases(variant)[0];
        let dir = muscriptor::release_dir(home.path(), variant, &release);
        fs::create_dir_all(&dir).unwrap();
        for (name, size, _) in release.files {
            fs::File::create(dir.join(name))
                .unwrap()
                .set_len(*size)
                .unwrap();
        }
    }
    let old = &realesrgan::RELEASES[0];
    let path = realesrgan::release_path(home.path(), old, RealEsrganVariant::Fp32).unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::File::create(path).unwrap().set_len(old.fp32.1).unwrap();
    assert!(available(home.path(), None).is_empty());
}
