use super::*;

#[test]
fn infers_major_or_minor_from_case_and_explicit_suffixes() {
    for (name, mode, sharps) in [
        ("Eb", "major", -3),
        ("eb", "minor", -6),
        ("F#m", "minor", 3),
        ("f#M", "major", 6),
    ] {
        let key = Key::from_tonic(name).unwrap();
        assert_eq!(key.mode(), mode, "{name}");
        assert_eq!(key.sharps, sharps, "{name}");
    }
}
