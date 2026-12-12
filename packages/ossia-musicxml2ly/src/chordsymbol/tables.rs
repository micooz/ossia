//! MusicXML chord names, figure abbreviations and intervals above the root.

pub(super) struct ChordType {
    pub abbreviation: &'static str,
    pub intervals: &'static [&'static str],
}

pub(crate) fn resolve_kind_alias(kind: &str) -> &str {
    match kind {
        "dominant" => "dominant-seventh",
        "major-minor" => "minor-major-seventh",
        "half-diminished" => "half-diminished-seventh",
        _ => kind,
    }
}

/// Keep the interval order used to assign chord degrees to inversion pitches.
pub(super) fn chord_type_named(kind: &str) -> Option<ChordType> {
    let (abbreviation, intervals): (_, &'static [&'static str]) = match kind {
        "major" => ("", &["P1", "M3", "P5"]),
        "minor" => ("m", &["P1", "m3", "P5"]),
        "augmented" => ("+", &["P1", "M3", "A5"]),
        "diminished" => ("dim", &["P1", "m3", "d5"]),
        "dominant-seventh" => ("7", &["P1", "M3", "P5", "m7"]),
        "major-seventh" => ("maj7", &["P1", "M3", "P5", "M7"]),
        "minor-major-seventh" => ("mM7", &["P1", "m3", "P5", "M7"]),
        "minor-seventh" => ("m7", &["P1", "m3", "P5", "m7"]),
        "augmented-major-seventh" => ("+M7", &["P1", "M3", "A5", "M7"]),
        "augmented-seventh" => ("7+", &["P1", "M3", "A5", "m7"]),
        "half-diminished-seventh" => ("ø7", &["P1", "m3", "d5", "m7"]),
        "diminished-seventh" => ("o7", &["P1", "m3", "d5", "d7"]),
        "seventh-flat-five" => ("dom7dim5", &["P1", "M3", "d5", "m7"]),
        "major-sixth" => ("6", &["P1", "M3", "P5", "M6"]),
        "minor-sixth" => ("m6", &["P1", "m3", "P5", "M6"]),
        "major-ninth" => ("M9", &["P1", "M3", "P5", "M7", "M9"]),
        "dominant-ninth" => ("9", &["P1", "M3", "P5", "m7", "M9"]),
        "minor-major-ninth" => ("mM9", &["P1", "m3", "P5", "M7", "M9"]),
        "minor-ninth" => ("m9", &["P1", "m3", "P5", "m7", "M9"]),
        "augmented-major-ninth" => ("+M9", &["P1", "M3", "A5", "M7", "M9"]),
        "augmented-dominant-ninth" => ("9#5", &["P1", "M3", "A5", "m7", "M9"]),
        "half-diminished-ninth" => ("ø9", &["P1", "m3", "d5", "m7", "M9"]),
        "half-diminished-minor-ninth" => ("øb9", &["P1", "m3", "d5", "m7", "m9"]),
        "diminished-ninth" => ("o9", &["P1", "m3", "d5", "d7", "M9"]),
        "diminished-minor-ninth" => ("ob9", &["P1", "m3", "d5", "d7", "m9"]),
        "dominant-11th" => ("11", &["P1", "M3", "P5", "m7", "M9", "P11"]),
        "major-11th" => ("M11", &["P1", "M3", "P5", "M7", "M9", "P11"]),
        "minor-major-11th" => ("mM11", &["P1", "m3", "P5", "M7", "M9", "P11"]),
        "minor-11th" => ("m11", &["P1", "m3", "P5", "m7", "M9", "P11"]),
        "augmented-major-11th" => ("+M11", &["P1", "M3", "A5", "M7", "M9", "P11"]),
        "augmented-11th" => ("+11", &["P1", "M3", "A5", "m7", "M9", "P11"]),
        "half-diminished-11th" => ("ø11", &["P1", "m3", "d5", "m7", "M9", "P11"]),
        "diminished-11th" => ("o11", &["P1", "m3", "d5", "d7", "M9", "P11"]),
        "major-13th" => ("M13", &["P1", "M3", "P5", "M7", "M9", "P11", "M13"]),
        "dominant-13th" => ("13", &["P1", "M3", "P5", "m7", "M9", "P11", "M13"]),
        "minor-major-13th" => ("mM13", &["P1", "m3", "P5", "M7", "M9", "P11", "M13"]),
        "minor-13th" => ("m13", &["P1", "m3", "P5", "m7", "M9", "P11", "M13"]),
        "augmented-major-13th" => ("+M13", &["P1", "M3", "A5", "M7", "M9", "P11", "M13"]),
        "augmented-dominant-13th" => ("+13", &["P1", "M3", "A5", "m7", "M9", "P11", "M13"]),
        "half-diminished-13th" => ("ø13", &["P1", "m3", "d5", "m7", "M9", "P11", "M13"]),
        "suspended-second" => ("sus2", &["P1", "M2", "P5"]),
        "suspended-fourth" => ("sus", &["P1", "P4", "P5"]),
        "suspended-fourth-seventh" => ("7sus", &["P1", "P4", "P5", "m7"]),
        "Neapolitan" => ("N6", &["P1", "m2", "M3", "d5"]),
        "Italian" => ("It+6", &["P1", "A4", "m6"]),
        "French" => ("Fr+6", &["P1", "M2", "A4", "m6"]),
        "German" => ("Gr+6", &["P1", "m3", "A4", "m6"]),
        "pedal" => ("pedal", &["P1"]),
        "power" => ("power", &["P1", "P5"]),
        "Tristan" => ("tristan", &["P1", "A4", "A6", "A9"]),
        _ => return None,
    };
    Some(ChordType {
        abbreviation,
        intervals,
    })
}
