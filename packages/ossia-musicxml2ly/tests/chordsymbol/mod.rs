use super::*;

impl ChordSymbol {
    pub(crate) fn kind(&self) -> &str {
        &self.kind
    }
}

#[test]
fn slash_chords_use_the_written_root_and_default_abbreviation() {
    let symbol = ChordSymbol::from_harmony(
        Pitch::from_name("B-").unwrap(),
        resolve_kind_alias("half-diminished"),
        Some(Pitch::from_name("D-").unwrap()),
        "",
    )
    .unwrap();
    assert_eq!(symbol.figure(), "Bbø7/Db");
    assert_eq!(symbol.kind_text(), None);
}

#[test]
fn a_modified_extension_can_supply_an_inversion_without_rewriting_the_figure() {
    let mut symbol = ChordSymbol::from_harmony(
        Pitch::from_name("C").unwrap(),
        "dominant-seventh",
        None,
        "7",
    )
    .unwrap();
    let flat_ninth = ChordStepModification::new(ChordStepModificationType::Add, 9, -1).unwrap();
    symbol.add_chord_step_modification(flat_ninth.clone());
    symbol.add_chord_step_modification(flat_ninth);
    assert_eq!(symbol.chord_step_modifications().len(), 1);
    symbol.apply_inversion(4).unwrap();
    assert_eq!(symbol.bass().unwrap().name(), "Db");
    assert_eq!(symbol.figure(), "C7");
    assert_eq!(symbol.kind_text(), Some("7"));
}

#[test]
fn unknown_kinds_preserve_the_label_and_report_unsupported_root_suffixes() {
    for (text, expected) in [("", "(other)"), ("cluster", "cluster")] {
        let symbol =
            ChordSymbol::from_harmony(Pitch::from_name("F#").unwrap(), "other", None, text)
                .unwrap();
        assert_eq!(symbol.kind_text(), Some(expected));
    }
    let error =
        ChordSymbol::from_harmony(Pitch::from_name("B-").unwrap(), "other", None, "").unwrap_err();
    assert!(
        matches!(error, Error::Chord(message) if message.contains("Invalid chord abbreviation 'b'"))
    );
}

#[test]
fn quarter_tone_slash_bass_uses_a_label_and_retains_the_written_pitch() {
    let symbol = ChordSymbol::from_harmony(
        Pitch::default(),
        "major",
        Some(Pitch::from_name("G~").unwrap()),
        "",
    )
    .unwrap();
    assert_eq!(symbol.kind_text(), Some("(major)"));
    assert_eq!(symbol.bass().unwrap().name(), "G~");
}
