//! The chromatic half of an interval: a signed semitone count, music21's
//! `interval.ChromaticInterval`.

use std::fmt;

use crate::{
    defaults::{FloatType, IntegerType},
    error::{Error, Result},
    pitch::Pitch,
};

use super::{diatonicinterval::DiatonicInterval, direction::Direction};

/// How far from a whole number a semitone count may drift before it stops
/// counting as that whole number, standing in for music21's
/// `if semitones == int(semitones)`.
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

    /// A chromatic interval of a whole number of semitones.
    pub fn from_int(semitones: IntegerType) -> Self {
        Self {
            semitones: FloatType::from(semitones),
        }
    }

    /// The signed semitone count: music21's `directed`.
    pub fn directed(&self) -> FloatType {
        self.semitones
    }

    /// The semitone count without its sign.
    pub fn undirected(&self) -> FloatType {
        self.semitones.abs()
    }

    /// The semitone count rounded to a whole number, which is how music21
    /// reads a microtonal interval wherever it needs a diatonic spelling or a
    /// pitch class.
    pub fn whole_semitones(&self) -> IntegerType {
        self.semitones.round() as IntegerType
    }

    /// Ascending, descending, or oblique for no semitones at all.
    pub fn direction(&self) -> Direction {
        if self.semitones > 0.0 {
            Direction::Ascending
        } else if self.semitones < 0.0 {
            Direction::Descending
        } else {
            Direction::Oblique
        }
    }

    /// The size in cents, signed, so a quarter tone is `50.0`.
    pub fn cents(&self) -> FloatType {
        (self.semitones * 100.0 * 100_000.0).round() / 100_000.0
    }

    /// The simplest diatonic spelling of the semitone count, as music21's
    /// `getDiatonic` reads it: six semitones are a diminished fifth, one a
    /// minor second, and a microtonal count is rounded to the nearest of
    /// those.
    pub fn get_diatonic(&self) -> DiatonicInterval {
        let (specifier, generic) = super::convert_semitone_to_specifier_generic(self.semitones);
        let generic = super::GenericInterval::from_int(generic)
            .unwrap_or_else(|_| super::GenericInterval::from_int(1).expect("P1 is valid"));
        DiatonicInterval::new(specifier, &generic)
    }

    /// Moves a pitch by the semitone count, respelling it from its new pitch
    /// space the way music21's chromatic `transposePitch` does. A pitch
    /// without an octave keeps having none.
    pub fn transpose_pitch(&self, pitch: &Pitch) -> Result<Pitch> {
        let mut p_out = pitch.clone();
        p_out.set_ps(pitch.ps() + self.semitones);
        if pitch.octave().is_none() {
            p_out.octave_setter(None);
        }
        Ok(p_out)
    }
}

impl fmt::Display for ChromaticInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.semitones == self.semitones.round() {
            write!(f, "{}", self.whole_semitones())
        } else {
            write!(f, "{}", self.semitones)
        }
    }
}
