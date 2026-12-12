use super::*;

#[test]
fn chord_degrees_keep_the_root_spelling_across_octave_boundaries() {
    for (root, expected) in [
        ("B-3", ["Bb3", "C4", "D4", "Eb4", "F4", "G4", "A4"]),
        ("F#", ["F#4", "G#4", "A#4", "B4", "C#5", "D#5", "E#5"]),
    ] {
        let scale = major_scale(&Pitch::from_name(root).unwrap(), 6).unwrap();
        assert_eq!(
            scale
                .iter()
                .map(Pitch::name_with_octave)
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn altered_ninths_keep_their_degree_and_extended_register() {
    let root = Pitch::from_name("B-3").unwrap();
    for (alter, expected) in [(-1, "Cb5"), (1, "C#5")] {
        let modification =
            ChordStepModification::new(ChordStepModificationType::Add, 9, alter).unwrap();
        let mut pitches = vec![root.clone()];
        add_degree(&root, "major", &mut pitches, &["1".into()], &modification).unwrap();
        assert_eq!(pitches[1].name_with_octave(), expected);
    }
}

#[test]
fn alterations_and_subtractions_follow_the_remaining_chord_degrees() {
    use ChordStepModificationType::{Alter, Subtract};
    let mut pitches = ["C3", "E3", "G3"]
        .map(|name| Pitch::from_name(name).unwrap())
        .to_vec();
    let mut degrees = ["1", "3", "5"].map(String::from).to_vec();
    let root = pitches[0].clone();
    apply_modifications(
        &root,
        "major",
        &mut pitches,
        &mut degrees,
        &[
            ChordStepModification::new(Subtract, 3, 0).unwrap(),
            ChordStepModification::new(Alter, 5, -1).unwrap(),
            ChordStepModification::new(Alter, 9, 1).unwrap(),
        ],
    )
    .unwrap();
    assert_eq!(
        pitches
            .iter()
            .map(Pitch::name_with_octave)
            .collect::<Vec<_>>(),
        ["C3", "Gb3", "D#4"]
    );
    assert!(matches!(
        apply_modifications(
            &root,
            "major",
            &mut pitches,
            &mut degrees,
            &[ChordStepModification::new(Subtract, 3, 0).unwrap()]
        ),
        Err(Error::Chord(_))
    ));
}

#[test]
fn raised_seventh_uses_dominant_reference_and_respellings_for_inferred_notes() {
    let modification = ChordStepModification::new(ChordStepModificationType::Add, 7, 1).unwrap();
    for (root, seventh) in [("C3", "B4"), ("E3", "Eb5"), ("B-3", "A5")] {
        let mut pitches = Vec::new();
        add_degree(
            &Pitch::from_name(root).unwrap(),
            "major",
            &mut pitches,
            &[],
            &modification,
        )
        .unwrap();
        assert_eq!(pitches[0].name_with_octave(), seventh, "{root}");
    }
}

#[test]
fn degree_operations_accept_mixed_case_and_reject_unknown_actions() {
    use ChordStepModificationType::*;
    for (action, expected) in [("ADD", Add), ("Subtract", Subtract), ("alter", Alter)] {
        assert_eq!(
            ChordStepModificationType::from_music21_name(action).unwrap(),
            expected
        );
    }
    assert!(ChordStepModificationType::from_music21_name("replace").is_err());
}
