use super::*;

#[test]
fn midi_notation_validates_format_engine_and_tempo() {
    let mut options = MidiNotation {
        engine: MidiNotationEngine::Music21,
        tempo_bpm: Some(134),
    };
    assert!(validate_midi_notation(Some(&options), InputFormat::Midi).is_ok());
    assert!(validate_midi_notation(Some(&options), InputFormat::Wav).is_ok());
    assert!(validate_midi_notation(Some(&options), InputFormat::MusicXml).is_err());
    options.tempo_bpm = Some(0);
    assert!(validate_midi_notation(Some(&options), InputFormat::Midi).is_err());
    options.tempo_bpm = Some(120);
    options.engine = MidiNotationEngine::Midi2ly;
    assert!(validate_midi_notation(Some(&options), InputFormat::Midi).is_err());
    options.engine = MidiNotationEngine::Automatic;
    assert!(validate_midi_notation(Some(&options), InputFormat::Midi).is_err());
    options.tempo_bpm = None;
    assert!(validate_midi_notation(Some(&options), InputFormat::Midi).is_ok());
    assert!(validate_midi_notation(Some(&options), InputFormat::Wav).is_ok());
    assert!(validate_midi_notation(Some(&options), InputFormat::MusicXml).is_err());
}

#[test]
fn musicxml_converter_requires_a_musicxml_intermediate() {
    let converter = Some(MusicXmlConverter::Music21);
    assert!(validate_musicxml_converter(converter, None, InputFormat::MusicXml).is_ok());
    assert!(validate_musicxml_converter(converter, None, InputFormat::Mxl).is_ok());
    assert!(validate_musicxml_converter(converter, None, InputFormat::Ly).is_err());
    assert!(validate_musicxml_converter(converter, None, InputFormat::Midi).is_err());
    for engine in [MidiNotationEngine::Music21, MidiNotationEngine::Automatic] {
        let notation = MidiNotation {
            engine,
            tempo_bpm: None,
        };
        assert!(validate_musicxml_converter(converter, Some(&notation), InputFormat::Midi).is_ok());
        assert!(validate_musicxml_converter(converter, Some(&notation), InputFormat::Wav).is_ok());
    }
    let notation = MidiNotation {
        engine: MidiNotationEngine::Midi2ly,
        tempo_bpm: None,
    };
    assert!(validate_musicxml_converter(converter, Some(&notation), InputFormat::Midi).is_err());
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
        "{}-{}-{}",
        ContentHash::of(input),
        previous.revision,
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
