use super::*;

#[test]
fn fractional_pitches_split_the_written_accidental_from_residual_cents() {
    for (number, name, cents) in [
        (60.25, "C4", Some(25.0)),
        (60.5, "C~4", None),
        (60.75, "C#4", Some(-25.0)),
        (61.75, "D4", Some(-25.0)),
        (64.75, "F4", Some(-25.0)),
        (71.75, "C5", Some(-25.0)),
    ] {
        let pitch = Pitch::from_number(number).unwrap();
        assert_eq!(pitch.name_with_octave(), name);
        assert_eq!(pitch.microtone().map(Microtone::cents), cents);
        assert_eq!(pitch.ps(), number);
    }
}

#[test]
fn invalid_pitch_names_and_nonfinite_numbers_are_rejected() {
    for name in ["", "4C", "C999999999999999999999", "C?4"] {
        assert!(Pitch::from_name(name).is_err(), "{name}");
    }
    for number in [FloatType::NAN, FloatType::INFINITY, FloatType::NEG_INFINITY] {
        assert!(matches!(Pitch::from_number(number), Err(Error::Pitch(_))));
    }
}
