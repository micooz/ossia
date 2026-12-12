use super::*;

#[test]
fn key_commands_only_use_known_modes_in_canonical_case() {
    let signature = KeySignature::new(3);
    for (written, mode, tonic) in [("MAJOR", "major", "A"), ("Minor", "minor", "F#")] {
        let key = signature.try_as_key(written).unwrap();
        assert_eq!(key.mode(), mode);
        assert_eq!(key.tonic().name(), tonic);
    }
    for invalid in ["", "maj", "major extra"] {
        assert!(signature.try_as_key(invalid).is_err());
    }
}
