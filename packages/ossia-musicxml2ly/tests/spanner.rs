use super::*;

#[test]
fn remapping_keeps_missing_endpoints_unplaced_instead_of_shortening_a_slur() {
    let mut slur = Spanner::new(SpannerKind::Slur, vec![0, 1, 2]);
    slur.move_places(&[None, Some(5), Some(6)]);
    assert_eq!(slur.spanned(), [None, Some(5), Some(6)]);
}

#[test]
fn octave_shift_names_select_direction_and_number_of_octaves() {
    for (name, semitones) in [
        ("8va", 12.0),
        ("8vb", -12.0),
        ("15ma", 24.0),
        ("15mb", -24.0),
        ("22da", 36.0),
        ("22db", -36.0),
    ] {
        let shift = OctaveShift::from_name(name, true).unwrap();
        assert_eq!(shift.up, semitones > 0.0);
        assert_eq!(
            shift.size,
            match semitones as i32 {
                12 | -12 => 8,
                24 | -24 => 15,
                _ => 22,
            }
        );
    }
    assert!(OctaveShift::from_name("9va", true).is_err());
}

#[test]
fn line_end_ticks_distinguish_both_directions_from_an_open_end() {
    assert_eq!(LineEnd::from_name("Both").unwrap(), LineEnd::Both);
    assert_eq!(LineEnd::from_name("none").unwrap(), LineEnd::None);
    assert!(LineEnd::from_name("left").is_err());
}
