use super::*;

#[test]
fn rejects_invalid_lengths_without_changing_the_existing_duration() {
    let mut duration = Duration::quarter();
    for length in [-0.25, FloatType::NAN, FloatType::INFINITY] {
        assert!(Duration::new(length).is_err());
        assert!(duration.set_quarter_length(length).is_err());
        assert_eq!(duration.quarter_length(), 1.0);
    }
}

#[test]
fn distinguishes_double_dots_from_tied_components() {
    let dotted = Duration::new(1.75).unwrap();
    assert_eq!(dotted.components(), [(DurationType::Quarter, 2)]);
    let tied = Duration::new(1.25).unwrap();
    assert_eq!(
        tied.components(),
        [(DurationType::Quarter, 0), (DurationType::Sixteenth, 0)]
    );
    assert!(tied.tuplets().is_empty());
}

#[test]
fn infers_an_eighth_triplet_from_a_third_of_a_quarter() {
    let duration = Duration::new(1.0 / 3.0).unwrap();
    assert_eq!(duration.components(), [(DurationType::Eighth, 0)]);
    let tuplets = duration.tuplets();
    assert_eq!(tuplets.len(), 1);
    assert_eq!(
        (tuplets[0].tuplet_actual().0, tuplets[0].tuplet_normal().0),
        (3, 2)
    );
}

#[test]
fn nested_tuplets_scale_the_written_value_once_per_ratio() {
    let mut duration = Duration::from_type(DurationType::Eighth);
    duration.set_tuplets(vec![Tuplet::ratio(5, 4), Tuplet::ratio(3, 2)]);
    assert_eq!(
        duration.aggregate_tuplet_multiplier(),
        FractionType::new(8, 15)
    );
    assert_eq!(duration.quarter_length(), 4.0 / 15.0);
    assert_eq!(duration.components(), [(DurationType::Eighth, 0)]);
    duration.set_tuplets(Vec::new());
    assert_eq!(duration.quarter_length(), 0.5);
}

#[test]
fn relinking_recomputes_notation_from_sounding_length() {
    let mut duration = Duration::from_type_with_dots(DurationType::Quarter, 1);
    duration.set_linked(false);
    duration.set_quarter_length(1.0).unwrap();
    assert_eq!(duration.components(), [(DurationType::Quarter, 1)]);
    assert_eq!(duration.quarter_length(), 1.0);
    duration.set_linked(true);
    assert_eq!(duration.components(), [(DurationType::Quarter, 0)]);
}

#[test]
fn grace_notes_keep_the_written_value_without_tuplet_time() {
    let grace = Duration::new(1.0 / 3.0).unwrap().grace_duration();
    assert!(grace.is_grace());
    assert_eq!(grace.quarter_length(), 0.0);
    assert_eq!(grace.components(), [(DurationType::Eighth, 0)]);
    assert!(grace.tuplets().is_empty());
}

impl Tuplet {
    pub(crate) fn placement(&self) -> Option<crate::notation::Placement> {
        self.notation.0.placement
    }
    pub(crate) fn bracket(&self) -> TupletBracket {
        self.notation.0.bracket
    }
}
