use super::*;
use std::fs;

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
fn installed_old_model_is_reported_and_disappears_after_update_or_removal() {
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
    let updates = available(home.path(), None);
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].name, "Beat This!");
    assert_eq!(
        updates[0].description,
        "A beat detection model that improves Ossia's built-in algorithm for converting MIDI into readable MusicXML scores."
    );
    assert_eq!(
        available(home.path(), Some(UiLanguage::ZhCn))[0].description,
        "拍点检测模型，用于提升 Ossia 内置 MIDI 到可读 MusicXML 乐谱算法的转写效果。"
    );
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
fn multiple_disabled_models_and_variants_are_reported_independently() {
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
    let updates = available(home.path(), None);
    assert_eq!(updates.len(), 3);
    assert_eq!(updates.iter().filter(|u| u.name == "MuScriptor").count(), 2);
    assert!(updates
        .iter()
        .any(|u| u.name == "Real-ESRGAN" && u.variant.as_deref() == Some("x2 FP32")));
}
