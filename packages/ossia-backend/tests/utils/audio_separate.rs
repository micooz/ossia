use super::*;

#[test]
fn resolve_stems_defaults_and_rejects_empty_or_duplicates() {
    assert_eq!(
        resolve_stems(None).unwrap(),
        vec![AudioStem::Vocals, AudioStem::Accompaniment]
    );
    assert_eq!(
        resolve_stems(Some(vec![AudioStem::Drums, AudioStem::Bass])).unwrap(),
        vec![AudioStem::Drums, AudioStem::Bass]
    );
    assert!(resolve_stems(Some(vec![])).is_err());
    assert!(resolve_stems(Some(vec![AudioStem::Vocals, AudioStem::Vocals])).is_err());
}

#[test]
fn validate_checks_paths_clobber_header_and_model_availability() {
    let home = tempfile::tempdir().unwrap();
    let wav = b"RIFF\x24\x00\x00\x00WAVEfmt ";
    let stems = vec![AudioStem::Vocals];
    let out_dir = home.path().join("stems");

    // Relative paths are rejected.
    assert!(validate(
        home.path(),
        "input.wav",
        out_dir.to_str().unwrap(),
        AudioSeparationModel::Scnet,
        &stems,
        wav
    )
    .is_err());

    // Non-WAV input is rejected.
    let abs_in = home.path().join("input.wav");
    assert!(validate(
        home.path(),
        abs_in.to_str().unwrap(),
        out_dir.to_str().unwrap(),
        AudioSeparationModel::Scnet,
        &stems,
        b"ID3notawav"
    )
    .is_err());

    // Existing stem output is never overwritten.
    fs::create_dir_all(&out_dir).unwrap();
    fs::write(out_dir.join("vocals.wav"), wav).unwrap();
    assert!(validate(
        home.path(),
        abs_in.to_str().unwrap(),
        out_dir.to_str().unwrap(),
        AudioSeparationModel::Scnet,
        &stems,
        wav
    )
    .is_err());
    fs::remove_file(out_dir.join("vocals.wav")).unwrap();

    // Disabled / uninstalled model fails with RuntimeUnavailable.
    let err = validate(
        home.path(),
        abs_in.to_str().unwrap(),
        out_dir.to_str().unwrap(),
        AudioSeparationModel::Scnet,
        &stems,
        wav,
    )
    .unwrap_err();
    assert_eq!(err.code, ErrorCode::RuntimeUnavailable);
}
