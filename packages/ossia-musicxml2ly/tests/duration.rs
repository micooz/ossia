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

#[test]
fn short_written_values_halve_at_every_flag_level() {
    for (name, denominator) in [
        ("32nd", 32),
        ("64th", 64),
        ("128th", 128),
        ("256th", 256),
        ("512th", 512),
        ("1024th", 1024),
        ("2048th", 2048),
    ] {
        let kind = DurationType::from_music21_name(name).unwrap();
        assert_eq!(kind.music21_name(), name);
        assert_eq!(kind.quarter_length(), 4.0 / f64::from(denominator));
    }
    assert!(DurationType::from_music21_name("4096th").is_none());
}

#[test]
fn lengths_below_the_shortest_note_do_not_create_a_spurious_tuplet() {
    let duration = Duration::new(1.0 / 1024.0).unwrap();
    assert!(duration.components().is_empty());
    assert!(duration.tuplets().is_empty());
    assert_eq!(duration.quarter_length(), 1.0 / 1024.0);
}

#[test]
fn uncommon_tuplets_reduce_the_ratio_without_changing_the_length() {
    for (length, expected, written) in [
        (6.0 / 5.0, (5, 3), DurationType::Half),
        (1.0 / 6.0, (3, 2), DurationType::Sixteenth),
    ] {
        let (tuplet, kind, dots) = quarter_length_to_non_power_of_2_tuplet(length).unwrap();
        assert_eq!(
            (tuplet.tuplet_actual().0, tuplet.tuplet_normal().0),
            expected
        );
        assert_eq!((kind, dots), (written, 0));
        let mut duration = Duration::from_type(kind);
        duration.set_tuplets(vec![tuplet]);
        assert_eq!(duration.quarter_length(), length);
    }
}

#[test]
fn an_unwritable_value_keeps_its_length_without_a_fake_note_type() {
    for length in [1.0 / 1024.0, 129.0] {
        let duration = Duration::new(length).unwrap();
        let written = duration.written_values();
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].duration_type(), None);
        assert_eq!(written[0].quarter_length(), length);
    }
}

#[test]
fn empty_grace_defaults_to_a_silent_eighth() {
    let grace = Duration::new(0.0).unwrap().grace_duration();
    assert_eq!(grace.components(), [(DurationType::Eighth, 0)]);
    assert_eq!(grace.quarter_length_no_tuplets(), 0.0);
    assert!(grace.is_grace());
}

#[test]
fn changing_tuplets_on_an_unlinked_duration_keeps_the_sounding_length() {
    let mut duration = Duration::from_type_with_dots(DurationType::Quarter, 1);
    duration.set_linked(false);
    duration.set_tuplets(vec![Tuplet::ratio(3, 2)]);
    assert_eq!(duration.quarter_length(), 1.5);
    assert_eq!(duration.type_and_dots(), Some((DurationType::Quarter, 1)));
    duration.set_linked(true);
    duration.set_quarter_length(1.25).unwrap();
    assert!(duration.tuplets().is_empty());
    assert_eq!(
        duration.components(),
        [(DurationType::Quarter, 0), (DurationType::Sixteenth, 0)]
    );
}

#[test]
fn deeply_nested_tuplet_ratios_stay_close_to_the_exact_product() {
    let mut duration = Duration::quarter();
    duration.set_tuplets(vec![Tuplet::ratio(3, 2); 20]);
    let expected = (2.0_f64 / 3.0).powi(20);
    assert!((duration.quarter_length() - expected).abs() < 1e-7);
    assert_eq!(duration.tuplets().len(), 20);
}
