use super::*;

#[test]
fn octave_shift_sizes_select_direction_and_number_of_octaves() {
    for (size, octaves) in [(8, 1), (15, 2), (22, 3)] {
        for (side, expected) in [(Placement::Above, octaves), (Placement::Below, -octaves)] {
            let shift = OctaveShift::from_size(size, side).unwrap();
            assert_eq!(shift.octaves(), expected);
        }
    }
    assert!(OctaveShift::from_size(9, Placement::Above).is_none());
}

#[test]
fn line_end_ticks_distinguish_both_directions_from_an_open_end() {
    assert_eq!(LineEnd::from_name("Both").unwrap(), LineEnd::Both);
    assert_eq!(LineEnd::from_name("none").unwrap(), LineEnd::None);
    assert!(LineEnd::from_name("left").is_err());
}
