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
            auto_download: true,
            update_source: UpdateSource::Ossia,
            update_channel: UpdateChannelPreference::Auto,
            github_token: None,
            ossia_omr_provider: OssiaOmrProvider::Ossia,
            audiveris_enabled: false,
            muscriptor_enabled: false,
            muscriptor_model: ossia_types::MuscriptorVariant::MediumInt4,
            muscriptor_models: None,
            mobimml_piano_enabled: false,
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
        auto_download: false,
        update_source: UpdateSource::Github,
        update_channel: UpdateChannelPreference::Beta,
        github_token: Some("github_pat_secret".into()),
        ossia_omr_provider: OssiaOmrProvider::Custom,
        audiveris_enabled: true,
        muscriptor_enabled: true,
        muscriptor_model: ossia_types::MuscriptorVariant::SmallFp32,
        muscriptor_models: Some(vec![
            ossia_types::MuscriptorVariant::SmallFp32,
            ossia_types::MuscriptorVariant::MediumFp16,
        ]),
        mobimml_piano_enabled: true,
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
        assert!(saved.get("omrService").is_none());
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
        br#"{"theme":"dark","language":null,"trayClickAction":"menu","omrService":"ossia","ossiaOmrProvider":"custom"}"#.as_slice(),
    ] {
        std::fs::write(path(root.path()), bytes).unwrap();
        assert!(migrate(root.path()).is_err());
        assert_eq!(std::fs::read(path(root.path())).unwrap(), bytes);
    }
}

#[test]
fn rejects_invalid_or_unknown_preferences() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(path(root.path()), br#"{"theme":"midnight"}"#).unwrap();
    assert!(load(root.path()).is_err());
    std::fs::write(
        path(root.path()),
        br#"{"theme":"dark","language":null,"trayClickAction":"window","extra":true}"#,
    )
    .unwrap();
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
