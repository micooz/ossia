//! Measure barlines, repeat directions and numbered endings.

use crate::error::{Error, Result};

/// How a barline is drawn: music21's `bar.barTypeList`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BarlineType {
    /// A single thin line.
    #[default]
    Regular,
    /// A dotted line.
    Dotted,
    /// A dashed line.
    Dashed,
    /// A single thick line.
    Heavy,
    /// Two thin lines.
    Double,
    /// A thin line and a thick one, which ends a piece.
    Final,
    /// A thick line and a thin one.
    HeavyLight,
    /// Two thick lines.
    HeavyHeavy,
    /// A short stroke through the top line.
    Tick,
    /// A line through the middle of the staff only.
    Short,
    /// No line at all.
    None,
}

impl BarlineType {
    /// Every type, in music21's order.
    pub const ALL: [BarlineType; 11] = [
        Self::Regular,
        Self::Dotted,
        Self::Dashed,
        Self::Heavy,
        Self::Double,
        Self::Final,
        Self::HeavyLight,
        Self::HeavyHeavy,
        Self::Tick,
        Self::Short,
        Self::None,
    ];

    /// music21's name for the type.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Dotted => "dotted",
            Self::Dashed => "dashed",
            Self::Heavy => "heavy",
            Self::Double => "double",
            Self::Final => "final",
            Self::HeavyLight => "heavy-light",
            Self::HeavyHeavy => "heavy-heavy",
            Self::Tick => "tick",
            Self::Short => "short",
            Self::None => "none",
        }
    }

    /// Reads a type by music21's name or by the MusicXML name music21
    /// allows for two of them: music21's `standardizeBarType`.
    pub fn from_name(name: &str) -> Result<Self> {
        let name = name.to_lowercase();
        let name = match name.as_str() {
            "light-light" => "double",
            "light-heavy" => "final",
            other => other,
        };
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.as_str() == name)
            .ok_or_else(|| Error::Value(format!("cannot process style: {name}")))
    }
}

/// Which way a repeat sign sends the music.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RepeatDirection {
    /// The passage to repeat starts here.
    Start,
    /// The passage to repeat ends here, and goes back.
    End,
}

/// A barline: music21's `bar.Barline`, or its `bar.Repeat` where it is a
/// repeat sign.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[must_use]
pub struct Barline {
    bar_type: BarlineType,
    repeat: Option<(RepeatDirection, Option<u32>)>,
}

impl Barline {
    /// A repeat sign, drawn as music21 draws one: `heavy-light` where a
    /// repeat starts and `final` where it ends. `times` is how many times the
    /// passage is played, where the score says.
    pub fn repeat(direction: RepeatDirection, times: Option<u32>) -> Self {
        Self {
            bar_type: match direction {
                RepeatDirection::Start => BarlineType::HeavyLight,
                RepeatDirection::End => BarlineType::Final,
            },
            repeat: Some((direction, times)),
        }
    }

    /// How the barline is drawn.
    pub fn bar_type(&self) -> BarlineType {
        self.bar_type
    }

    /// Changes how the barline is drawn.
    pub fn set_bar_type(&mut self, bar_type: BarlineType) {
        self.bar_type = bar_type;
    }

    /// Which way the music repeats, where this is a repeat sign.
    pub fn repeat_direction(&self) -> Option<RepeatDirection> {
        self.repeat.map(|(direction, _)| direction)
    }

    /// How many times the passage is played, where a repeat sign says.
    pub fn repeat_times(&self) -> Option<u32> {
        self.repeat.and_then(|(_, times)| times)
    }
}

/// Where a measure stands in an alternative ending: music21's
/// `RepeatBracket`, the bracket drawn over the measures played the first
/// time through, or the second.
///
/// music21 keeps the bracket as a spanner over the measures; a measure here
/// says which ending it is in and whether the bracket opens or closes on it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub struct Ending {
    numbers: Vec<u32>,
    starts: bool,
    stops: bool,
}

impl Ending {
    /// An ending played the times numbered, opening on this measure where
    /// `starts` and closing on it where `stops`. Nought as the only number
    /// is an ending that gives none.
    pub fn new(numbers: Vec<u32>, starts: bool, stops: bool) -> Self {
        Self {
            numbers,
            starts,
            stops,
        }
    }

    /// The times through the ending is played: music21's `numberRange`.
    pub fn numbers(&self) -> &[u32] {
        &self.numbers
    }

    /// Whether the bracket opens on this measure.
    pub fn starts(&self) -> bool {
        self.starts
    }

    /// Whether the bracket closes on this measure.
    pub fn stops(&self) -> bool {
        self.stops
    }

    /// The times an ending is numbered for, read from text as music21's
    /// `RepeatBracket.number` reads it: `1-3` a range, `1, 3` a list,
    /// empty the ending that gives none (`[0]`).
    pub fn numbers_from_text(text: &str) -> Result<Vec<u32>> {
        let refused = || {
            Error::Value(format!(
                "number for RepeatBracket must be a number, not {text:?}"
            ))
        };
        let number = |piece: &str| piece.trim().parse::<u32>().map_err(|_| refused());
        if text.is_empty() {
            return Ok(vec![0]);
        }
        if let Some((low, high)) = text.split_once('-') {
            return Ok((number(low)?..=number(high)?).collect());
        }
        if text.contains(',') {
            return text.split(',').map(number).collect();
        }
        if !text.chars().all(|c| c.is_ascii_digit()) {
            return Err(refused());
        }
        Ok(vec![number(text)?])
    }
}

#[cfg(test)]
#[path = "../tests/bar.rs"]
mod tests;
