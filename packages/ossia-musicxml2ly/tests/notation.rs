use super::*;

impl Tie {
    pub(crate) fn placement(&self) -> Option<Placement> {
        self.placement
    }
    pub(crate) fn style(&self) -> TieStyle {
        self.style
    }
}

impl Lyric {
    pub(crate) fn new(text: impl Into<String>) -> Self {
        let mut lyric = Self::unsung();
        lyric.text = Some(text.into());
        lyric
    }
    pub(crate) fn components(&self) -> &[Lyric] {
        &self.components
    }
    pub(crate) fn identifier(&self) -> String {
        self.identifier
            .clone()
            .unwrap_or_else(|| self.number.to_string())
    }
    pub(crate) fn is_hidden(&self) -> bool {
        self.hidden.0
    }
}

#[test]
fn notehead_names_distinguish_shapes_with_similar_spellings() {
    for (name, expected) in [
        ("normal", Notehead::Normal),
        ("none", Notehead::NoneShape),
        ("x", Notehead::X),
        ("cross", Notehead::Cross),
        ("fa", Notehead::Fa),
        ("fa up", Notehead::FaUp),
        ("slash", Notehead::Slash),
        ("slashed", Notehead::Slashed),
        ("triangle", Notehead::Triangle),
        ("inverted triangle", Notehead::InvertedTriangle),
    ] {
        assert_eq!(Notehead::from_name(name).unwrap(), expected);
    }
    assert!(Notehead::from_name("unknown").is_err());
}

#[test]
fn absent_stem_is_distinct_from_unspecified_direction() {
    assert_eq!(
        StemDirection::from_name("none").unwrap(),
        StemDirection::NoStem
    );
    assert_eq!(
        StemDirection::from_name("noStem").unwrap(),
        StemDirection::NoStem
    );
    assert_eq!(
        StemDirection::from_name("unspecified").unwrap(),
        StemDirection::Unspecified
    );
    assert_eq!(StemDirection::from_name("up").unwrap(), StemDirection::Up);
    assert!(StemDirection::from_name("sideways").is_err());
}

#[test]
fn tie_endings_distinguish_stop_continue_and_let_ring() {
    for (name, kind) in [
        ("stop", TieType::Stop),
        ("continue", TieType::Continue),
        ("let-ring", TieType::LetRing),
        ("continue-let-ring", TieType::ContinueLetRing),
    ] {
        assert_eq!(TieType::from_name(name).unwrap(), kind);
    }
    assert!(TieType::from_name("end").is_none());
}

#[test]
fn replacing_a_composite_lyric_removes_the_elision() {
    let mut lyric = Lyric::unsung();
    lyric.set_justify(Some(Justification::from_name("RIGHT").unwrap()));
    let mut second = Lyric::new("il");
    second.set_elision_before("‿");
    lyric.set_components(vec![Lyric::new("to"), second]);
    assert_eq!(lyric.syllabic(), Syllabic::Composite);
    assert_eq!(lyric.text(), "to‿il");
    lyric.set_text("solo");
    assert_eq!(lyric.text(), "solo");
    assert!(!lyric.is_composite());
    assert_eq!(lyric.justify.0, Some(Justification::Right));
}

#[test]
fn note_sizes_distinguish_cue_grace_and_combined_symbols() {
    for (name, expected) in [
        ("full", NoteSize::Full),
        ("cue", NoteSize::Cue),
        ("grace", NoteSize::Grace),
        ("grace-cue", NoteSize::GraceCue),
        ("large", NoteSize::Large),
    ] {
        assert_eq!(NoteSize::from_name(name), Some(expected));
    }
    assert_eq!(NoteSize::from_name("small"), None);
}

#[test]
fn lyric_justification_and_syllable_positions_have_distinct_spelling_rules() {
    assert_eq!(
        Justification::from_name("FULL").unwrap(),
        Justification::Full
    );
    assert!(Justification::from_name("spread").is_err());
    assert_eq!(
        Syllabic::from_name("composite").unwrap(),
        Syllabic::Composite
    );
    assert!(Syllabic::from_name("Middle").is_none());
}
