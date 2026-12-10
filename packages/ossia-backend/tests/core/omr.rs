use super::{config::OssiaOmrConfig, retain_musicxml};
use crate::{OssiaOmrProvider, UiPreferences, OSSIA_OMR_URL};

#[test]
fn retains_omr_musicxml_by_input_hash() {
    let home = tempfile::tempdir().unwrap();
    let path = retain_musicxml(home.path(), b"pdf", b"<score-partwise/>", "audiveris").unwrap();
    assert!(path.starts_with(home.path().join("imports/omr")));
    assert_eq!(std::fs::read(path).unwrap(), b"<score-partwise/>");
}

#[test]
fn ossia_service_uses_the_fixed_endpoint_and_ossia_key() {
    let preferences = UiPreferences {
        ossia_omr_provider: OssiaOmrProvider::Ossia,
        ossia_omr_token: Some("ossia-key".into()),
        ossia_omr_enabled: Some(true),
        ..UiPreferences::default()
    };
    let config = OssiaOmrConfig::from_preferences(&preferences).unwrap();
    assert_eq!(config.url, OSSIA_OMR_URL);
    assert_eq!(config.token, "ossia-key");
}

#[test]
fn custom_service_uses_its_own_url_and_key() {
    let preferences = UiPreferences {
        ossia_omr_provider: OssiaOmrProvider::Custom,
        ossia_omr_url: Some("https://omr.example.com/omr".into()),
        ossia_omr_custom_token: Some("custom-key".into()),
        ossia_omr_enabled: Some(true),
        ..UiPreferences::default()
    };
    let config = OssiaOmrConfig::from_preferences(&preferences).unwrap();
    assert_eq!(config.url, "https://omr.example.com/omr");
    assert_eq!(config.token, "custom-key");
}

#[test]
fn custom_service_requires_a_url_and_key() {
    let preferences = UiPreferences {
        ossia_omr_provider: OssiaOmrProvider::Custom,
        ..UiPreferences::default()
    };
    assert!(OssiaOmrConfig::from_preferences(&preferences).is_err());
}

#[test]
fn disabled_and_incomplete_omr_have_distinct_errors() {
    use ossia_types::ErrorCode;
    let preferences = UiPreferences::default();
    assert_eq!(
        OssiaOmrConfig::from_preferences(&preferences)
            .err()
            .unwrap()
            .code,
        ErrorCode::OmrNotConfigured
    );
    let preferences = UiPreferences {
        ossia_omr_enabled: Some(true),
        ossia_omr_provider: OssiaOmrProvider::Ossia,
        ..preferences
    };
    let error = OssiaOmrConfig::from_preferences(&preferences)
        .err()
        .unwrap();
    assert_eq!(error.code, ErrorCode::OmrConfigurationInvalid);
    assert_eq!(error.message, "Remote OMR token is not configured");
    let preferences = UiPreferences {
        ossia_omr_provider: OssiaOmrProvider::Custom,
        ..preferences
    };
    let error = OssiaOmrConfig::from_preferences(&preferences)
        .err()
        .unwrap();
    assert_eq!(error.code, ErrorCode::OmrConfigurationInvalid);
    assert_eq!(error.message, "Custom remote OMR URL is not configured");
}

#[test]
fn legacy_omr_preferences_preserve_existing_service_choices() {
    let default = UiPreferences {
        ossia_omr_enabled: None,
        ossia_omr_provider: OssiaOmrProvider::Ossia,
        ..UiPreferences::default()
    };
    assert!(!default.ossia_omr_enabled());
    let built_in = UiPreferences {
        ossia_omr_token: Some("key".into()),
        ..default.clone()
    };
    assert!(built_in.ossia_omr_enabled());
    let custom = UiPreferences {
        ossia_omr_provider: OssiaOmrProvider::Custom,
        ..default
    };
    assert!(custom.ossia_omr_enabled());
    let disabled = UiPreferences {
        ossia_omr_enabled: Some(false),
        ..built_in
    };
    assert!(!disabled.ossia_omr_enabled());
    assert_eq!(
        OssiaOmrConfig::from_preferences(&disabled)
            .err()
            .unwrap()
            .code,
        ossia_types::ErrorCode::OmrNotConfigured
    );
}

#[test]
fn transcribe_reads_persisted_enabled_state_before_network_access() {
    use ossia_engine::RunContext;
    use ossia_types::{ErrorCode, OmrSourceFormat};
    let home = tempfile::tempdir().unwrap();
    let mut preferences = UiPreferences {
        ossia_omr_enabled: Some(false),
        ossia_omr_provider: OssiaOmrProvider::Ossia,
        ossia_omr_token: Some("saved-key".into()),
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let mut context = RunContext::default();
    context.model_service = Some("ossia".into());
    context.model_service_config = super::fingerprint(home.path(), "ossia").unwrap();
    let error =
        super::transcribe(home.path(), OmrSourceFormat::Pdf, b"%PDF", &context).unwrap_err();
    assert_eq!(error.code, ErrorCode::OmrNotConfigured);
    preferences.ossia_omr_enabled = Some(true);
    preferences.ossia_omr_token = None;
    crate::preferences::save(home.path(), &preferences).unwrap();
    let error =
        super::transcribe(home.path(), OmrSourceFormat::Pdf, b"%PDF", &context).unwrap_err();
    assert_eq!(error.code, ErrorCode::OmrConfigurationInvalid);
    assert_eq!(
        serde_json::to_value(error).unwrap()["code"],
        "omr-configuration-invalid"
    );
}

#[test]
fn selects_enabled_services_without_implicit_remote_fallback() {
    use super::{list, select};
    use crate::preferences;
    let home = tempfile::tempdir().unwrap();
    assert_eq!(
        select(home.path(), None).unwrap_err().code,
        crate::ErrorCode::OmrNotConfigured
    );
    let mut preferences = UiPreferences {
        audiveris_enabled: true,
        ..UiPreferences::default()
    };
    preferences::save(home.path(), &preferences).unwrap();
    assert_eq!(select(home.path(), None).unwrap(), "audiveris");
    preferences.ossia_omr_enabled = Some(true);
    preferences.ossia_omr_provider = OssiaOmrProvider::Ossia;
    preferences.ossia_omr_token = Some("secret-value".into());
    preferences::save(home.path(), &preferences).unwrap();
    let error = select(home.path(), None).unwrap_err();
    assert_eq!(error.detail.unwrap()["reason"], "model-service-required");
    assert_eq!(select(home.path(), Some("ossia")).unwrap(), "ossia");
    assert_eq!(select(home.path(), Some("audiveris")).unwrap(), "audiveris");
    assert!(select(home.path(), Some("custom")).is_err());
    let services = serde_json::to_string(&list(home.path()).unwrap()).unwrap();
    assert!(!services.contains("secret-value"));
    assert!(services.contains("score_transcription"));
}

#[test]
fn distinct_transcription_results_are_retained_independently() {
    let home = tempfile::tempdir().unwrap();
    let first = retain_musicxml(home.path(), b"pdf", b"<a/>", "audiveris").unwrap();
    let second = retain_musicxml(home.path(), b"pdf", b"<b/>", "ossia").unwrap();
    let third = retain_musicxml(home.path(), b"pdf", b"<c/>", "audiveris").unwrap();
    assert_ne!(first, second);
    assert_ne!(first, third);
    assert_eq!(std::fs::read(first).unwrap(), b"<a/>");
    assert_eq!(std::fs::read(second).unwrap(), b"<b/>");
    assert_eq!(std::fs::read(third).unwrap(), b"<c/>");
}

#[cfg(target_os = "macos")]
#[test]
fn local_transcription_executes_installed_tool_and_returns_warning_without_ocr() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    let executable = home
        .path()
        .join("models/omr/audiveris/5.11.0/Audiveris.app/Contents/MacOS/Audiveris");
    std::fs::create_dir_all(executable.parent().unwrap()).unwrap();
    std::fs::write(&executable, "#!/bin/sh\nwhile [ \"$1\" != '-output' ]; do shift; done\nmkdir -p \"$2\"\nprintf '<score-partwise/>' > \"$2/test.xml\"\n").unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755)).unwrap();
    let preferences = UiPreferences {
        audiveris_enabled: true,
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let mut context = ossia_engine::RunContext::default();
    context.model_service = Some("audiveris".into());
    let error = super::transcribe(
        home.path(),
        ossia_types::OmrSourceFormat::Pdf,
        b"invalid",
        &context,
    )
    .unwrap_err();
    assert_eq!(error.code, crate::ErrorCode::InvalidInput);
    let (xml, diagnostics) = super::transcribe(
        home.path(),
        ossia_types::OmrSourceFormat::Pdf,
        b"%PDF-1.7\n%%EOF",
        &context,
    )
    .unwrap();
    assert_eq!(xml, b"<score-partwise/>");
    assert!(diagnostics
        .iter()
        .any(|d| d.message.contains("text recognition is unavailable")));
}

#[test]
fn queued_remote_request_rejects_a_changed_endpoint() {
    let home = tempfile::tempdir().unwrap();
    let mut preferences = UiPreferences {
        ossia_omr_enabled: Some(true),
        ossia_omr_provider: OssiaOmrProvider::Custom,
        ossia_omr_url: Some("https://first.example".into()),
        ossia_omr_custom_token: Some("test-key".into()),
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let mut context = ossia_engine::RunContext::default();
    context.model_service = Some("custom".into());
    context.model_service_config = super::fingerprint(home.path(), "custom").unwrap();
    preferences.ossia_omr_url = Some("https://second.example".into());
    crate::preferences::save(home.path(), &preferences).unwrap();
    let error = super::transcribe(
        home.path(),
        ossia_types::OmrSourceFormat::Pdf,
        b"%PDF-1.7\n%%EOF",
        &context,
    )
    .unwrap_err();
    assert_eq!(error.code, crate::ErrorCode::OmrConfigurationInvalid);
    assert!(error.message.contains("configuration changed"));
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn audio_service_does_not_affect_score_service_selection() {
    let home = tempfile::tempdir().unwrap();
    let preferences = UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![ossia_types::MuscriptorVariant::MediumFp8]),
        audiveris_enabled: true,
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let variant = ossia_types::MuscriptorVariant::MediumFp8;
    let model = crate::muscriptor::model_dir(home.path(), variant);
    std::fs::create_dir_all(&model).unwrap();
    for (name, size, _) in crate::muscriptor::model(variant).files {
        std::fs::File::create(model.join(name))
            .unwrap()
            .set_len(*size)
            .unwrap();
    }
    assert_eq!(super::select(home.path(), None).unwrap(), "audiveris");
    assert_eq!(
        super::services::select_audio(home.path(), None, ossia_types::InputFormat::Wav)
            .unwrap_err()
            .code,
        crate::ErrorCode::RuntimeUnavailable
    );
    assert_eq!(super::select(home.path(), None).unwrap(), "audiveris");
    assert!(super::services::select_audio(
        home.path(),
        Some("audiveris"),
        ossia_types::InputFormat::Wav
    )
    .is_err());
    assert!(super::select(home.path(), Some("muscriptor")).is_err());
}
