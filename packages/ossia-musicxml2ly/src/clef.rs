//! Clefs used for MusicXML staff positions and LilyPond output.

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

impl ClefKind {
    /// Also accept the long names recognized by the importer, with or
    /// without their trailing "Clef".
    fn from_name(lower: &str) -> Option<Self> {
        match lower.strip_suffix("clef").unwrap_or(lower) {
            "" => Some(Self::Clef),
            "no" => Some(Self::NoClef),
            "percussion" => Some(Self::PercussionClef),
            "pitch" => Some(Self::PitchClef),
            "c" => Some(Self::CClef),
            "f" => Some(Self::FClef),
            "g" => Some(Self::GClef),
            "jianpu" => Some(Self::JianpuClef),
            "tab" => Some(Self::TabClef),
            "alto" => Some(Self::AltoClef),
            "bass8va" => Some(Self::Bass8vaClef),
            "bass8vb" => Some(Self::Bass8vbClef),
            "bass" => Some(Self::BassClef),
            "cbaritone" => Some(Self::CBaritoneClef),
            "fbaritone" => Some(Self::FBaritoneClef),
            "frenchviolin" => Some(Self::FrenchViolinClef),
            "gsoprano" => Some(Self::GSopranoClef),
            "mezzosoprano" => Some(Self::MezzoSopranoClef),
            "soprano" => Some(Self::SopranoClef),
            "subbass" => Some(Self::SubBassClef),
            "tenor" => Some(Self::TenorClef),
            "treble" => Some(Self::TrebleClef),
            "treble8va" => Some(Self::Treble8vaClef),
            "treble8vb" => Some(Self::Treble8vbClef),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clef {
    kind: ClefKind,
    lowest_line: Option<IntegerType>,
}

impl Clef {
    fn of_kind(kind: ClefKind) -> Self {
        use ClefKind::*;
        let lowest_line = match kind {
            ClefKind::Clef | NoClef | JianpuClef => None,
            Bass8vbClef => Some(12),
            SubBassClef => Some(17),
            BassClef => Some(19),
            CBaritoneClef | FBaritoneClef => Some(21),
            TenorClef => Some(23),
            AltoClef => Some(25),
            Bass8vaClef => Some(26),
            MezzoSopranoClef => Some(27),
            SopranoClef | GSopranoClef => Some(29),
            Treble8vbClef => Some(24),
            FrenchViolinClef => Some(33),
            Treble8vaClef => Some(38),
            TrebleClef | PercussionClef | TabClef | PitchClef | CClef | FClef | GClef => Some(31),
        };
        Self { kind, lowest_line }
    }

    pub fn kind(&self) -> ClefKind {
        self.kind
    }

    pub fn places_pitches(&self) -> bool {
        self.lowest_line.is_some() && self.kind != ClefKind::PercussionClef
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
                return ClefKind::from_name(&lower)
                    .map(Self::of_kind)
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
        let kind = named.unwrap_or(match sign {
            'G' => ClefKind::GClef,
            'F' => ClefKind::FClef,
            'C' => ClefKind::CClef,
            _ => ClefKind::PitchClef,
        });
        let mut clef = Self::of_kind(kind);
        if let Some(lowest) = &mut clef.lowest_line {
            *lowest = lowest.saturating_add(octave_shift.saturating_mul(7));
        }
        Ok(clef)
    }
}

#[cfg(test)]
#[path = "../tests/clef.rs"]
mod tests;
