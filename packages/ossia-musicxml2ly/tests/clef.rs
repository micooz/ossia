use super::*;

#[test]
fn octave_clefs_shift_the_staff_by_seven_diatonic_steps() {
    for (name, shift, kind) in [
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
fn clef_line_selects_the_c_clef_and_rejects_out_of_staff_positions() {
    assert_eq!(
        Clef::from_string("C3", 0).unwrap().kind(),
        ClefKind::AltoClef
    );
    assert_eq!(
        Clef::from_string("C4", 0).unwrap().kind(),
        ClefKind::TenorClef
    );
    for invalid in ["", "G0", "F6", "CZ"] {
        assert!(
            matches!(Clef::from_string(invalid, 0), Err(Error::Clef(_))),
            "{invalid}"
        );
    }
}

impl Clef {
    pub(crate) fn sign(&self) -> Option<&str> {
        self.sign.as_deref()
    }
}
