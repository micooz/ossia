use super::*;

#[test]
fn confirmation_reuses_cached_midi_without_model() {
    let home = tempfile::tempdir().unwrap();
    let input = b"audio";
    let token = ContentHash::of(b"confirmation");
    let root = home.path().join("imports/audio/mobimml-piano");
    let model = Model::Piano(crate::mobimml_piano::active(home.path()));
    let dir = cache(model, &root, &ContentHash::of(input));
    fs::create_dir_all(&dir).unwrap();
    let midi = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/inputs/midi-valid.mid"
    ));
    fs::write(dir.join("output.mid"), midi).unwrap();
    fs::write(dir.join("output.sha256"), ContentHash::of(midi).as_str()).unwrap();
    fs::write(dir.join(format!("confirmation-{token}")), b"").unwrap();
    let preferences = ossia_types::UiPreferences {
        mobimml_piano_enabled: true,
        ..Default::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let mut context = RunContext::new(Duration::from_secs(5));
    context.model_service = Some("mobimml-piano".into());
    context.model_service_config =
        Some(super::super::super::model_services::mobimml_piano_fingerprint(home.path()));
    assert_eq!(confirmed(home.path(), input, &token), Some("mobimml-piano"));
    assert_eq!(
        transcribe(home.path(), model, input, Some(&token), &context)
            .unwrap()
            .0,
        midi
    );
    assert_eq!(
        context.progress().unwrap().phase,
        "reusing-audio-transcription"
    );
    context.report_progress("beat-detection", None);
    let progress = context.progress().unwrap();
    assert_eq!(progress.audio_transcription_reused, Some(true));
    assert!(progress.elapsed_ms.is_some());
    fs::write(dir.join("output.sha256"), b"bad").unwrap();
    assert!(transcribe(home.path(), model, input, Some(&token), &context).is_err());
}

#[test]
fn confirmation_remains_available_after_switching_piano_model() {
    let home = tempfile::tempdir().unwrap();
    let input = b"audio";
    let token = ContentHash::of(b"confirmation");
    let previous = &crate::mobimml_piano::RELEASES[0];
    let root = home.path().join("imports/audio/mobimml-piano");
    let dir = cache(Model::Piano(previous), &root, &ContentHash::of(input));
    fs::create_dir_all(&dir).unwrap();
    let midi = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/inputs/midi-valid.mid"
    ));
    fs::write(dir.join("output.mid"), midi).unwrap();
    fs::write(dir.join("output.sha256"), ContentHash::of(midi).as_str()).unwrap();
    fs::write(dir.join(format!("confirmation-{token}")), b"").unwrap();
    let preferences = ossia_types::UiPreferences {
        mobimml_piano_enabled: true,
        ..Default::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let target = crate::mobimml_piano::target();
    let mut context = RunContext::new(Duration::from_secs(5));
    context.model_service_config =
        Some(super::super::super::model_services::mobimml_piano_release_fingerprint(target));
    assert_eq!(confirmed(home.path(), input, &token), Some("mobimml-piano"));
    let (result, _, _, used) = transcribe(
        home.path(),
        Model::Piano(target),
        input,
        Some(&token),
        &context,
    )
    .unwrap();
    assert_eq!(result, midi);
    assert_eq!(used.metadata().revision, previous.revision);
}
#[test]
fn dettato_confirmation_reuses_cached_midi_without_model() {
    let home = tempfile::tempdir().unwrap();
    let input = b"audio";
    let token = ContentHash::of(b"confirmation");
    let root = home.path().join("imports/audio/dettato");
    let model = Model::Dettato(crate::dettato::active(home.path()));
    let dir = cache(model, &root, &ContentHash::of(input));
    fs::create_dir_all(&dir).unwrap();
    let midi = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/inputs/midi-valid.mid"
    ));
    fs::write(dir.join("output.mid"), midi).unwrap();
    fs::write(dir.join("output.sha256"), ContentHash::of(midi).as_str()).unwrap();
    fs::write(dir.join(format!("confirmation-{token}")), b"").unwrap();
    let preferences = ossia_types::UiPreferences {
        dettato_enabled: true,
        ..Default::default()
    };
    crate::preferences::save(home.path(), &preferences).unwrap();
    let mut context = RunContext::new(Duration::from_secs(5));
    context.model_service = Some("dettato".into());
    context.model_service_config = Some(model.fingerprint());
    assert_eq!(confirmed(home.path(), input, &token), Some("dettato"));
    assert_eq!(
        transcribe(home.path(), model, input, Some(&token), &context)
            .unwrap()
            .0,
        midi
    );
    assert_eq!(
        context.progress().unwrap().phase,
        "reusing-audio-transcription"
    );
    context.report_progress("beat-detection", None);
    let progress = context.progress().unwrap();
    assert_eq!(progress.audio_transcription_reused, Some(true));
    assert!(progress.elapsed_ms.is_some());
    fs::write(dir.join("output.sha256"), b"bad").unwrap();
    assert!(transcribe(home.path(), model, input, Some(&token), &context).is_err());
}
