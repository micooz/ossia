use crate::{
    defaults::{FloatType, IntegerType, PITCH_SPACE_SIGNIFICANT_DIGITS},
    error::{Error, Result},
};

use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// Input accepted by [`PitchClass::new`] and pitch-class builders.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PitchClassSpecifier {
    /// A numeric pitch class.
    Number(FloatType),
    /// A string pitch class, including `A`/`T` for 10 and `B`/`E` for 11.
    String(String),
    /// An existing pitch class to clone.
    PitchClass(PitchClass),
}

impl PitchClassSpecifier {
    pub(crate) fn to_number(&self) -> Result<FloatType> {
        match self {
            Self::Number(value) => Ok(*value),
            Self::String(value) => parse_pitch_class_string(value),
            Self::PitchClass(pitch_class) => Ok(pitch_class.number()),
        }
    }
}

impl From<IntegerType> for PitchClassSpecifier {
    fn from(value: IntegerType) -> Self {
        Self::Number(value as FloatType)
    }
}

impl From<u8> for PitchClassSpecifier {
    fn from(value: u8) -> Self {
        Self::Number(value as FloatType)
    }
}

impl From<FloatType> for PitchClassSpecifier {
    fn from(value: FloatType) -> Self {
        Self::Number(value)
    }
}

impl From<char> for PitchClassSpecifier {
    fn from(value: char) -> Self {
        Self::String(value.to_string())
    }
}

impl From<&str> for PitchClassSpecifier {
    fn from(value: &str) -> Self {
        Self::String(value.to_string())
    }
}

impl From<String> for PitchClassSpecifier {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<PitchClass> for PitchClassSpecifier {
    fn from(value: PitchClass) -> Self {
        Self::PitchClass(value)
    }
}

impl Display for PitchClassSpecifier {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(number) => write!(f, "{number}"),
            Self::String(value) => write!(f, "{value}"),
            Self::PitchClass(pitch_class) => write!(f, "{pitch_class}"),
        }
    }
}

impl FromStr for PitchClass {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<&str> for PitchClass {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<String> for PitchClass {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<char> for PitchClass {
    type Error = Error;

    fn try_from(value: char) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<IntegerType> for PitchClass {
    type Error = Error;

    fn try_from(value: IntegerType) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<u8> for PitchClass {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<FloatType> for PitchClass {
    type Error = Error;

    fn try_from(value: FloatType) -> Result<Self> {
        Self::new(value)
    }
}

/// A normalized pitch-class value.
///
/// Pitch classes wrap into the range `0 <= pc < 12`. Integer pitch classes
/// display using music21's hexadecimal-style spellings: `A` for 10 and `B` for
/// 11.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[must_use]
pub struct PitchClass {
    value: FloatType,
}

impl PitchClass {
    /// Creates a normalized pitch class from a number, string, or existing
    /// pitch class.
    pub fn new(specifier: impl Into<PitchClassSpecifier>) -> Result<Self> {
        match specifier.into() {
            PitchClassSpecifier::PitchClass(pitch_class) => Ok(pitch_class),
            specifier => Self::from_number(specifier.to_number()?),
        }
    }

    pub(crate) fn from_number(value: FloatType) -> Result<Self> {
        if !value.is_finite() {
            return Err(Error::PitchClass(format!(
                "pitch class must be finite, got {value}"
            )));
        }

        Ok(Self {
            value: normalize_pitch_class(value),
        })
    }

    /// Returns the normalized numeric pitch class.
    pub fn number(&self) -> FloatType {
        self.value
    }

    /// Returns the integer pitch class if this value is not microtonal.
    pub fn integer(&self) -> Option<IntegerType> {
        if self.value.fract() == 0.0 {
            Some(self.value as IntegerType)
        } else {
            None
        }
    }

    /// Returns the music21-style pitch-class string.
    pub fn string(&self) -> String {
        pitch_class_to_string(self.value)
    }
}

impl Display for PitchClass {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.string())
    }
}

/// music21's `convertPitchClassToStr`: an integer pitch class as one
/// character, `A` for ten and `B` for eleven, reduced modulo twelve first.
pub fn convert_pitch_class_to_str(pc: IntegerType) -> String {
    pitch_class_char(pc).to_string()
}

/// The single character a whole pitch class is written with: `0` to `9`, then
/// `A` for ten and `B` for eleven.
///
/// The string above is what music21's function answers, and a caller writing
/// a whole set of them wants the characters rather than a `String` each --
/// `<047>` used to cost three allocations and three trips through the
/// formatting machinery.
pub(crate) fn pitch_class_char(pc: IntegerType) -> char {
    const WRITTEN: [char; 12] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'B'];
    // Python's modulo: always a non-negative remainder.
    WRITTEN[pc.rem_euclid(12) as usize]
}

fn pitch_class_to_string(pc: FloatType) -> String {
    let pc = normalize_pitch_class(pc);
    if pc.fract() == 0.0 {
        return convert_pitch_class_to_str(pc as IntegerType);
    }

    trim_float(pc)
}

fn normalize_pitch_class(pc: FloatType) -> FloatType {
    let factor = (10 as FloatType).powi(PITCH_SPACE_SIGNIFICANT_DIGITS as IntegerType);
    let normalized = (pc.rem_euclid(12.0) * factor).round() / factor;
    if normalized == 12.0 { 0.0 } else { normalized }
}

fn parse_pitch_class_string(value: &str) -> Result<FloatType> {
    let value = value.trim();
    let mut letters = value.chars();
    if let (Some(letter), None) = (letters.next(), letters.next())
        && let Some(number) = pitch_class_letter_number(letter)
    {
        return Ok(number as FloatType);
    }

    value
        .parse::<FloatType>()
        .map_err(|err| Error::PitchClass(format!("cannot parse pitch class {value:?}: {err}")))
}

/// The single-letter spellings music21 accepts for pitch classes ten and
/// eleven, in either case.
fn pitch_class_letter_number(letter: char) -> Option<IntegerType> {
    match letter.to_ascii_lowercase() {
        'a' | 't' => Some(10),
        'b' | 'e' => Some(11),
        _ => None,
    }
}

fn trim_float(value: FloatType) -> String {
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub(crate) fn convert_ps_to_oct(ps: FloatType) -> IntegerType {
    let factor = (10 as FloatType).powi(PITCH_SPACE_SIGNIFICANT_DIGITS as IntegerType);
    let ps_rounded = (ps * factor).round() / factor;
    (ps_rounded / 12.0).floor() as IntegerType - 1
}
