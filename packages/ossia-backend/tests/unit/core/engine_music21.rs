use super::*;
use std::{fs, time::Duration};

#[test]
#[ignore = "requires OSSIA_TEST_LILYPOND_ROOT, OSSIA_TEST_WAV and OSSIA_TEST_MIDI"]
fn audio_reuses_cached_midi_and_binds_confirmation_to_notation() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_LILYPOND_ROOT").unwrap());
    let wav = fs::read(std::env::var_os("OSSIA_TEST_WAV").unwrap()).unwrap();
    let midi = fs::read(std::env::var_os("OSSIA_TEST_MIDI").unwrap()).unwrap();
    let home = tempfile::tempdir().unwrap();
    let variant = MuscriptorVariant::SmallFp32;
    let model = crate::muscriptor::model(variant);
    let model_dir = crate::muscriptor::model_dir(home.path(), variant);
    fs::create_dir_all(&model_dir).unwrap();
    for (name, size, _) in model.files {
        let path = model_dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::File::create(path).unwrap().set_len(*size).unwrap();
    }
    crate::preferences::save(
        home.path(),
        &UiPreferences {
            muscriptor_enabled: true,
            muscriptor_model: variant,
            muscriptor_models: Some(vec![variant]),
            ..UiPreferences::default()
        },
    )
    .unwrap();
    let cache = home.path().join("imports/audio/muscriptor").join(format!(
        "{}-{}-{}",
        ContentHash::of(&wav),
        model.revision,
        crate::muscriptor::ADAPTER_VERSION
    ));
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("output.mid"), &midi).unwrap();
    fs::write(cache.join("output.sha256"), ContentHash::of(&midi).as_str()).unwrap();
    let mut context = RunContext::new(Duration::from_secs(180));
    context.model_service = Some("muscriptor-small-fp32".into());
    context.model_service_config = Some(super::super::model_services::muscriptor_fingerprint(
        variant,
    ));
    context.midi_notation = Some(MidiNotation {
        engine: MidiNotationEngine::Music21,
        tempo_bpm: None,
    });
    let engine = Engine::verify(&root, &home.path().join("scratch"), &context).unwrap();
    let runtime = RuntimeEngine::new(engine, home.path().to_owned(), None);
    let first = runtime
        .convert(&wav, InputFormat::Wav, None, &context)
        .unwrap();
    assert_eq!(first.status, ImportStatus::NeedsConfirmation);
    assert!(first.audio_source.as_ref().unwrap().ends_with("output.mid"));
    context.midi_notation.as_mut().unwrap().tempo_bpm = Some(134);
    let second = runtime
        .convert(&wav, InputFormat::Wav, None, &context)
        .unwrap();
    assert_eq!(second.status, ImportStatus::Clean);
    assert_eq!(first.audio_source, second.audio_source);
    assert_eq!(second.midi_notation, context.midi_notation);
    assert_eq!(
        runtime
            .convert(
                &wav,
                InputFormat::Wav,
                first.confirmation.as_ref(),
                &context
            )
            .unwrap_err()
            .code,
        ErrorCode::Conflict
    );
    assert_eq!(fs::read(cache.join("output.mid")).unwrap(), midi);
}
