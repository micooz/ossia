use super::*;

#[test]
fn confirmation_reuses_cached_midi_without_model() {
    let home = tempfile::tempdir().unwrap();
    let input = b"audio";
    let token = ContentHash::of(b"confirmation");
    let root = home.path().join("imports/audio/mobimml-piano");
    let dir = cache(&root, &ContentHash::of(input));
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
        Some(super::super::super::model_services::mobimml_piano_fingerprint());
    assert!(confirmed(home.path(), input, &token));
    assert_eq!(
        transcribe(home.path(), input, Some(&token), &context)
            .unwrap()
            .0,
        midi
    );
    fs::write(dir.join("output.sha256"), b"bad").unwrap();
    assert!(transcribe(home.path(), input, Some(&token), &context).is_err());
}
