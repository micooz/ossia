//! A generic interval with a quality: music21's `interval.DiatonicInterval`.

use std::fmt;

use crate::{
    defaults::{FloatType, IntegerType, UnsignedIntegerType},
    error::{Error, Result},
};

use super::{
    GenericInterval, chromaticinterval::ChromaticInterval, direction::Direction,
    specifier::Specifier,
};

/// A quality and a generic interval together: `M3`, `-P5`, `dd7`.
#[derive(Clone, Debug)]
#[must_use]
pub struct DiatonicInterval {
    pub(crate) generic: GenericInterval,
    pub(crate) specifier: Specifier,
}

impl PartialEq for DiatonicInterval {
    /// Two diatonic intervals are equal when their generic value, specifier
    /// and direction agree, as in music21.
    fn eq(&self, other: &Self) -> bool {
        self.generic.value() == other.generic.value()
            && self.specifier == other.specifier
            && self.direction() == other.direction()
    }
}

impl Eq for DiatonicInterval {}

impl DiatonicInterval {
    /// Pairs a quality with a generic interval without checking that the
    /// pair exists.
    pub fn new(specifier: Specifier, generic: &GenericInterval) -> Self {
        Self {
            generic: generic.clone(),
            specifier,
        }
    }

    /// The short name without direction, `M3`, `P5`, `dd7`.
    pub fn name(&self) -> String {
        format!("{}{}", self.specifier.prefix(), self.generic.undirected())
    }

    /// The short name of the simple interval, so `M10` is `M3`.
    pub fn simple_name(&self) -> String {
        format!(
            "{}{}",
            self.specifier.prefix(),
            self.generic.simple_undirected()
        )
    }

    /// Ascending, descending, or oblique. A unison takes its direction from
    /// the quality: an augmented unison ascends and a diminished one
    /// descends, as music21 reads them.
    pub fn direction(&self) -> Direction {
        if self.generic.undirected() != 1 {
            return self.generic.direction();
        }
        match self.specifier {
            Specifier::Diminished
            | Specifier::DoubleDiminished
            | Specifier::TripleDiminished
            | Specifier::QuadrupleDiminished => Direction::Descending,
            Specifier::Augmented
            | Specifier::DoubleAugmented
            | Specifier::TripleAugmented
            | Specifier::QuadrupleAugmented => Direction::Ascending,
            Specifier::Perfect | Specifier::Major | Specifier::Minor => Direction::Oblique,
        }
    }

    /// The size in cents, signed, from the chromatic equivalent.
    pub fn cents(&self) -> Result<FloatType> {
        Ok(self.get_chromatic()?.cents())
    }

    /// The semitone count the quality and generic interval add up to.
    pub fn get_chromatic(&self) -> Result<ChromaticInterval> {
        let octave_offset = (self.generic.staff_distance().abs() / 7) as UnsignedIntegerType;
        let semitones_start =
            semitones_generic(self.generic.simple_undirected() as UnsignedIntegerType)?;
        let semitones_adjust = if self.generic.is_perfectable() {
            self.specifier.semitones_above_perfect()?
        } else {
            self.specifier.semitones_above_major()?
        };
        let mut semitones: IntegerType =
            ((octave_offset * 12 + semitones_start) as IntegerType) + semitones_adjust;
        if self.generic.direction() == Direction::Descending {
            semitones *= -1;
        }
        Ok(ChromaticInterval::from_int(semitones))
    }
}

impl fmt::Display for DiatonicInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}

fn semitones_generic(r#in: UnsignedIntegerType) -> Result<UnsignedIntegerType> {
    match r#in {
        1 => Ok(0),
        2 => Ok(2),
        3 => Ok(4),
        4 => Ok(5),
        5 => Ok(7),
        6 => Ok(9),
        7 => Ok(11),
        _ => Err(Error::Interval(format!("Invalid diatonic interval: {in}"))),
    }
}
