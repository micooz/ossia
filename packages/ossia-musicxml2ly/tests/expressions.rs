use super::*;

impl RehearsalMark {
    pub(crate) fn enclosure(&self) -> Option<&str> {
        self.enclosure.0.as_deref()
    }

    pub(crate) fn placement(&self) -> Option<crate::notation::Placement> {
        self.placement.0
    }
}

impl Ornament {
    pub(crate) fn number_of_marks(&self) -> u8 {
        self.number_of_marks
    }

    pub(crate) fn delay(&self) -> OrnamentDelay {
        self.delay
    }
    pub(crate) fn placement(&self) -> Option<&str> {
        self.placement.as_deref()
    }
    pub(crate) fn upper_accidental(&self) -> Option<&Accidental> {
        self.upper_accidental.as_ref()
    }
    pub(crate) fn lower_accidental(&self) -> Option<&Accidental> {
        self.lower_accidental.as_ref()
    }
    pub(crate) fn accidental(&self) -> Option<&Accidental> {
        self.accidental.as_ref()
    }
}

impl TextExpression {
    pub(crate) fn content(&self) -> &str {
        &self.content
    }
    pub(crate) fn placement(&self) -> Option<crate::notation::Placement> {
        self.placement.0
    }
}

#[test]
fn a_tied_split_keeps_the_trill_on_the_attack_and_the_fermata_on_the_release() {
    let marks = [
        Expression::from(Ornament::of_kind(OrnamentKind::Trill)),
        Expression::Arpeggio(ArpeggioType::Normal),
        Expression::from(Fermata::new()),
    ];
    let (attack, release) = split_expressions(&marks);
    assert_eq!(attack, marks[..2]);
    assert_eq!(release, marks[2..]);
}

#[test]
fn invalid_tremolo_marks_preserve_the_last_valid_count() {
    let mut tremolo = Ornament::of_kind(OrnamentKind::Tremolo);
    for marks in [0, 8] {
        tremolo.set_number_of_marks(marks).unwrap();
        assert_eq!(tremolo.number_of_marks, marks);
    }
    assert!(matches!(
        tremolo.set_number_of_marks(9),
        Err(Error::Expression(_))
    ));
    assert_eq!(tremolo.number_of_marks, 8);
}

#[test]
fn downward_arpeggiation_differs_from_an_unspread_chord() {
    assert_eq!(ArpeggioType::from_name("down").unwrap(), ArpeggioType::Down);
    assert_eq!(
        ArpeggioType::from_name("non-arpeggio").unwrap(),
        ArpeggioType::NonArpeggio
    );
    assert!(ArpeggioType::from_name("backwards").is_err());
}

#[test]
fn turns_repeat_across_ties_while_shakes_and_mordents_stay_on_the_attack() {
    let marks = [
        OrnamentKind::Turn,
        OrnamentKind::Shake,
        OrnamentKind::InvertedTurn,
        OrnamentKind::Mordent,
    ]
    .map(|kind| Expression::from(Ornament::of_kind(kind)));
    let (first, second) = split_expressions(&marks);
    assert_eq!(first, marks);
    assert_eq!(second, [marks[0].clone(), marks[2].clone()]);
}
