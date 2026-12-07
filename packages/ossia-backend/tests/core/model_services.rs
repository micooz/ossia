use super::*;

fn service(
    id: &'static str,
    capability: &'static str,
    formats: Vec<&'static str>,
    ready: bool,
) -> ModelService {
    ModelService {
        id,
        name: id,
        location: "local",
        capabilities: vec![ModelCapability {
            id: capability,
            formats,
            languages: None,
            audio_options: (capability == "audio_transcription").then(Vec::new),
            instruments: None,
        }],
        ready,
        status: "test",
    }
}

#[test]
fn audio_capability_reports_supported_options() {
    let audio = service("test", "audio_transcription", vec!["wav"], true);
    let value = serde_json::to_value(audio).unwrap();
    assert_eq!(
        value["capabilities"][0]["audioOptions"],
        serde_json::json!([])
    );
    let score = service("test", "score_transcription", vec!["pdf"], true);
    let value = serde_json::to_value(score).unwrap();
    assert!(value["capabilities"][0].get("audioOptions").is_none());
}

#[test]
fn copisteria_requires_enablement_and_reports_supported_formats() {
    let home = tempfile::tempdir().unwrap();
    assert!(list(home.path())
        .unwrap()
        .iter()
        .all(|s| s.id != "copisteria"));
    assert!(select(home.path(), Some("copisteria")).is_err());

    let mut preferences = UiPreferences {
        copisteria_enabled: true,
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let services = list(home.path()).unwrap();
    let value =
        serde_json::to_value(services.iter().find(|s| s.id == "copisteria").unwrap()).unwrap();
    assert_eq!(value["ready"], false);
    assert_eq!(value["status"], "not-installed");
    assert_eq!(
        value["capabilities"][0]["formats"],
        serde_json::json!(["pdf", "png", "jpeg"])
    );
    assert_eq!(select(home.path(), None).unwrap(), "copisteria");
    assert!(fingerprint(home.path(), "copisteria").unwrap().is_some());

    preferences.audiveris_enabled = true;
    crate::preferences::save(home.path(), &preferences).unwrap();
    assert_eq!(
        select(home.path(), Some("copisteria")).unwrap(),
        "copisteria"
    );
    assert_eq!(
        select(home.path(), None).unwrap_err().detail.unwrap()["reason"],
        "model-service-required"
    );
}

#[test]
fn mobimml_piano_is_independent_and_has_no_instrument_options() {
    let home = tempfile::tempdir().unwrap();
    let preferences = UiPreferences {
        mobimml_piano_enabled: true,
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let services = list(home.path()).unwrap();
    assert_eq!(services.len(), 1);
    let value = serde_json::to_value(&services[0]).unwrap();
    assert_eq!(value["id"], "mobimml-piano");
    assert_eq!(value["name"], "Piano Transcription (ByteDance)");
    assert_eq!(
        value["capabilities"][0]["audioOptions"],
        serde_json::json!([])
    );
    assert_eq!(value["ready"], false);
    assert!(fingerprint(home.path(), "mobimml-piano").unwrap().is_some());
}

#[test]
fn all_muscriptor_variants_report_instrument_names() {
    let home = tempfile::tempdir().unwrap();
    let preferences = UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(crate::muscriptor::VARIANTS.to_vec()),
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let services = list(home.path()).unwrap();
    assert_eq!(services.len(), 3);
    for service in services {
        let value = serde_json::to_value(service).unwrap();
        assert_eq!(
            value["capabilities"][0]["audioOptions"],
            serde_json::json!(["instruments"])
        );
        assert!(value["capabilities"][0]["instruments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "acoustic_piano"));
    }
}

#[test]
fn audio_selection_filters_capability_and_format_and_requires_choice() {
    let services = vec![
        service("first", "audio_transcription", vec!["wav"], true),
        service("second", "audio_transcription", vec!["wav"], true),
        service("third", "audio_transcription", vec!["flac"], true),
        service("score", "score_transcription", vec!["wav"], true),
    ];
    let error = select_audio_from(services, None, "wav").unwrap_err();
    assert_eq!(
        error.detail.unwrap()["services"],
        serde_json::json!(["first", "second"])
    );
    assert_eq!(
        select_audio_from(
            vec![service("second", "audio_transcription", vec!["wav"], true)],
            Some("second"),
            "wav"
        )
        .unwrap(),
        "second"
    );
    assert!(select_audio_from(
        vec![service("second", "audio_transcription", vec!["wav"], false)],
        Some("second"),
        "wav"
    )
    .is_err());
    assert!(select_audio_from(
        vec![service("second", "audio_transcription", vec!["flac"], true)],
        Some("second"),
        "wav"
    )
    .is_err());
}

#[test]
fn legacy_muscriptor_alias_selects_only_ready_muscriptor_models() {
    let first = || {
        service(
            "muscriptor-small-fp32",
            "audio_transcription",
            vec!["wav"],
            true,
        )
    };
    let second = || {
        service(
            "muscriptor-medium-int4",
            "audio_transcription",
            vec!["wav"],
            true,
        )
    };
    assert_eq!(
        select_audio_from(vec![first()], Some("muscriptor"), "wav").unwrap(),
        "muscriptor-small-fp32"
    );
    let error = select_audio_from(vec![first(), second()], Some("muscriptor"), "wav").unwrap_err();
    assert_eq!(error.detail.unwrap()["reason"], "model-service-required");
    let error = select_audio_from(
        vec![service("other", "audio_transcription", vec!["wav"], true)],
        Some("muscriptor"),
        "wav",
    )
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::RuntimeUnavailable);
    let error = select_audio_from(
        vec![
            service(
                "muscriptor-small-fp32",
                "audio_transcription",
                vec!["wav"],
                false,
            ),
            service(
                "muscriptor-medium-int4",
                "audio_transcription",
                vec!["wav"],
                false,
            ),
        ],
        None,
        "wav",
    )
    .unwrap_err();
    assert_eq!(error.code, ErrorCode::RuntimeUnavailable);
}

#[test]
#[cfg(any(
    all(target_os = "macos", target_arch = "aarch64"),
    all(target_os = "windows", target_arch = "x86_64")
))]
fn selected_model_controls_audio_readiness() {
    let home = tempfile::tempdir().unwrap();
    let mut preferences = UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![ossia_types::MuscriptorVariant::SmallFp32]),
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let small = crate::muscriptor::model(ossia_types::MuscriptorVariant::SmallFp32);
    let directory =
        crate::muscriptor::model_dir(home.path(), ossia_types::MuscriptorVariant::SmallFp32);
    std::fs::create_dir_all(&directory).unwrap();
    for (name, length, _) in small.files {
        std::fs::File::create(directory.join(name))
            .unwrap()
            .set_len(*length)
            .unwrap();
    }
    assert_eq!(
        select_audio(home.path(), None, ossia_types::InputFormat::Wav).unwrap(),
        "muscriptor-small-fp32"
    );
    preferences.muscriptor_models = Some(vec![ossia_types::MuscriptorVariant::MediumFp16]);
    crate::preferences::save(home.path(), &preferences).unwrap();
    assert_eq!(
        select_audio(home.path(), None, ossia_types::InputFormat::Wav)
            .unwrap_err()
            .code,
        ErrorCode::RuntimeUnavailable
    );
}

#[test]
fn legacy_model_preferences_and_multiple_model_services() {
    let home = tempfile::tempdir().unwrap();
    let mut preferences = UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![ossia_types::MuscriptorVariant::SmallFp32]),
        ..UiPreferences::default()
    };
    assert_eq!(
        preferences.muscriptor_models(),
        vec![ossia_types::MuscriptorVariant::SmallFp32]
    );
    preferences.muscriptor_models = Some(vec![
        ossia_types::MuscriptorVariant::SmallFp32,
        ossia_types::MuscriptorVariant::MediumFp16,
    ]);
    crate::preferences::save(home.path(), &preferences).unwrap();
    let services = list(home.path()).unwrap();
    assert_eq!(
        services.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec!["muscriptor-small-fp32", "muscriptor-medium-fp16"]
    );
    assert_ne!(
        muscriptor_fingerprint(home.path(), ossia_types::MuscriptorVariant::SmallFp32),
        muscriptor_fingerprint(home.path(), ossia_types::MuscriptorVariant::MediumFp16)
    );
}
