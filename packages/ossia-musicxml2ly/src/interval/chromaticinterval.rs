//! Fractional chromatic changes on MusicXML bends.
use crate::{
    defaults::FloatType,
    error::{Error, Result},
};

const WHOLE_SEMITONE_TOLERANCE: FloatType = 1e-9;

/// A signed number of semitones, fractional for microtonal intervals.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct ChromaticInterval {
    pub(crate) semitones: FloatType,
}

impl ChromaticInterval {
    /// A chromatic interval of `semitones`, negative for descending and
    /// fractional for a microtonal one: a quarter tone is `0.5`.
    ///
    /// Returns an error when `semitones` is not finite.
    pub fn new(semitones: FloatType) -> Result<Self> {
        if !semitones.is_finite() {
            return Err(Error::Interval(format!(
                "a semitone count must be finite, got {semitones}"
            )));
        }
        let rounded = semitones.round();
        let semitones = if (semitones - rounded).abs() < WHOLE_SEMITONE_TOLERANCE {
            rounded
        } else {
            semitones
        };
        Ok(Self { semitones })
    }
}
