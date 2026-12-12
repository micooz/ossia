//! Clefs: music21's `clef` module.
//!
//! A clef says which line of the staff a note is written on. music21 has a
//! class for each clef it knows, and each differs from the others only in
//! its sign, the line the sign sits on, how many octaves it transposes and
//! the note on its lowest line, so here a [`Clef`] is those values and a
//! [`ClefKind`] names the class they started as.

use crate::defaults::IntegerType;
use crate::error::{Error, Result};

/// One of music21's clef classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClefKind {
    /// The base class, which says nothing.
    Clef,
    /// No clef at all.
    NoClef,
    /// A clef for unpitched percussion.
    PercussionClef,
    /// Any clef that places pitches.
    PitchClef,
    /// A C clef on no particular line.
    CClef,
    /// An F clef on no particular line.
    FClef,
    /// A G clef on no particular line.
    GClef,
    /// The clef of jianpu, numbered notation, which is no clef.
    JianpuClef,
    /// A tablature clef.
    TabClef,
    /// C clef on the third line.
    AltoClef,
    /// F clef on the fourth line, an octave up.
    Bass8vaClef,
    /// F clef on the fourth line, an octave down.
    Bass8vbClef,
    /// F clef on the fourth line.
    BassClef,
    /// C clef on the fifth line.
    CBaritoneClef,
    /// F clef on the third line.
    FBaritoneClef,
    /// G clef on the first line.
    FrenchViolinClef,
    /// G clef on the third line.
    GSopranoClef,
    /// C clef on the second line.
    MezzoSopranoClef,
    /// C clef on the first line.
    SopranoClef,
    /// F clef on the fifth line.
    SubBassClef,
    /// C clef on the fourth line.
    TenorClef,
    /// G clef on the second line.
    TrebleClef,
    /// G clef on the second line, an octave up.
    Treble8vaClef,
    /// G clef on the second line, an octave down.
    Treble8vbClef,
}

/// What a clef of one kind starts out as.
struct KindRow {
    kind: ClefKind,
    class: &'static str,
    /// Its ancestors up to `Clef`, nearest first.
    parents: &'static [&'static str],
    sign: Option<&'static str>,
    line: Option<u8>,
    octave_change: IntegerType,
    lowest_line: Option<IntegerType>,
}

// music21's defaults, class by class.
const KINDS: [KindRow; 24] = [
    KindRow {
        kind: ClefKind::Clef,
        class: "Clef",
        parents: &[],
        sign: None,
        line: None,
        octave_change: 0,
        lowest_line: None,
    },
    KindRow {
        kind: ClefKind::NoClef,
        class: "NoClef",
        parents: &["Clef"],
        sign: Some("none"),
        line: None,
        octave_change: 0,
        lowest_line: None,
    },
    KindRow {
        kind: ClefKind::PercussionClef,
        class: "PercussionClef",
        parents: &["Clef"],
        sign: Some("percussion"),
        line: None,
        octave_change: 0,
        lowest_line: Some(31),
    },
    KindRow {
        kind: ClefKind::PitchClef,
        class: "PitchClef",
        parents: &["Clef"],
        sign: None,
        line: None,
        octave_change: 0,
        lowest_line: Some(31),
    },
    KindRow {
        kind: ClefKind::CClef,
        class: "CClef",
        parents: &["PitchClef", "Clef"],
        sign: Some("C"),
        line: None,
        octave_change: 0,
        lowest_line: Some(31),
    },
    KindRow {
        kind: ClefKind::FClef,
        class: "FClef",
        parents: &["PitchClef", "Clef"],
        sign: Some("F"),
        line: None,
        octave_change: 0,
        lowest_line: Some(31),
    },
    KindRow {
        kind: ClefKind::GClef,
        class: "GClef",
        parents: &["PitchClef", "Clef"],
        sign: Some("G"),
        line: None,
        octave_change: 0,
        lowest_line: Some(31),
    },
    KindRow {
        kind: ClefKind::JianpuClef,
        class: "JianpuClef",
        parents: &["NoClef", "Clef"],
        sign: Some("jianpu"),
        line: None,
        octave_change: 0,
        lowest_line: None,
    },
    KindRow {
        kind: ClefKind::TabClef,
        class: "TabClef",
        parents: &["PitchClef", "Clef"],
        sign: Some("TAB"),
        line: Some(5),
        octave_change: 0,
        lowest_line: Some(31),
    },
    KindRow {
        kind: ClefKind::AltoClef,
        class: "AltoClef",
        parents: &["CClef", "PitchClef", "Clef"],
        sign: Some("C"),
        line: Some(3),
        octave_change: 0,
        lowest_line: Some(25),
    },
    KindRow {
        kind: ClefKind::Bass8vaClef,
        class: "Bass8vaClef",
        parents: &["FClef", "PitchClef", "Clef"],
        sign: Some("F"),
        line: Some(4),
        octave_change: 1,
        lowest_line: Some(26),
    },
    KindRow {
        kind: ClefKind::Bass8vbClef,
        class: "Bass8vbClef",
        parents: &["FClef", "PitchClef", "Clef"],
        sign: Some("F"),
        line: Some(4),
        octave_change: -1,
        lowest_line: Some(12),
    },
    KindRow {
        kind: ClefKind::BassClef,
        class: "BassClef",
        parents: &["FClef", "PitchClef", "Clef"],
        sign: Some("F"),
        line: Some(4),
        octave_change: 0,
        lowest_line: Some(19),
    },
    KindRow {
        kind: ClefKind::CBaritoneClef,
        class: "CBaritoneClef",
        parents: &["CClef", "PitchClef", "Clef"],
        sign: Some("C"),
        line: Some(5),
        octave_change: 0,
        lowest_line: Some(21),
    },
    KindRow {
        kind: ClefKind::FBaritoneClef,
        class: "FBaritoneClef",
        parents: &["FClef", "PitchClef", "Clef"],
        sign: Some("F"),
        line: Some(3),
        octave_change: 0,
        lowest_line: Some(21),
    },
    KindRow {
        kind: ClefKind::FrenchViolinClef,
        class: "FrenchViolinClef",
        parents: &["GClef", "PitchClef", "Clef"],
        sign: Some("G"),
        line: Some(1),
        octave_change: 0,
        lowest_line: Some(33),
    },
    KindRow {
        kind: ClefKind::GSopranoClef,
        class: "GSopranoClef",
        parents: &["GClef", "PitchClef", "Clef"],
        sign: Some("G"),
        line: Some(3),
        octave_change: 0,
        lowest_line: Some(29),
    },
    KindRow {
        kind: ClefKind::MezzoSopranoClef,
        class: "MezzoSopranoClef",
        parents: &["CClef", "PitchClef", "Clef"],
        sign: Some("C"),
        line: Some(2),
        octave_change: 0,
        lowest_line: Some(27),
    },
    KindRow {
        kind: ClefKind::SopranoClef,
        class: "SopranoClef",
        parents: &["CClef", "PitchClef", "Clef"],
        sign: Some("C"),
        line: Some(1),
        octave_change: 0,
        lowest_line: Some(29),
    },
    KindRow {
        kind: ClefKind::SubBassClef,
        class: "SubBassClef",
        parents: &["FClef", "PitchClef", "Clef"],
        sign: Some("F"),
        line: Some(5),
        octave_change: 0,
        lowest_line: Some(17),
    },
    KindRow {
        kind: ClefKind::TenorClef,
        class: "TenorClef",
        parents: &["CClef", "PitchClef", "Clef"],
        sign: Some("C"),
        line: Some(4),
        octave_change: 0,
        lowest_line: Some(23),
    },
    KindRow {
        kind: ClefKind::TrebleClef,
        class: "TrebleClef",
        parents: &["GClef", "PitchClef", "Clef"],
        sign: Some("G"),
        line: Some(2),
        octave_change: 0,
        lowest_line: Some(31),
    },
    KindRow {
        kind: ClefKind::Treble8vaClef,
        class: "Treble8vaClef",
        parents: &["GClef", "PitchClef", "Clef"],
        sign: Some("G"),
        line: Some(2),
        octave_change: 1,
        lowest_line: Some(38),
    },
    KindRow {
        kind: ClefKind::Treble8vbClef,
        class: "Treble8vbClef",
        parents: &["GClef", "PitchClef", "Clef"],
        sign: Some("G"),
        line: Some(2),
        octave_change: -1,
        lowest_line: Some(24),
    },
];

impl ClefKind {
    fn row(self) -> &'static KindRow {
        KINDS
            .iter()
            .find(|row| row.kind == self)
            .expect("every kind has a row")
    }

    /// music21's class name for the kind: `"TrebleClef"`.
    pub fn class_name(self) -> &'static str {
        self.row().class
    }

    /// The classes above this one, nearest first, up to `Clef`.
    pub fn parents(self) -> &'static [&'static str] {
        self.row().parents
    }
}

/// A clef: its sign, the line it sits on, the octaves it transposes and the
/// note written on its lowest line.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Clef {
    kind: ClefKind,
    sign: Option<String>,
    line: Option<u8>,
    octave_change: IntegerType,
    lowest_line: Option<IntegerType>,
    color: crate::display::Color,
}

impl Default for Clef {
    /// music21's bare `Clef`, which says nothing.
    fn default() -> Self {
        Self::of_kind(ClefKind::Clef)
    }
}

impl Clef {
    /// A clef as music21's class for `kind` starts out.
    pub fn of_kind(kind: ClefKind) -> Self {
        let row = kind.row();
        Self {
            kind,
            sign: row.sign.map(str::to_string),
            line: row.line,
            octave_change: row.octave_change,
            lowest_line: row.lowest_line,
            color: crate::display::Drawn(None),
        }
    }

    /// Sets the colour the clef is drawn in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.color.0 = color;
    }

    /// The kind of clef this started as.
    pub fn kind(&self) -> ClefKind {
        self.kind
    }

    /// Whether this is a clef of that music21 class or one below it:
    /// `is_a("GClef")` holds for a treble clef.
    pub fn is_a(&self, class: &str) -> bool {
        self.kind.class_name() == class || self.kind.parents().contains(&class)
    }

    /// Whether the clef places pitches, as every one below music21's
    /// `PitchClef` does.
    pub fn places_pitches(&self) -> bool {
        self.is_a("PitchClef")
    }

    /// Changes how many octaves the clef transposes. On a clef that places
    /// pitches this moves its lowest line by the octaves it changed by, as
    /// music21's does; setting the lowest line moves nothing.
    pub fn set_octave_change(&mut self, octave_change: IntegerType) {
        if self.places_pitches()
            && let Some(lowest) = &mut self.lowest_line
        {
            let moved = octave_change.saturating_sub(self.octave_change);
            *lowest = lowest.saturating_add(moved.saturating_mul(7));
        }
        self.octave_change = octave_change;
    }

    /// The diatonic note number of the note on the lowest line: music21's
    /// `lowestLine`.
    pub fn lowest_line(&self) -> Option<IntegerType> {
        self.lowest_line
    }

    /// The clef a string like `"G2"` or `"F4"` names: music21's
    /// `clefFromString`. `tab`, `percussion`, `none` and `jianpu` name those
    /// clefs, a sign alone takes its usual line, a longer string may be any
    /// clef's class name with or without `Clef`, and `octave_shift`
    /// transposes the result, giving the octave treble and bass clefs their
    /// own kinds. Case does not matter.
    ///
    /// # Errors
    ///
    /// A string that names no clef, or a line outside one to five.
    pub fn from_string(text: &str, octave_shift: IntegerType) -> Result<Self> {
        let written = text.trim();
        let lower = written.to_lowercase();
        match lower.as_str() {
            "tab" => return Ok(Self::of_kind(ClefKind::TabClef)),
            "percussion" => return Ok(Self::of_kind(ClefKind::PercussionClef)),
            "none" => return Ok(Self::of_kind(ClefKind::NoClef)),
            "jianpu" => return Ok(Self::of_kind(ClefKind::JianpuClef)),
            _ => {}
        }
        let mut characters = written.chars();
        let (sign, line) = match written.chars().count() {
            0 => {
                return Err(Error::Clef(
                    "Entry has clef info but no clef specified".to_string(),
                ));
            }
            1 => {
                let sign = characters.next().map(|sign| sign.to_ascii_uppercase());
                let line = match sign {
                    Some('G') => Some(2),
                    Some('F') => Some(4),
                    Some('C') => Some(3),
                    _ => None,
                };
                (sign, line)
            }
            2 => {
                let sign = characters.next().map(|sign| sign.to_ascii_uppercase());
                let line = characters
                    .next()
                    .and_then(|line| line.to_digit(10))
                    .and_then(|line| u8::try_from(line).ok());
                if line.is_none() {
                    return Err(Error::Clef(format!(
                        "cannot read {written} as clef str, should be G2, F4, etc."
                    )));
                }
                (sign, line)
            }
            _ => {
                return KINDS
                    .iter()
                    .find(|row| {
                        let class = row.class.to_lowercase();
                        class == lower || class == format!("{lower}clef")
                    })
                    .map(|row| Self::of_kind(row.kind))
                    .ok_or_else(|| Error::Clef(format!("Could not find clef {written}")));
            }
        };
        if octave_shift != 0 {
            let shifted = match (sign, line, octave_shift) {
                (Some('G'), Some(2), -1) => Some(ClefKind::Treble8vbClef),
                (Some('G'), Some(2), 1) => Some(ClefKind::Treble8vaClef),
                (Some('F'), Some(4), -1) => Some(ClefKind::Bass8vbClef),
                (Some('F'), Some(4), 1) => Some(ClefKind::Bass8vaClef),
                _ => None,
            };
            if let Some(kind) = shifted {
                return Ok(Self::of_kind(kind));
            }
        }
        let (Some(sign), Some(line)) = (sign, line) else {
            return Err(Error::Clef(format!(
                "cannot read {written} as clef str, should be G2, F4, etc."
            )));
        };
        if !(1..=5).contains(&line) {
            return Err(Error::Clef(format!(
                "line number (second character) must be 1-5; do not use this function for clefs on special staves such as '{written}'"
            )));
        }
        let named = match (sign, line) {
            ('G', 1) => Some(ClefKind::FrenchViolinClef),
            ('G', 2) => Some(ClefKind::TrebleClef),
            ('G', 3) => Some(ClefKind::GSopranoClef),
            ('C', 1) => Some(ClefKind::SopranoClef),
            ('C', 2) => Some(ClefKind::MezzoSopranoClef),
            ('C', 3) => Some(ClefKind::AltoClef),
            ('C', 4) => Some(ClefKind::TenorClef),
            ('C', 5) => Some(ClefKind::CBaritoneClef),
            ('F', 3) => Some(ClefKind::FBaritoneClef),
            ('F', 4) => Some(ClefKind::BassClef),
            ('F', 5) => Some(ClefKind::SubBassClef),
            _ => None,
        };
        let mut clef = match named {
            Some(kind) => Self::of_kind(kind),
            None => {
                let family = match sign {
                    'G' => ClefKind::GClef,
                    'F' => ClefKind::FClef,
                    'C' => ClefKind::CClef,
                    _ => ClefKind::PitchClef,
                };
                let mut clef = Self::of_kind(family);
                if family == ClefKind::PitchClef {
                    clef.sign = Some(sign.to_string());
                }
                clef.line = Some(line);
                clef
            }
        };
        if octave_shift != 0 {
            clef.set_octave_change(octave_shift);
        }
        Ok(clef)
    }
}

#[cfg(test)]
#[path = "../tests/clef.rs"]
mod tests;
