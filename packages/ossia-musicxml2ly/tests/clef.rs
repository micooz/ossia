use super::*;

#[test]
fn octave_clefs_shift_the_staff_by_seven_diatonic_steps() {
    for (name, shift, kind) in [
        ("G2", 1, ClefKind::Treble8vaClef),
        ("F4", -1, ClefKind::Bass8vbClef),
        ("G2", -1, ClefKind::Treble8vbClef),
        ("F4", 1, ClefKind::Bass8vaClef),
    ] {
        let base = Clef::from_string(name, 0).unwrap();
        let moved = Clef::from_string(name, shift).unwrap();
        assert_eq!(moved.kind(), kind);
        assert_eq!(
            moved.lowest_line().unwrap(),
            base.lowest_line().unwrap() + 7 * shift
        );
    }
}

#[test]
fn clef_line_selects_the_written_clef_and_rejects_out_of_staff_positions() {
    for (name, kind) in [
        ("G1", ClefKind::FrenchViolinClef),
        ("C1", ClefKind::SopranoClef),
        ("C2", ClefKind::MezzoSopranoClef),
        ("C3", ClefKind::AltoClef),
        ("C4", ClefKind::TenorClef),
        ("C5", ClefKind::CBaritoneClef),
        ("F3", ClefKind::FBaritoneClef),
    ] {
        assert_eq!(Clef::from_string(name, 0).unwrap().kind(), kind);
    }
    for invalid in ["", "G0", "F6", "CZ"] {
        assert!(
            matches!(Clef::from_string(invalid, 0), Err(Error::Clef(_))),
            "{invalid}"
        );
    }
}

#[test]
fn uncommon_lines_keep_their_diatonic_positions_and_octave_shifts() {
    for (name, shift, lowest) in [
        ("G", 0, 31),
        ("F", 0, 19),
        ("G3", 0, 29),
        ("F5", 0, 17),
        ("C2", 2, 41),
        ("G4", -1, 24),
        ("F2", 1, 38),
        ("c", 0, 25),
        ("BassClef", 0, 19),
        ("treble", 0, 31),
    ] {
        let clef = Clef::from_string(name, shift).unwrap();
        assert_eq!(clef.lowest_line(), Some(lowest), "{name}");
        assert!(clef.places_pitches());
    }
    for name in ["unknown", "X", "G22"] {
        assert!(matches!(Clef::from_string(name, 0), Err(Error::Clef(_))));
    }
}

#[test]
fn nonstandard_clefs_distinguish_a_staff_position_from_a_pitch_reference() {
    for (name, lowest, pitched) in [
        ("percussion", Some(31), false),
        ("tab", Some(31), true),
        ("none", None, false),
        ("Jianpu", None, false),
        ("X3", Some(31), true),
    ] {
        let clef = Clef::from_string(name, 0).unwrap();
        assert_eq!(
            (clef.lowest_line(), clef.places_pitches()),
            (lowest, pitched),
            "{name}"
        );
    }
}
