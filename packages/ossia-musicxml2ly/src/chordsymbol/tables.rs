//! music21's `harmony.CHORD_TYPES`: every kind of chord a lead-sheet symbol
//! names, with its notation over the root and the abbreviations it is
//! written with, and the intervals that notation stands for.

use crate::{
    defaults::IntegerType,
    error::{Error, Result},
};

/// A chord type from music21's `harmony.CHORD_TYPES` table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Music21ChordType {
    /// music21's kind name, such as `"dominant-seventh"`.
    pub kind: &'static str,
    /// Scale-degree notation, such as `"1,3,5,-7"`.
    pub notation: &'static str,
    /// music21's first abbreviation for this kind, such as `"7"`, which is
    /// the one it uses when writing a figure.
    pub abbreviation: &'static str,
}

pub(super) fn chord_type_named(kind: &str) -> Option<&'static Music21ChordType> {
    MUSIC21_CHORD_TYPES
        .iter()
        .find(|chord_type| chord_type.kind == kind)
}

/// The other names music21 takes for three of its kinds, as MusicXML writes
/// them: music21's `CHORD_ALIASES`.
pub const CHORD_KIND_ALIASES: [(&str, &str); 3] = [
    ("dominant", "dominant-seventh"),
    ("major-minor", "minor-major-seventh"),
    ("half-diminished", "half-diminished-seventh"),
];

/// The kind an alias stands for, or the kind itself where it is none.
pub fn resolve_kind_alias(kind: &str) -> &str {
    CHORD_KIND_ALIASES
        .iter()
        .find(|(alias, _)| *alias == kind)
        .map_or(kind, |(_, target)| target)
}

pub(super) const MUSIC21_CHORD_TYPES: &[Music21ChordType] = &[
    Music21ChordType {
        kind: "major",
        notation: "1,3,5",
        abbreviation: "",
    },
    Music21ChordType {
        kind: "minor",
        notation: "1,-3,5",
        abbreviation: "m",
    },
    Music21ChordType {
        kind: "augmented",
        notation: "1,3,#5",
        abbreviation: "+",
    },
    Music21ChordType {
        kind: "diminished",
        notation: "1,-3,-5",
        abbreviation: "dim",
    },
    Music21ChordType {
        kind: "dominant-seventh",
        notation: "1,3,5,-7",
        abbreviation: "7",
    },
    Music21ChordType {
        kind: "major-seventh",
        notation: "1,3,5,7",
        abbreviation: "maj7",
    },
    Music21ChordType {
        kind: "minor-major-seventh",
        notation: "1,-3,5,7",
        abbreviation: "mM7",
    },
    Music21ChordType {
        kind: "minor-seventh",
        notation: "1,-3,5,-7",
        abbreviation: "m7",
    },
    Music21ChordType {
        kind: "augmented-major-seventh",
        notation: "1,3,#5,7",
        abbreviation: "+M7",
    },
    Music21ChordType {
        kind: "augmented-seventh",
        notation: "1,3,#5,-7",
        abbreviation: "7+",
    },
    Music21ChordType {
        kind: "half-diminished-seventh",
        notation: "1,-3,-5,-7",
        abbreviation: "ø7",
    },
    Music21ChordType {
        kind: "diminished-seventh",
        notation: "1,-3,-5,--7",
        abbreviation: "o7",
    },
    Music21ChordType {
        kind: "seventh-flat-five",
        notation: "1,3,-5,-7",
        abbreviation: "dom7dim5",
    },
    Music21ChordType {
        kind: "major-sixth",
        notation: "1,3,5,6",
        abbreviation: "6",
    },
    Music21ChordType {
        kind: "minor-sixth",
        notation: "1,-3,5,6",
        abbreviation: "m6",
    },
    Music21ChordType {
        kind: "major-ninth",
        notation: "1,3,5,7,9",
        abbreviation: "M9",
    },
    Music21ChordType {
        kind: "dominant-ninth",
        notation: "1,3,5,-7,9",
        abbreviation: "9",
    },
    Music21ChordType {
        kind: "minor-major-ninth",
        notation: "1,-3,5,7,9",
        abbreviation: "mM9",
    },
    Music21ChordType {
        kind: "minor-ninth",
        notation: "1,-3,5,-7,9",
        abbreviation: "m9",
    },
    Music21ChordType {
        kind: "augmented-major-ninth",
        notation: "1,3,#5,7,9",
        abbreviation: "+M9",
    },
    Music21ChordType {
        kind: "augmented-dominant-ninth",
        notation: "1,3,#5,-7,9",
        abbreviation: "9#5",
    },
    Music21ChordType {
        kind: "half-diminished-ninth",
        notation: "1,-3,-5,-7,9",
        abbreviation: "ø9",
    },
    Music21ChordType {
        kind: "half-diminished-minor-ninth",
        notation: "1,-3,-5,-7,-9",
        abbreviation: "øb9",
    },
    Music21ChordType {
        kind: "diminished-ninth",
        notation: "1,-3,-5,--7,9",
        abbreviation: "o9",
    },
    Music21ChordType {
        kind: "diminished-minor-ninth",
        notation: "1,-3,-5,--7,-9",
        abbreviation: "ob9",
    },
    Music21ChordType {
        kind: "dominant-11th",
        notation: "1,3,5,-7,9,11",
        abbreviation: "11",
    },
    Music21ChordType {
        kind: "major-11th",
        notation: "1,3,5,7,9,11",
        abbreviation: "M11",
    },
    Music21ChordType {
        kind: "minor-major-11th",
        notation: "1,-3,5,7,9,11",
        abbreviation: "mM11",
    },
    Music21ChordType {
        kind: "minor-11th",
        notation: "1,-3,5,-7,9,11",
        abbreviation: "m11",
    },
    Music21ChordType {
        kind: "augmented-major-11th",
        notation: "1,3,#5,7,9,11",
        abbreviation: "+M11",
    },
    Music21ChordType {
        kind: "augmented-11th",
        notation: "1,3,#5,-7,9,11",
        abbreviation: "+11",
    },
    Music21ChordType {
        kind: "half-diminished-11th",
        notation: "1,-3,-5,-7,9,11",
        abbreviation: "ø11",
    },
    Music21ChordType {
        kind: "diminished-11th",
        notation: "1,-3,-5,--7,9,11",
        abbreviation: "o11",
    },
    Music21ChordType {
        kind: "major-13th",
        notation: "1,3,5,7,9,11,13",
        abbreviation: "M13",
    },
    Music21ChordType {
        kind: "dominant-13th",
        notation: "1,3,5,-7,9,11,13",
        abbreviation: "13",
    },
    Music21ChordType {
        kind: "minor-major-13th",
        notation: "1,-3,5,7,9,11,13",
        abbreviation: "mM13",
    },
    Music21ChordType {
        kind: "minor-13th",
        notation: "1,-3,5,-7,9,11,13",
        abbreviation: "m13",
    },
    Music21ChordType {
        kind: "augmented-major-13th",
        notation: "1,3,#5,7,9,11,13",
        abbreviation: "+M13",
    },
    Music21ChordType {
        kind: "augmented-dominant-13th",
        notation: "1,3,#5,-7,9,11,13",
        abbreviation: "+13",
    },
    Music21ChordType {
        kind: "half-diminished-13th",
        notation: "1,-3,-5,-7,9,11,13",
        abbreviation: "ø13",
    },
    Music21ChordType {
        kind: "suspended-second",
        notation: "1,2,5",
        abbreviation: "sus2",
    },
    Music21ChordType {
        kind: "suspended-fourth",
        notation: "1,4,5",
        abbreviation: "sus",
    },
    Music21ChordType {
        kind: "suspended-fourth-seventh",
        notation: "1,4,5,-7",
        abbreviation: "7sus",
    },
    Music21ChordType {
        kind: "Neapolitan",
        notation: "1,-2,3,-5",
        abbreviation: "N6",
    },
    Music21ChordType {
        kind: "Italian",
        notation: "1,#4,-6",
        abbreviation: "It+6",
    },
    Music21ChordType {
        kind: "French",
        notation: "1,2,#4,-6",
        abbreviation: "Fr+6",
    },
    Music21ChordType {
        kind: "German",
        notation: "1,-3,#4,-6",
        abbreviation: "Gr+6",
    },
    Music21ChordType {
        kind: "pedal",
        notation: "1",
        abbreviation: "pedal",
    },
    Music21ChordType {
        kind: "power",
        notation: "1,5",
        abbreviation: "power",
    },
    Music21ChordType {
        kind: "Tristan",
        notation: "1,#4,#6,#9",
        abbreviation: "tristan",
    },
];

/// The interval above the root each degree of a kind's notation stands for,
/// `1,3,#5,-7` being `P1`, `M3`, `a5` and `m7`: the major-scale interval of
/// the degree, raised or lowered by each `#` or `-` written against it.
pub(super) fn notation_intervals(notation: &str) -> Result<Vec<String>> {
    notation
        .split(',')
        .map(|token| {
            let degree: u8 = token
                .trim_matches(['#', '-'])
                .parse()
                .map_err(|_| Error::Chord(format!("{token} is not a chord degree")))?;
            let alter = token.matches('#').count() as IntegerType
                - token.matches('-').count() as IntegerType;
            let perfect = matches!(degree % 7, 1 | 4 | 5);
            let quality = match (perfect, alter) {
                (true, 0) => "P".to_string(),
                (false, 0) => "M".to_string(),
                (_, raised) if raised > 0 => "a".repeat(raised as usize),
                (true, lowered) => "d".repeat(lowered.unsigned_abs() as usize),
                (false, -1) => "m".to_string(),
                (false, lowered) => "d".repeat((lowered.unsigned_abs() - 1) as usize),
            };
            Ok(format!("{quality}{degree}"))
        })
        .collect()
}
