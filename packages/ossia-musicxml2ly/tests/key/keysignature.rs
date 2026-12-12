use super::*;

#[test]
fn resolves_the_seven_modal_tonics_from_a_shared_signature() {
    let signature = KeySignature::new(1);
    for (tonic, mode) in [
        ("G", "ionian"),
        ("A", "dorian"),
        ("B", "phrygian"),
        ("C", "lydian"),
        ("D", "mixolydian"),
        ("E", "aeolian"),
        ("F#", "locrian"),
    ] {
        let key = signature.try_as_key(mode).unwrap();
        assert_eq!(key.mode(), mode, "{tonic}");
        assert_eq!(key.tonic().name(), tonic);
    }
    assert!(matches!(
        signature.try_as_key("unknown"),
        Err(Error::Key(_))
    ));
}

#[test]
fn orders_alterations_by_fifths_and_leaves_other_steps_natural() {
    for (count, expected) in [(3, ["F#", "C#", "G#"]), (-3, ["Bb", "Eb", "Ab"])] {
        let signature = KeySignature::new(count);
        let altered = signature.altered_pitches().unwrap();
        assert_eq!(
            altered.iter().map(Pitch::name).collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn enharmonic_tonics_retain_their_distinct_signatures() {
    for (tonic, count) in [("Gb", -6), ("F#", 6), ("Db", -5), ("C#", 7)] {
        assert_eq!(sharps_to_pitch(count).unwrap().name(), tonic);
    }
}

#[test]
fn rejects_extreme_fifths_counts_in_both_directions() {
    for count in [IntegerType::MIN, IntegerType::MAX] {
        assert!(matches!(sharps_to_pitch(count), Err(Error::Key(_))));
        assert!(matches!(
            KeySignature::new(count).altered_pitches(),
            Err(Error::Key(_))
        ));
    }
}

impl KeySignature {
    pub(crate) fn sharps(&self) -> IntegerType {
        self.sharps
    }
    pub(crate) fn is_non_traditional(&self) -> bool {
        self.non_traditional
    }
}

#[test]
fn the_major_key_fallback_for_out_of_range_counts_is_c_major() {
    let key = KeySignature::new(IntegerType::MAX).major_key();
    assert_eq!(key.tonic().name(), "C");
    assert_eq!(key.mode(), "major");
}
