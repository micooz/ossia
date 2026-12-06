#![cfg(feature = "local-audio")]

#[test]
#[ignore = "requires OSSIA_TEST_PIANO_MODEL and OSSIA_TEST_PIANO_WAV"]
fn real_piano_model_produces_midi() {
    let model = std::env::var_os("OSSIA_TEST_PIANO_MODEL").unwrap();
    let audio = std::env::var_os("OSSIA_TEST_PIANO_WAV").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("output.mid");
    ossia_transcription::mobimml_piano::run(&[model, audio, output.as_os_str().to_owned()])
        .unwrap();
    let midi = std::fs::read(output).unwrap();
    assert!(midi.starts_with(b"MThd"));
    if let Some(path) = std::env::var_os("OSSIA_TEST_PIANO_OUTPUT") {
        std::fs::write(path, midi).unwrap();
    }
}
