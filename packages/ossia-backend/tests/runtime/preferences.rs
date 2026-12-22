use super::*;
use crate::{
    OssiaOmrProvider, StartupAction, StorageCacheLimit, TrayClickAction, UiLanguage, UiTheme,
    UpdateChannelPreference, UpdateSource,
};

#[test]
fn missing_file_uses_defaults() {
    let root = tempfile::tempdir().unwrap();
    let preferences = load(root.path()).unwrap();
    assert_eq!(preferences, UiPreferences::default());
    assert_eq!(preferences.ossia_omr_provider, OssiaOmrProvider::Custom);
    assert!(!preferences.ossia_omr_enabled());
    assert!(preferences.muscriptor_models().is_empty());
}

#[test]
fn disabled_legacy_muscriptor_does_not_select_a_model_on_first_enable() {
    let root = tempfile::tempdir().unwrap();
    for json in [
        r#"{}"#,
        r#"{"muscriptorEnabled":false,"muscriptorModel":"medium-int4"}"#,
        r#"{"muscriptorEnabled":false,"muscriptorModel":"medium-int4","muscriptorModels":null}"#,
    ] {
        let mut value: serde_json::Value = serde_json::from_str(json).unwrap();
        value["theme"] = "system".into();
        value["language"] = serde_json::Value::Null;
        value["trayClickAction"] = "window".into();
        std::fs::write(path(root.path()), serde_json::to_vec(&value).unwrap()).unwrap();
        migrate(root.path()).unwrap();
        let migrated: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path(root.path())).unwrap()).unwrap();
        assert_eq!(migrated["schemaVersion"], SCHEMA_VERSION);
        assert_eq!(
            migrated.get("muscriptorModel"),
            value.get("muscriptorModel")
        );
        let mut preferences = load(root.path()).unwrap();
        preferences.muscriptor_enabled = true;
        assert!(preferences.muscriptor_models().is_empty(), "{json}");
        save(root.path(), &preferences).unwrap();
        assert!(load(root.path()).unwrap().muscriptor_models().is_empty());
    }
}

#[test]
fn existing_muscriptor_selections_are_preserved() {
    let root = tempfile::tempdir().unwrap();
    for (json, expected) in [
        (
            r#"{"muscriptorEnabled":true,"muscriptorModel":"small-fp32"}"#,
            ossia_types::MuscriptorVariant::SmallFp32,
        ),
        (
            r#"{"muscriptorEnabled":false,"muscriptorModels":["medium-fp16"]}"#,
            ossia_types::MuscriptorVariant::MediumFp16,
        ),
    ] {
        let mut value: serde_json::Value = serde_json::from_str(json).unwrap();
        value["theme"] = "system".into();
        value["language"] = serde_json::Value::Null;
        value["trayClickAction"] = "window".into();
        std::fs::write(path(root.path()), serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(
            load(root.path()).unwrap().muscriptor_models(),
            vec![expected]
        );
    }
}

#[test]
fn migrates_unversioned_preferences_and_preserves_legacy_fields() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        path(root.path()),
        br#"{
        "theme":"dark", "language":null, "trayClickAction":"menu",
        "muscriptorEnabled":true, "muscriptorModel":"small-fp32",
        "omrService":"custom", "omrUrl":"https://example.com",
        "omrToken":"secret", "storageCacheLimit":"gib2"
    }"#,
    )
    .unwrap();
    let before = load(root.path()).unwrap();
    migrate(root.path()).unwrap();
    assert_eq!(load(root.path()).unwrap(), before);
    let bytes = std::fs::read(path(root.path())).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved["schemaVersion"], SCHEMA_VERSION);
    assert_eq!(saved["muscriptorModels"], serde_json::json!(["small-fp32"]));
    assert_eq!(saved["storageCacheLimit"], "gib3");
    assert_eq!(saved["ossiaOmrUrl"], "https://example.com");
    assert_eq!(saved["ossiaOmrToken"], "secret");
    assert_eq!(saved["muscriptorModel"], "small-fp32");
    assert_eq!(saved["omrService"], "custom");
    migrate(root.path()).unwrap();
    assert_eq!(std::fs::read(path(root.path())).unwrap(), bytes);
}

#[test]
fn existing_legacy_omr_fields_follow_updates_and_secret_removal() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(path(root.path()), br#"{"theme":"dark","language":null,"trayClickAction":"window","omrService":"custom","omrToken":"old-secret","omrUrl":"https://old.example"}"#).unwrap();
    migrate(root.path()).unwrap();
    let mut preferences = load(root.path()).unwrap();
    preferences.ossia_omr_provider = OssiaOmrProvider::Ossia;
    preferences.ossia_omr_token = None;
    preferences.ossia_omr_url = Some("https://new.example".into());
    save(root.path(), &preferences).unwrap();
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path(root.path())).unwrap()).unwrap();
    assert_eq!(value["omrService"], "ossia");
    assert!(value["omrToken"].is_null());
    assert_eq!(value["omrUrl"], "https://new.example");
    assert_eq!(
        load(root.path()).unwrap().ossia_omr_provider,
        OssiaOmrProvider::Ossia
    );
}

#[test]
fn current_omr_fields_take_precedence_over_legacy_fields() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(path(root.path()), br#"{"theme":"dark","language":null,"trayClickAction":"window","omrService":"ossia","ossiaOmrProvider":"custom"}"#).unwrap();
    migrate(root.path()).unwrap();
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path(root.path())).unwrap()).unwrap();
    assert_eq!(value["omrService"], "custom");
    assert_eq!(
        load(root.path()).unwrap().ossia_omr_provider,
        OssiaOmrProvider::Custom
    );
}

#[test]
fn legacy_single_model_tracks_first_selected_model() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(path(root.path()), br#"{"theme":"dark","language":null,"trayClickAction":"window","muscriptorEnabled":true,"muscriptorModel":"small-fp32"}"#).unwrap();
    migrate(root.path()).unwrap();
    let mut preferences = load(root.path()).unwrap();
    preferences.muscriptor_models = Some(vec![ossia_types::MuscriptorVariant::MediumFp16]);
    save(root.path(), &preferences).unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path(root.path())).unwrap()).unwrap();
    assert_eq!(saved["muscriptorModel"], "medium-fp16");
    preferences.muscriptor_models = Some(vec![]);
    save(root.path(), &preferences).unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path(root.path())).unwrap()).unwrap();
    assert_eq!(saved["muscriptorModel"], "medium-fp16");
    assert!(load(root.path()).unwrap().muscriptor_models().is_empty());
}

#[test]
fn rejects_invalid_versions_without_rewriting() {
    let root = tempfile::tempdir().unwrap();
    for version in [serde_json::json!("1"), serde_json::Value::Null] {
        let bytes = serde_json::to_vec(&serde_json::json!({
            "schemaVersion":version, "theme":"dark", "language":null, "trayClickAction":"menu"
        }))
        .unwrap();
        std::fs::write(path(root.path()), &bytes).unwrap();
        assert!(load(root.path()).is_err());
        assert!(migrate(root.path()).is_err());
        assert_eq!(std::fs::read(path(root.path())).unwrap(), bytes);
    }
}

#[test]
fn preserves_unknown_fields_and_newer_version_when_saving() {
    for version in [None, Some(1), Some(2)] {
        let root = tempfile::tempdir().unwrap();
        let mut value = serde_json::json!({
            "theme":"dark", "language":null, "trayClickAction":"menu",
            "futureFeature":{"enabled":true,"data":[1,2,3]}
        });
        if let Some(version) = version {
            value["schemaVersion"] = version.into();
        }
        std::fs::write(path(root.path()), serde_json::to_vec(&value).unwrap()).unwrap();
        migrate(root.path()).unwrap();
        let mut preferences = load(root.path()).unwrap();
        preferences.theme = UiTheme::Light;
        save(root.path(), &preferences).unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path(root.path())).unwrap()).unwrap();
        assert_eq!(saved["futureFeature"], value["futureFeature"]);
        assert_eq!(saved["schemaVersion"], version.unwrap_or(SCHEMA_VERSION));
        assert_eq!(saved["theme"], "light");
    }
}

#[test]
fn incompatible_known_field_in_newer_version_is_not_overwritten() {
    let root = tempfile::tempdir().unwrap();
    let bytes = br#"{"schemaVersion":2,"theme":"future-theme","language":null,"trayClickAction":"menu","futureFeature":true}"#;
    std::fs::write(path(root.path()), bytes).unwrap();
    assert!(load(root.path()).is_err());
    assert!(migrate(root.path()).is_err());
    assert!(save(root.path(), &UiPreferences::default()).is_err());
    assert_eq!(std::fs::read(path(root.path())).unwrap(), bytes);
}

#[test]
fn migrates_representative_released_preferences() {
    let cases = [
        // v0.1.0-beta.20 through v0.1.13
        (
            r#"{"theme":"dark","language":"zh-CN","trayClickAction":"menu","startupAction":"tray","storageCacheLimit":"gib3","storageAutoCleanup":true,"lanAccess":true,"autoDownload":true,"updateSource":"ossia","updateChannel":"auto","githubToken":null,"omrService":"custom","omrUrl":"https://example.com","omrToken":null,"omrCustomToken":"secret"}"#,
            true,
            vec![],
        ),
        // v0.1.14 through v0.2.4
        (
            r#"{"theme":"dark","language":"zh-CN","trayClickAction":"menu","omrService":"custom","omrEnabled":false}"#,
            false,
            vec![],
        ),
        // v0.2.5
        (
            r#"{"theme":"dark","language":"zh-CN","trayClickAction":"menu","ossiaOmrProvider":"custom","ossiaOmrEnabled":true,"audiverisEnabled":true,"audiverisLanguages":["eng"]}"#,
            true,
            vec![],
        ),
        // v0.2.6 and v0.2.7
        (
            r#"{"theme":"dark","language":"zh-CN","trayClickAction":"menu","ossiaOmrProvider":"custom","ossiaOmrEnabled":true,"muscriptorEnabled":true,"muscriptorModel":"medium-int4","muscriptorModels":["small-fp32","medium-fp16"]}"#,
            true,
            vec![
                ossia_types::MuscriptorVariant::SmallFp32,
                ossia_types::MuscriptorVariant::MediumFp16,
            ],
        ),
    ];
    for (json, omr_enabled, models) in cases {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(path(root.path()), json).unwrap();
        migrate(root.path()).unwrap();
        let preferences = load(root.path()).unwrap();
        assert_eq!(preferences.theme, UiTheme::Dark);
        assert_eq!(preferences.language, Some(UiLanguage::ZhCn));
        assert_eq!(preferences.tray_click_action, TrayClickAction::Menu);
        assert_eq!(preferences.ossia_omr_enabled(), omr_enabled);
        assert_eq!(preferences.muscriptor_models(), models);
    }
}

#[test]
fn legacy_preferences_use_the_default_storage_limit() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        path(root.path()),
        br#"{"theme":"dark","language":null,"trayClickAction":"menu"}"#,
    )
    .unwrap();
    assert_eq!(
        load(root.path()).unwrap(),
        UiPreferences {
            theme: UiTheme::Dark,
            language: None,
            tray_click_action: TrayClickAction::Menu,
            startup_action: StartupAction::Window,
            storage_cache_limit: StorageCacheLimit::Gib1,
            storage_auto_cleanup: true,
            lan_access: false,
            allow_lan_score_copy: false,
            auto_download: true,
            update_source: UpdateSource::Ossia,
            update_channel: UpdateChannelPreference::Auto,
            github_token: None,
            ossia_omr_provider: OssiaOmrProvider::Ossia,
            audiveris_enabled: false,
            copisteria_enabled: false,
            homr_enabled: false,
            muscriptor_enabled: false,
            muscriptor_models: Some(Vec::new()),
            realesrgan_enabled: false,
            realesrgan_models: Vec::new(),
            mobimml_piano_enabled: false,
            enabled_sounds: vec![],
            beat_this_enabled: false,
            duet_enabled: false,
            dettato_enabled: false,
            scnet_enabled: false,
            transkun_enabled: false,
            basic_pitch_enabled: false,
            rosvot_enabled: false,
            audiveris_languages: Vec::new(),
            ossia_omr_enabled: None,
            ossia_omr_url: None,
            ossia_omr_token: None,
            ossia_omr_custom_token: None,
        }
    );
}

#[test]
fn removed_two_gib_limit_migrates_to_three_gib() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(
        path(root.path()),
        br#"{"theme":"dark","language":null,"trayClickAction":"menu","storageCacheLimit":"gib2"}"#,
    )
    .unwrap();
    assert_eq!(
        load(root.path()).unwrap().storage_cache_limit,
        StorageCacheLimit::Gib3
    );
}

#[test]
fn round_trips_all_preferences() {
    let root = tempfile::tempdir().unwrap();
    let expected = UiPreferences {
        theme: UiTheme::Dark,
        language: Some(UiLanguage::ZhCn),
        tray_click_action: TrayClickAction::Menu,
        startup_action: StartupAction::Tray,
        storage_cache_limit: StorageCacheLimit::Gib10,
        storage_auto_cleanup: false,
        lan_access: true,
        allow_lan_score_copy: true,
        auto_download: false,
        update_source: UpdateSource::Github,
        update_channel: UpdateChannelPreference::Beta,
        github_token: Some("github_pat_secret".into()),
        ossia_omr_provider: OssiaOmrProvider::Custom,
        audiveris_enabled: true,
        copisteria_enabled: true,
        homr_enabled: true,
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![
            ossia_types::MuscriptorVariant::SmallFp32,
            ossia_types::MuscriptorVariant::MediumFp16,
        ]),
        realesrgan_enabled: true,
        realesrgan_models: vec![ossia_types::RealEsrganVariant::X4Fp32],
        mobimml_piano_enabled: true,
        enabled_sounds: vec![crate::SampleInstrument::Guitar],
        beat_this_enabled: true,
        duet_enabled: true,
        dettato_enabled: true,
        scnet_enabled: true,
        transkun_enabled: true,
        basic_pitch_enabled: true,
        rosvot_enabled: true,
        audiveris_languages: vec![crate::AudiverisLanguage::Eng],
        ossia_omr_enabled: None,
        ossia_omr_url: Some("https://omr.example.com".into()),
        ossia_omr_token: Some("secret".into()),
        ossia_omr_custom_token: Some("custom-secret".into()),
    };
    save(root.path(), &expected).unwrap();
    assert_eq!(load(root.path()).unwrap(), expected);
}

#[test]
fn migrates_legacy_ossia_omr_preferences_and_preserves_behavior() {
    for (provider, enabled, official_token, expected_enabled) in [
        ("ossia", None, Some("official-secret"), true),
        ("ossia", None, None, false),
        ("custom", None, None, true),
        ("custom", Some(false), Some("official-secret"), false),
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut value = serde_json::json!({
            "theme": "dark", "language": null, "trayClickAction": "menu",
            "omrService": provider, "omrUrl": "https://example.com/omr",
            "omrToken": official_token, "omrCustomToken": "custom-secret"
        });
        if let Some(enabled) = enabled {
            value["omrEnabled"] = enabled.into();
        }
        std::fs::write(path(root.path()), serde_json::to_vec(&value).unwrap()).unwrap();
        migrate(root.path()).unwrap();
        let preferences = load(root.path()).unwrap();
        assert_eq!(preferences.ossia_omr_enabled(), expected_enabled);
        assert_eq!(
            preferences.ossia_omr_url.as_deref(),
            Some("https://example.com/omr")
        );
        assert_eq!(
            preferences.ossia_omr_custom_token.as_deref(),
            Some("custom-secret")
        );
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path(root.path())).unwrap()).unwrap();
        assert_eq!(saved["ossiaOmrProvider"], provider);
        assert_eq!(saved["ossiaOmrToken"], value["omrToken"]);
        assert_eq!(saved["ossiaOmrCustomToken"], "custom-secret");
        assert_eq!(saved["ossiaOmrUrl"], "https://example.com/omr");
        assert_eq!(saved["omrService"], provider);
        let bytes = std::fs::read(path(root.path())).unwrap();
        migrate(root.path()).unwrap();
        assert_eq!(std::fs::read(path(root.path())).unwrap(), bytes);
        assert_eq!(load(root.path()).unwrap(), preferences);
    }
}

#[test]
fn migration_leaves_missing_and_invalid_files_untouched() {
    let root = tempfile::tempdir().unwrap();
    migrate(root.path()).unwrap();
    assert!(!path(root.path()).exists());
    for bytes in [
        br#"{"theme":"dark","language":null,"trayClickAction":"menu","omrService":"invalid"}"#.as_slice(),
        br#"{"theme":"dark","language":null,"trayClickAction":"menu","omrService":"ossia","ossiaOmrProvider":"invalid"}"#.as_slice(),
    ] {
        std::fs::write(path(root.path()), bytes).unwrap();
        assert!(migrate(root.path()).is_err());
        assert_eq!(std::fs::read(path(root.path())).unwrap(), bytes);
    }
}

#[test]
fn rejects_invalid_preferences() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(path(root.path()), br#"{"theme":"midnight"}"#).unwrap();
    assert!(load(root.path()).is_err());
}

#[test]
fn omr_url_accepts_a_path_prefix_with_loopback_http_exception() {
    assert_eq!(
        validate_ossia_omr_url(" https://omr.example.com ").unwrap(),
        "https://omr.example.com"
    );
    assert!(validate_ossia_omr_url("http://127.0.0.1:3212").is_ok());
    assert!(validate_ossia_omr_url("http://localhost:3212").is_ok());
    assert!(validate_ossia_omr_url("http://omr.example.com").is_err());
    assert!(validate_ossia_omr_url("https://omr.example.com/").is_err());
    assert_eq!(
        validate_ossia_omr_url("https://omr.example.com/api").unwrap(),
        "https://omr.example.com/api"
    );
    assert!(validate_ossia_omr_url("https://omr.example.com/api/").is_err());
    assert!(validate_ossia_omr_url("https://omr.example.com//api").is_err());
    assert!(validate_ossia_omr_url("https://omr.example.com?x=1").is_err());
    assert!(validate_ossia_omr_url("http://127.0.0.1:3212/omr").is_ok());
}

#[test]
fn omr_token_rejects_whitespace_and_empty_values() {
    assert_eq!(normalize_ossia_omr_token(" secret ").unwrap(), "secret");
    assert!(normalize_ossia_omr_token("two words").is_err());
    assert!(normalize_ossia_omr_token("").is_err());
}

#[test]
fn github_token_is_normalized_and_masked() {
    assert_eq!(
        normalize_github_token(" github_pat_12345678 ").unwrap(),
        "github_pat_12345678"
    );
    assert!(normalize_github_token("bad token").is_err());
    assert_eq!(
        masked_token(Some("github_pat_12345678")).as_deref(),
        Some("••••••••5678")
    );
}

#[test]
fn concurrent_updates_preserve_both_fields() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_owned();
    let first = home.clone();
    let second = home.clone();
    let language = std::thread::spawn(move || {
        let _guard = lock(&first).unwrap();
        let mut current = load(&first).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(40));
        current.language = Some(UiLanguage::ZhCn);
        save(&first, &current).unwrap();
    });
    let theme = std::thread::spawn(move || {
        let _guard = lock(&second).unwrap();
        let mut current = load(&second).unwrap();
        current.theme = UiTheme::Dark;
        save(&second, &current).unwrap();
    });
    language.join().unwrap();
    theme.join().unwrap();
    let saved = load(&home).unwrap();
    assert_eq!(saved.language, Some(UiLanguage::ZhCn));
    assert_eq!(saved.theme, UiTheme::Dark);
}

#[test]
fn download_source_defaults_and_existing_choices_are_preserved() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(
        load(root.path()).unwrap().update_source,
        UpdateSource::Github
    );
    for (saved, expected) in [
        ("ossia", UpdateSource::Ossia),
        ("github", UpdateSource::Github),
    ] {
        let preferences = UiPreferences {
            update_source: expected,
            ..UiPreferences::default()
        };
        save(root.path(), &preferences).unwrap();
        assert_eq!(
            load(root.path()).unwrap().update_source,
            expected,
            "{saved}"
        );
    }
}

#[test]
fn retired_muscriptor_int4_is_not_implicitly_replaced() {
    let preferences = UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![ossia_types::MuscriptorVariant::MediumInt4]),
        ..UiPreferences::default()
    };
    assert!(preferences.muscriptor_models().is_empty());
}
