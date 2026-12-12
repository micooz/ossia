use super::*;

impl Accidental {
    pub(crate) fn display_status(&self) -> Option<bool> {
        self.display_status
    }
}

#[test]
fn quarter_tone_accidentals_accept_musicxml_names_unicode_and_semitone_values() {
    for (name, glyph, number, expected) in [
        ("quarter-sharp", "𝄲", "0.5", 0.5),
        ("quarter-flat", "𝄳", "-0.5", -0.5),
        ("three-quarters-sharp", "♯𝄲", "1.5", 1.5),
        ("three-quarters-flat", "♭𝄳", "-1.5", -1.5),
    ] {
        for spelling in [name, glyph, number] {
            assert_eq!(
                Accidental::new(spelling).unwrap().alter(),
                expected,
                "{spelling}"
            );
        }
    }
}

#[test]
fn double_flat_spellings_have_the_same_modifier_and_pitch_shift() {
    for written in ["double-flat", "bb", "𝄫", "eses"] {
        let accidental = Accidental::new(written).unwrap();
        assert_eq!(accidental.name(), "double-flat");
        assert_eq!(accidental.modifier(), "bb");
        assert_eq!(accidental.alter(), -2.0);
        assert_eq!(accidental.display_style(), "normal");
    }
}

#[test]
fn nonstandard_musicxml_accidentals_preserve_the_name_or_numeric_alteration() {
    assert!(Accidental::new("Sharp-Up").is_err());
    let mut accidental = Accidental::natural();
    accidental
        .set_allowing_non_standard_value("Sharp-Up")
        .unwrap();
    assert_eq!(accidental.name(), "sharp-up");
    assert_eq!(accidental.alter(), 0.0);
    accidental.set_allowing_non_standard_value(0.75).unwrap();
    assert_eq!(accidental.alter(), 0.75);
    assert_eq!(accidental.name(), "sharp-up");
    assert!(accidental.set_display_style("box").is_err());
    assert_eq!(accidental.display_style(), "normal");
}
