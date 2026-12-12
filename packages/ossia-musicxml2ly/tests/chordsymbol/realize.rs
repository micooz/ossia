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
        add_degree(&root, "major", &mut pitches, &["P1"], &modification).unwrap();
        assert_eq!(pitches[1].name_with_octave(), expected);
    }
}

#[test]
fn alterations_and_subtractions_follow_the_remaining_chord_degrees() {
    use ChordStepModificationType::{Alter, Subtract};
    let mut pitches = ["C3", "E3", "G3"]
        .map(|name| Pitch::from_name(name).unwrap())
        .to_vec();
    let mut degrees = vec!["P1", "M3", "P5"];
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

#[test]
fn extensions_keep_their_order_when_the_chord_moves_down_an_octave() {
    let root = Pitch::from_name("C").unwrap();
    for (kind, expected) in [
        ("major-ninth", "C3 E3 G3 B3 D4"),
        ("dominant-11th", "C2 E2 G2 Bb2 D3 F3"),
        ("minor-13th", "C2 Eb2 G2 Bb2 D3 F3 A3"),
        ("diminished-seventh", "C3 Eb3 Gb3 Bbb3"),
        ("unknown", "C3"),
    ] {
        let pitches = root_position(&root, kind, &[]).unwrap();
        assert_eq!(
            pitches
                .iter()
                .map(Pitch::name_with_octave)
                .collect::<Vec<_>>()
                .join(" "),
            expected,
            "{kind}"
        );
    }
}

#[test]
fn adding_an_existing_degree_replaces_its_natural_note_only() {
    let root = Pitch::from_name("C").unwrap();
    let flat_fifth = ChordStepModification::new(ChordStepModificationType::Add, 5, -1).unwrap();
    for (kind, names) in [("major", "C E Gb"), ("augmented", "C E Gb G#")] {
        let pitches = root_position(&root, kind, std::slice::from_ref(&flat_fifth)).unwrap();
        assert_eq!(
            pitches
                .iter()
                .map(Pitch::name)
                .collect::<Vec<_>>()
                .join(" "),
            names
        );
    }
}

#[test]
fn subtracting_the_only_degree_keeps_a_root_for_inversion_lookup() {
    let root = Pitch::from_name("F#").unwrap();
    let remove = ChordStepModification::new(ChordStepModificationType::Subtract, 1, 0).unwrap();
    let pitches = root_position(&root, "pedal", &[remove.clone(), remove]).unwrap();
    assert_eq!(pitches.len(), 1);
    assert_eq!(pitches[0].name_with_octave(), "F#3");
}

#[test]
fn large_degree_changes_use_chromatic_spelling_after_three_augmented_unisons() {
    for (shift, expected) in [
        (-4, "M-3"),
        (-3, "AAA-1"),
        (-2, "AA-1"),
        (-1, "A-1"),
        (0, "P1"),
        (1, "A1"),
        (2, "AA1"),
        (3, "AAA1"),
        (4, "M3"),
    ] {
        assert_eq!(
            interval_of_alteration(shift).unwrap().directed_name(),
            expected
        );
    }
}
