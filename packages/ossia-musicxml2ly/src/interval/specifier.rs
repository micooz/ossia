//! The quality of an interval: music21's `interval.Specifier`.

use crate::{
    defaults::IntegerType,
    error::{Error, Result},
};

/// An interval quality, numbered as music21 numbers its `Specifier` enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub enum Specifier {
    /// `P`
    Perfect = 1,
    /// `M`
    Major = 2,
    /// `m`
    Minor = 3,
    /// `A`
    Augmented = 4,
    /// `d`
    Diminished = 5,
    /// `AA`
    DoubleAugmented = 6,
    /// `dd`
    DoubleDiminished = 7,
    /// `AAA`
    TripleAugmented = 8,
    /// `ddd`
    TripleDiminished = 9,
    /// `AAAA`
    QuadrupleAugmented = 10,
    /// `dddd`
    QuadrupleDiminished = 11,
}

impl Specifier {
    /// Every specifier, in music21's numbering order.
    pub const ALL: [Specifier; 11] = [
        Specifier::Perfect,
        Specifier::Major,
        Specifier::Minor,
        Specifier::Augmented,
        Specifier::Diminished,
        Specifier::DoubleAugmented,
        Specifier::DoubleDiminished,
        Specifier::TripleAugmented,
        Specifier::TripleDiminished,
        Specifier::QuadrupleAugmented,
        Specifier::QuadrupleDiminished,
    ];

    /// Major and minor are case sensitive. Other interval qualities
    /// accept either case in the notation tables.
    pub fn from_name(name: &str) -> Result<Self> {
        match name {
            "M" => return Ok(Specifier::Major),
            "m" => return Ok(Specifier::Minor),
            _ => {}
        }
        Self::ALL
            .into_iter()
            .find(|specifier| specifier.prefix().eq_ignore_ascii_case(name))
            .ok_or_else(|| Error::Interval(format!("Cannot find a match for value: '{name}'")))
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Specifier::Perfect => "P",
            Specifier::Major => "M",
            Specifier::Minor => "m",
            Specifier::Augmented => "A",
            Specifier::Diminished => "d",
            Specifier::DoubleAugmented => "AA",
            Specifier::DoubleDiminished => "dd",
            Specifier::TripleAugmented => "AAA",
            Specifier::TripleDiminished => "ddd",
            Specifier::QuadrupleAugmented => "AAAA",
            Specifier::QuadrupleDiminished => "dddd",
        }
    }

    /// How many semitones above perfect the specifier lies. Major and minor
    /// cannot be compared to perfect and are an error, as in music21.
    pub fn semitones_above_perfect(&self) -> Result<IntegerType> {
        match self {
            Specifier::Perfect => Ok(0),
            Specifier::Augmented => Ok(1),
            Specifier::DoubleAugmented => Ok(2),
            Specifier::TripleAugmented => Ok(3),
            Specifier::QuadrupleAugmented => Ok(4),
            Specifier::Diminished => Ok(-1),
            Specifier::DoubleDiminished => Ok(-2),
            Specifier::TripleDiminished => Ok(-3),
            Specifier::QuadrupleDiminished => Ok(-4),
            Specifier::Major => Err(Error::Interval(
                "<Specifier.MAJOR> cannot be compared to Perfect".into(),
            )),
            Specifier::Minor => Err(Error::Interval(
                "<Specifier.MINOR> cannot be compared to Perfect".into(),
            )),
        }
    }

    /// How many semitones above major the specifier lies. Perfect cannot be
    /// compared to major and is an error, as in music21.
    pub fn semitones_above_major(&self) -> Result<IntegerType> {
        match self {
            Specifier::Major => Ok(0),
            Specifier::Minor => Ok(-1),
            Specifier::Augmented => Ok(1),
            Specifier::DoubleAugmented => Ok(2),
            Specifier::TripleAugmented => Ok(3),
            Specifier::QuadrupleAugmented => Ok(4),
            Specifier::Diminished => Ok(-2),
            Specifier::DoubleDiminished => Ok(-3),
            Specifier::TripleDiminished => Ok(-4),
            Specifier::QuadrupleDiminished => Ok(-5),
            Specifier::Perfect => Err(Error::Interval(
                "<Specifier.PERFECT> cannot be compared to Major".into(),
            )),
        }
    }
}
