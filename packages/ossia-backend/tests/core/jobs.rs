use super::*;

#[test]
fn midi_notation_validates_input_format() {
    let options = MidiNotation::default();
    assert_eq!(options.engine, MidiNotationEngine::Ossia);
    assert!(validate_midi_notation(Some(&options), InputFormat::Midi).is_ok());
    assert!(validate_midi_notation(Some(&options), InputFormat::Wav).is_ok());
    assert!(validate_midi_notation(Some(&options), InputFormat::MusicXml).is_err());
    assert!(serde_json::from_value::<MidiNotation>(json!({"engine":"music21"})).is_err());
    assert!(serde_json::from_value::<MidiNotation>(json!({"engine":"midi2ly"})).is_err());
    assert!(serde_json::from_value::<MidiNotation>(json!({"engine":"automaticMidi"})).is_err());
    assert!(serde_json::from_value::<MidiNotation>(json!({"engine":"automatic"})).is_err());
    assert!(
        serde_json::from_value::<MidiNotation>(json!({"engine":"automatic", "tempoBpm":134}))
            .is_err()
    );
}

#[test]
fn midi_grid_options_validate_and_serialize() {
    let legacy: MidiNotation = serde_json::from_value(json!({"engine":"ossia"})).unwrap();
    assert_eq!(
        serde_json::to_value(legacy).unwrap(),
        json!({"engine":"ossia"})
    );
    let options: MidiNotation = serde_json::from_value(json!({
        "engine": "ossia", "beatSource": "midi", "timeSignature": {"numerator": 3, "denominator": 4},
        "startOffsetMs": 500, "pickupSixteenths": 4
    })).unwrap();
    assert!(validate_midi_notation(Some(&options), InputFormat::Midi).is_ok());
    assert_eq!(
        serde_json::to_value(&options).unwrap()["beatSource"],
        "midi"
    );
    for bad in [
        json!({"engine":"ossia", "timeSignature":{"numerator":0,"denominator":4}}),
        json!({"engine":"ossia", "timeSignature":{"numerator":4,"denominator":3}}),
        json!({"engine":"ossia", "timeSignature":{"numerator":3,"denominator":4},"pickupSixteenths":12}),
    ] {
        let value: MidiNotation = serde_json::from_value(bad).unwrap();
        assert!(validate_midi_notation(Some(&value), InputFormat::Midi).is_err());
    }
    assert!(serde_json::from_value::<MidiNotation>(
        json!({"engine":"ossia", "beatSource":"guess"})
    )
    .is_err());
}

#[test]
fn duet_does_not_accept_ossia_grid_overrides() {
    let options: MidiNotation = serde_json::from_value(json!({"engine":"duet"})).unwrap();
    assert!(validate_midi_notation(Some(&options), InputFormat::Wav).is_ok());
    for bad in [
        json!({"engine":"duet","beatSource":"midi"}),
        json!({"engine":"duet","timeSignature":{"numerator":4,"denominator":4}}),
        json!({"engine":"duet","startOffsetMs":0}),
        json!({"engine":"duet","pickupSixteenths":0}),
    ] {
        let value: MidiNotation = serde_json::from_value(bad).unwrap();
        assert!(validate_midi_notation(Some(&value), InputFormat::Midi).is_err());
    }
}

#[test]
fn musicxml_converter_requires_a_musicxml_intermediate() {
    let converter = Some(MusicXmlConverter::Ossia);
    assert!(validate_musicxml_converter(converter, None, InputFormat::MusicXml).is_ok());
    assert!(validate_musicxml_converter(converter, None, InputFormat::Mxl).is_ok());
    assert!(validate_musicxml_converter(converter, None, InputFormat::Ly).is_err());
    assert!(validate_musicxml_converter(converter, None, InputFormat::Midi).is_ok());
    assert!(validate_musicxml_converter(converter, None, InputFormat::Wav).is_ok());
    let notation = MidiNotation {
        engine: MidiNotationEngine::Ossia,
        ..Default::default()
    };
    assert!(validate_musicxml_converter(converter, Some(&notation), InputFormat::Midi).is_ok());
    assert!(validate_musicxml_converter(converter, Some(&notation), InputFormat::Wav).is_ok());
}

#[test]
fn instrument_options_are_canonical_and_model_specific() {
    let mut options = ossia_types::AudioOptions {
        instruments: Some(vec![
            "violin".into(),
            "acoustic_piano".into(),
            "violin".into(),
        ]),
    };
    validate_audio_options(
        Some(&mut options),
        InputFormat::Wav,
        Some("muscriptor-small-fp32"),
    )
    .unwrap();
    assert_eq!(
        options.instruments.as_deref().unwrap(),
        ["acoustic_piano", "violin"]
    );
    assert!(validate_audio_options(
        Some(&mut options),
        InputFormat::Wav,
        Some("muscriptor-medium-int4")
    )
    .is_ok());
    assert!(validate_audio_options(Some(&mut options), InputFormat::Ly, None).is_err());
    options.instruments = Some(vec!["piano".into()]);
    assert!(validate_audio_options(
        Some(&mut options),
        InputFormat::Wav,
        Some("muscriptor-small-fp32")
    )
    .unwrap_err()
    .message
    .contains("unknown instrument"));
}

#[test]
fn long_score_import_has_more_time_than_an_ordinary_check() {
    let work = Work::Import(ImportWork {
        musicxml_converter: None,
        midi_notation: None,
        audio_options: None,
        model_service: None,
        model_service_config: None,
        title: "Long score".into(),
        format: InputFormat::Ly,
        author: "test".into(),
        confirmation: None,
        expect: None,
        reference: None,
        bytes: Vec::new(),
    });
    assert!(job_timeout(&work) > job_timeout(&Work::Check));
    assert!(job_timeout(&work) < Duration::from_secs(10 * 60));
    let Work::Import(mut import) = work else {
        unreachable!()
    };
    import.format = InputFormat::Pdf;
    assert_eq!(
        job_timeout(&Work::Import(import)),
        Duration::from_secs(30 * 60)
    );
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn confirmed_audio_can_be_queued_after_switching_to_an_uninstalled_model() {
    struct Engine;
    impl ossia_library::EngineBackend for Engine {
        fn build_id(&self) -> &str {
            "audio-test"
        }
        fn convert(
            &self,
            _: &[u8],
            _: InputFormat,
            _: Option<&ContentHash>,
            _: &RunContext,
        ) -> Result<ImportReport> {
            unreachable!()
        }
        fn compile(
            &self,
            _: &ossia_types::SourceSnapshot,
            _: &CompileOptions,
            _: &std::path::Path,
            _: &RunContext,
        ) -> Result<ossia_types::RenderManifest> {
            unreachable!()
        }
    }
    let home = tempfile::tempdir().unwrap();
    let preferences = UiPreferences {
        muscriptor_enabled: true,
        muscriptor_models: Some(vec![ossia_types::MuscriptorVariant::MediumFp16]),
        ..UiPreferences::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let input = b"audio";
    let token = ContentHash::of(b"confirmed result");
    let previous = crate::muscriptor::model(ossia_types::MuscriptorVariant::SmallFp32);
    let cache = home.path().join("imports/audio/muscriptor").join(format!(
        "{}-{}-{}-{}",
        ContentHash::of(input),
        previous.revision,
        ossia_types::MuscriptorVariant::SmallFp32.id(),
        crate::muscriptor::ADAPTER_VERSION
    ));
    std::fs::create_dir_all(&cache).unwrap();
    std::fs::write(cache.join(format!("confirmation-{token}")), b"").unwrap();
    let runtime = Runtime::new(
        Library::open(home.path()).unwrap(),
        std::sync::Arc::new(Engine),
        "http://localhost:3211".into(),
    );
    let args = ossia_types::ImportArgs {
        musicxml_converter: None,
        midi_notation: None,
        audio_options: None,
        model_service: None,
        title: None,
        format: Some(InputFormat::Wav),
        path: "/tmp/input.wav".into(),
        confirmation: Some(token),
        author: None,
        expect: None,
        reference: None,
        wait_ms: Some(0),
    };
    assert_eq!(
        runtime.import(args, input.to_vec()).unwrap().state,
        ossia_types::JobState::Queued
    );
}

#[test]
fn drum_selection_uses_muscriptor_and_preserves_input_conditioning() {
    let options: MidiNotation =
        serde_json::from_value(json!({"engine":"ossia","partSelection":"drums"})).unwrap();
    assert_eq!(
        audio_service_for_parts(None, Some(&options)).unwrap(),
        Some("muscriptor")
    );
    assert!(audio_service_for_parts(Some("mobimml-piano"), Some(&options)).is_err());
    let service = "muscriptor-small-fp32";
    assert_eq!(
        audio_service_for_parts(Some(service), Some(&options)).unwrap(),
        Some(service)
    );
    let mut conditioning = ossia_types::AudioOptions {
        instruments: Some(vec!["drums".into(), "acoustic_piano".into()]),
    };
    validate_audio_options(Some(&mut conditioning), InputFormat::Wav, Some(service)).unwrap();
    assert_eq!(
        conditioning.instruments.unwrap(),
        ["acoustic_piano", "drums"]
    );
    assert!(MidiNotation {
        engine: MidiNotationEngine::Duet,
        ..options
    }
    .validate()
    .is_err());
}

#[test]
fn family_selection_routes_to_a_multitrack_service_and_all_keeps_the_requested_model() {
    let mut notation: MidiNotation = serde_json::from_value(
        json!({"engine":"ossia","partSelection":{"include":{"families":["bass"]}}}),
    )
    .unwrap();
    assert_eq!(
        audio_service_for_parts(None, Some(&notation)).unwrap(),
        Some("muscriptor")
    );
    assert!(audio_service_for_parts(Some("mobimml-piano"), Some(&notation)).is_err());
    notation.part_selection = Some(ossia_types::PartSelection::All);
    assert_eq!(
        audio_service_for_parts(Some("mobimml-piano"), Some(&notation)).unwrap(),
        Some("mobimml-piano")
    );
}
