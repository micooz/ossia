use super::{IntegerType, convert_harmonic_to_cents};
use ordered_float::OrderedFloat;
use std::hash::{Hash, Hasher};

use crate::defaults::FloatType;
use crate::error::{Error, Result};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

const MICROTONE_OPEN: &str = "(";
const MICROTONE_CLOSE: &str = ")";

/// Input accepted by [`Microtone::new`] and [`Microtone::with_harmonic_shift`].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MicrotoneSpecifier {
    /// A cent offset from the notated pitch.
    Cents(FloatType),
    /// A textual cent offset such as `"+20c"` or `"(-33.333)"`.
    Text(String),
    /// An existing microtone to clone.
    Microtone(Microtone),
}

impl From<&str> for MicrotoneSpecifier {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<String> for MicrotoneSpecifier {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<IntegerType> for MicrotoneSpecifier {
    fn from(value: IntegerType) -> Self {
        Self::Cents(value as FloatType)
    }
}

impl From<FloatType> for MicrotoneSpecifier {
    fn from(value: FloatType) -> Self {
        Self::Cents(value)
    }
}

impl From<Microtone> for MicrotoneSpecifier {
    fn from(value: Microtone) -> Self {
        Self::Microtone(value)
    }
}

impl Display for MicrotoneSpecifier {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cents(cents) => write!(f, "{cents}"),
            Self::Text(text) => write!(f, "{text}"),
            Self::Microtone(microtone) => write!(f, "{microtone}"),
        }
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A microtonal pitch adjustment measured in cents, optionally shifted by a
/// harmonic like Python music21's `music21.pitch.Microtone`.
#[must_use]
pub struct Microtone {
    cent_shift: FloatType,
    harmonic_shift: IntegerType,
}

impl Microtone {
    /// Creates a microtone with no harmonic shift.
    pub fn new(specifier: impl Into<MicrotoneSpecifier>) -> Result<Self> {
        match specifier.into() {
            MicrotoneSpecifier::Microtone(microtone) => Ok(microtone),
            specifier => Self::with_harmonic_shift(specifier, 1),
        }
    }

    /// Creates a microtone with an explicit harmonic shift.
    pub fn with_harmonic_shift(
        specifier: impl Into<MicrotoneSpecifier>,
        harmonic_shift: IntegerType,
    ) -> Result<Self> {
        match specifier.into() {
            MicrotoneSpecifier::Cents(cents) => Ok(Self::from_cents(cents, harmonic_shift)),
            MicrotoneSpecifier::Text(text) => {
                Ok(Self::from_cents(Self::parse_string(text)?, harmonic_shift))
            }
            MicrotoneSpecifier::Microtone(mut microtone) => {
                microtone.harmonic_shift = harmonic_shift;
                Ok(microtone)
            }
        }
    }

    pub(crate) fn from_cents(cent_shift: FloatType, harmonic_shift: IntegerType) -> Self {
        Self {
            cent_shift,
            harmonic_shift,
        }
    }

    /// Returns the microtone in accidental alter units, where 100 cents is 1.0.
    pub fn alter(&self) -> FloatType {
        self.cents() * 0.01
    }

    /// Returns the total cent displacement, including harmonic shift.
    pub fn cents(&self) -> FloatType {
        convert_harmonic_to_cents(self.harmonic_shift) as FloatType + self.cent_shift
    }

    /// Returns the direct cent shift before harmonic adjustment.
    pub fn cent_shift(&self) -> FloatType {
        self.cent_shift
    }

    /// Sets the direct cent shift before harmonic adjustment.
    pub fn set_cent_shift(&mut self, cents: FloatType) {
        self.cent_shift = cents;
    }

    /// Returns the harmonic shift.
    pub fn harmonic_shift(&self) -> IntegerType {
        self.harmonic_shift
    }

    /// Sets the harmonic shift.
    pub fn set_harmonic_shift(&mut self, harmonic_shift: IntegerType) {
        self.harmonic_shift = harmonic_shift;
    }

    fn parse_string(value: String) -> Result<FloatType> {
        let value = value.replace(MICROTONE_OPEN, "");
        let value = value.replace(MICROTONE_CLOSE, "");
        let first = match value.chars().next() {
            Some(first) => first,
            None => {
                return Err(Error::Microtone(format!(
                    "input to Microtone was empty: {value}"
                )));
            }
        };

        let cent_value = if first == '+' || first.is_ascii_digit() {
            let (num, _) = crate::common::stringtools::get_num_from_str(&value, "0123456789.");
            if num.is_empty() {
                return Err(Error::Microtone(format!(
                    "no numbers found in string value: {value}"
                )));
            }
            num.parse::<FloatType>()
                .map_err(|e| Error::Microtone(e.to_string()))?
        } else if first == '-' {
            let trimmed: String = value.chars().skip(1).collect();
            let (num, _) = crate::common::stringtools::get_num_from_str(&trimmed, "0123456789.");
            if num.is_empty() {
                return Err(Error::Microtone(format!(
                    "no numbers found in string value: {value}"
                )));
            }
            let parsed = num
                .parse::<FloatType>()
                .map_err(|e| Error::Microtone(e.to_string()))?;
            -parsed
        } else {
            0.0
        };
        Ok(cent_value)
    }
}

impl Display for Microtone {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let rounded = self.cent_shift.round() as IntegerType;
        let mut text = if self.cent_shift >= 0.0 {
            format!("+{rounded}c")
        } else {
            let text = format!("{rounded}c");
            if text == "0c" {
                "-0c".to_string()
            } else {
                text
            }
        };

        if self.harmonic_shift != 1 {
            text.push_str(&format!(
                "+{}{}H",
                self.harmonic_shift,
                ordinal_suffix(self.harmonic_shift)
            ));
        }

        write!(f, "{MICROTONE_OPEN}{text}{MICROTONE_CLOSE}")
    }
}

impl FromStr for Microtone {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<&str> for Microtone {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<String> for Microtone {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<IntegerType> for Microtone {
    type Error = Error;

    fn try_from(value: IntegerType) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<FloatType> for Microtone {
    type Error = Error;

    fn try_from(value: FloatType) -> Result<Self> {
        Self::new(value)
    }
}

/// music21's `ordinalAbbreviation`, on Python's remainders: `-1` is
/// `-1th`, as its last digit modulo ten is nine.
pub(crate) fn ordinal_suffix(value: IntegerType) -> &'static str {
    if (11..=13).contains(&value.rem_euclid(100)) {
        return "th";
    }
    match value.rem_euclid(10) {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    }
}

impl PartialEq for Microtone {
    fn eq(&self, other: &Self) -> bool {
        self.cents() == other.cents()
    }
}

impl Eq for Microtone {}

/// Hashes what equality compares, the total shift in cents.
impl Hash for Microtone {
    fn hash<H: Hasher>(&self, state: &mut H) {
        OrderedFloat(self.cents()).hash(state);
    }
}
