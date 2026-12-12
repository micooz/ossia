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
