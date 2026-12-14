use super::*;

#[test]
fn recognition_model_details_cover_import_specific_limitations() {
    let home = tempfile::tempdir().unwrap();
    for (id, expected) in [
        ("homr", &["title", "parts", "beams", "octaves"][..]),
        ("copisteria", &["multi-measure", "endings", "shorten"][..]),
        ("audiveris", &["ocr", "layout"][..]),
    ] {
        let entries = catalog::catalog(
            home.path(),
            catalog::CatalogArgs {
                id: Some(id.into()),
                ..Default::default()
            },
        )
        .unwrap();
        let detail = &entries[0]["detail"];
        let limitations = detail["limitations"].as_str().unwrap().to_lowercase();
        if id == "homr" {
            assert!(detail["licenseNotes"]
                .as_str()
                .unwrap()
                .contains("Camera-PrIMuS"));
        }
        for term in expected {
            assert!(
                limitations.contains(term),
                "{id}: missing {term}: {limitations}"
            );
        }
    }
}

#[test]
fn service_selection_only_loads_the_relevant_capability() {
    let home = tempfile::tempdir().unwrap();
    let preferences = UiPreferences {
        copisteria_enabled: true,
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![ossia_types::MuscriptorVariant::SmallFp32]),
        realesrgan_enabled: true,
        realesrgan_models: vec![ossia_types::RealEsrganVariant::Fp32],
        ..Default::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let score = list_for(home.path(), Some("score_transcription"), None).unwrap();
    let audio = list_for(home.path(), Some("audio_transcription"), None).unwrap();
    let image = list_for(home.path(), Some("image_enhancement"), None).unwrap();
    assert_eq!(
        score.iter().map(|s| s.id).collect::<Vec<_>>(),
        ["copisteria"]
    );
    assert_eq!(
        audio.iter().map(|s| s.id).collect::<Vec<_>>(),
        ["muscriptor-small-fp32"]
    );
    assert_eq!(
        image.iter().map(|s| s.id).collect::<Vec<_>>(),
        ["realesrgan-x2-fp32"]
    );
}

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
fn homr_requires_enablement_and_reports_supported_formats() {
    let home = tempfile::tempdir().unwrap();
    assert!(list(home.path())
        .unwrap()
        .iter()
        .all(|service| service.id != "homr"));
    let preferences = UiPreferences {
        homr_enabled: true,
        ..Default::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let services = list(home.path()).unwrap();
    let value = serde_json::to_value(
        services
            .iter()
            .find(|service| service.id == "homr")
            .unwrap(),
    )
    .unwrap();
    assert_eq!(value["ready"], false);
    assert_eq!(
        value["capabilities"][0]["formats"],
        serde_json::json!(["pdf", "png", "jpeg"])
    );
    assert!(fingerprint(home.path(), "homr").unwrap().is_some());
}

#[test]
fn homr_with_same_size_corrupt_models_is_not_ready() {
    let home = tempfile::tempdir().unwrap();
    let preferences = UiPreferences {
        homr_enabled: true,
        ..Default::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let directory = crate::homr::release_dir(home.path());
    std::fs::create_dir_all(&directory).unwrap();
    for model in crate::homr::models() {
        std::fs::File::create(directory.join(model.file))
            .unwrap()
            .set_len(model.size)
            .unwrap();
    }
    let services = list(home.path()).unwrap();
    let service = services
        .iter()
        .find(|service| service.id == "homr")
        .unwrap();
    assert!(!service.ready);
}

#[test]
fn corrupted_audio_and_enhancement_models_are_not_ready() {
    if !crate::audio_models::supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let variant = ossia_types::MuscriptorVariant::SmallFp32;
    let preferences = UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![variant]),
        mobimml_piano_enabled: true,
        realesrgan_enabled: true,
        realesrgan_models: vec![ossia_types::RealEsrganVariant::Fp32],
        ..Default::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let model = crate::muscriptor::model(variant);
    let directory = crate::muscriptor::release_dir(home.path(), variant, &model);
    std::fs::create_dir_all(&directory).unwrap();
    for (name, size, _) in model.files {
        std::fs::File::create(directory.join(name))
            .unwrap()
            .set_len(*size)
            .unwrap();
    }
    let piano = crate::mobimml_piano::target();
    let directory = crate::mobimml_piano::release_dir(home.path(), piano);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::File::create(directory.join(piano.filename))
        .unwrap()
        .set_len(piano.size)
        .unwrap();
    let image = crate::realesrgan::target();
    let path =
        crate::realesrgan::release_path(home.path(), image, ossia_types::RealEsrganVariant::Fp32)
            .unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::File::create(path)
        .unwrap()
        .set_len(image.fp32.1)
        .unwrap();
    let services = list(home.path()).unwrap();
    for id in [
        "muscriptor-small-fp32",
        "mobimml-piano",
        "realesrgan-x2-fp32",
    ] {
        assert!(
            !services
                .iter()
                .find(|service| service.id == id)
                .unwrap()
                .ready,
            "{id}"
        );
    }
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
fn selected_corrupt_model_is_not_ready() {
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
        select_audio(home.path(), None, ossia_types::InputFormat::Wav)
            .unwrap_err()
            .code,
        ErrorCode::RuntimeUnavailable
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

#[test]
fn dettato_is_independent_and_never_resolves_the_muscriptor_alias() {
    let home = tempfile::tempdir().unwrap();
    assert!(
        !crate::preferences::load(home.path())
            .unwrap()
            .dettato_enabled
    );
    let prefs = UiPreferences {
        dettato_enabled: true,
        ..Default::default()
    };
    crate::preferences::save(home.path(), &prefs).unwrap();
    let entries = list(home.path()).unwrap();
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.id, "dettato");
    assert_eq!(entry.location, "local");
    assert!(!entry.ready);
    assert_eq!(entry.capabilities[0].formats, ["wav"]);
    assert_eq!(entry.capabilities[0].audio_options, Some(vec![]));
    assert_eq!(
        fingerprint(home.path(), "dettato").unwrap(),
        Some(crate::dettato::fingerprint(crate::dettato::target()))
    );
    let auto = || service("dettato", "audio_transcription", vec!["wav"], true);
    let other = || {
        service(
            "muscriptor-small-fp32",
            "audio_transcription",
            vec!["wav"],
            true,
        )
    };
    assert_eq!(
        select_audio_from(vec![auto()], None, "wav").unwrap(),
        "dettato"
    );
    assert!(select_audio_from(vec![auto()], Some("muscriptor"), "wav").is_err());
    assert_eq!(
        select_audio_from(vec![auto(), other()], Some("muscriptor"), "wav").unwrap(),
        "muscriptor-small-fp32"
    );
    assert_eq!(
        select_audio_from(vec![auto(), other()], Some("dettato"), "wav").unwrap(),
        "dettato"
    );
    assert_eq!(
        select_audio_from(vec![auto(), other()], None, "wav")
            .unwrap_err()
            .detail
            .unwrap()["reason"],
        "model-service-required"
    );
}
