use super::*;

#[test]
fn equal_semitones_keep_distinct_diatonic_spellings() {
    let c = Pitch::from_name("C4").unwrap();
    for (name, spelling) in [("A4", "F#4"), ("d5", "Gb4")] {
        let interval = Interval::from_name(name).unwrap();
        assert_eq!(interval.semitones(), 6.0);
        let end = interval.transpose_pitch(&c).unwrap();
        assert_eq!(end.name_with_octave(), spelling);
    }
}

#[test]
fn directed_compound_intervals_cross_octaves() {
    for (start, name, semitones, end) in [
        ("C5", "M-9", -14.0, "Bb3"),
        ("B3", "m10", 15.0, "D5"),
        ("F#4", "P-12", -19.0, "B2"),
    ] {
        let source = Pitch::from_name(start).unwrap();
        let interval = Interval::from_name(name).unwrap();
        let moved = interval.transpose_pitch(&source).unwrap();
        assert_eq!(moved.name_with_octave(), end, "{name}");
        assert_eq!(interval.semitones(), semitones);
    }
}

#[test]
fn a_diminished_second_changes_the_written_step_but_not_the_sounding_pitch() {
    let start = Pitch::from_name("B#3").unwrap();
    let interval = Interval::from_name("d2").unwrap();
    let end = interval.transpose_pitch(&start).unwrap();
    assert_eq!(end.name_with_octave(), "C4");
    assert_eq!(end.ps(), start.ps());
    assert_eq!(interval.semitones(), 0.0);
}

#[test]
fn octaveless_transposition_preserves_double_sharps_without_assigning_a_register() {
    let interval = Interval::from_name("M3").unwrap();
    let moved = interval
        .transpose_pitch(&Pitch::from_name("D#").unwrap())
        .unwrap();
    assert_eq!(moved.name(), "F##");
    assert_eq!(moved.octave(), None);
}

#[test]
fn octave_transposition_preserves_cautionary_display_but_a_second_recomputes_it() {
    let mut source = Pitch::from_name("F#4").unwrap();
    let sharp = source.written_accidental_mut().unwrap();
    sharp.set_display_style("parentheses").unwrap();
    sharp.set_display_status(Some(true));
    for (interval, spelling, status) in [("P8", "F#5", Some(true)), ("M2", "G#4", None)] {
        let moved = Interval::from_name(interval)
            .unwrap()
            .transpose_pitch(&source)
            .unwrap();
        assert_eq!(moved.name_with_octave(), spelling);
        let accidental = moved.written_accidental().unwrap();
        assert_eq!(accidental.display_style(), "parentheses");
        assert_eq!(accidental.display_status(), status);
    }
}

#[test]
fn incompatible_qualities_report_the_interval_family() {
    for (name, quality, family) in [
        ("P3", "PERFECT", "Major"),
        ("M5", "MAJOR", "Perfect"),
        ("m4", "MINOR", "Perfect"),
    ] {
        let Err(Error::Interval(message)) = Interval::from_name(name) else {
            panic!("expected incompatible quality for {name}");
        };
        assert_eq!(
            message,
            format!("<Specifier.{quality}> cannot be compared to {family}")
        );
    }
}

#[test]
fn chromatic_transposition_keeps_an_unspecified_octave_across_c() {
    let source = Pitch::from_name("B").unwrap();
    let moved = Interval::from_semitones(1)
        .unwrap()
        .transpose_pitch(&source)
        .unwrap();
    assert_eq!(moved.name_with_octave(), "C");
    assert_eq!(moved.octave(), None);
}
