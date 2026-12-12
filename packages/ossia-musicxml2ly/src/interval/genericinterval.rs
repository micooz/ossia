//! The generic half of an interval: a signed staff distance in scale steps,
//! music21's `interval.GenericInterval`.

use std::fmt;

use crate::error::{Error, Result};

use super::{
    IntegerType, diatonicinterval::DiatonicInterval, direction::Direction, specifier::Specifier,
};

/// A directed interval counted in scale steps: `3` is a third up, `-3` a
/// third down, `1` a unison. Zero is not an interval.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct GenericInterval {
    value: IntegerType,
}

impl GenericInterval {
    /// The signed step count: music21's `value` and `directed`.
    pub fn value(&self) -> IntegerType {
        self.value
    }

    /// The signed step count.
    pub fn directed(&self) -> IntegerType {
        self.value()
    }

    /// The step count without its sign.
    pub fn undirected(&self) -> IntegerType {
        self.value().abs()
    }

    /// Ascending, descending, or oblique for a unison.
    pub fn direction(&self) -> Direction {
        let directed = self.directed();
        if directed == 1 {
            Direction::Oblique
        } else if directed < 0 {
            Direction::Descending
        } else {
            Direction::Ascending
        }
    }

    /// The interval within one octave, without the sign.
    pub fn simple_undirected(&self) -> IntegerType {
        self.simple_steps_and_octaves().0
    }

    /// The signed number of staff positions moved: a third is `2`, a
    /// descending third `-2`, a unison `0`.
    pub fn staff_distance(&self) -> IntegerType {
        let directed = self.directed();
        if directed > 0 {
            directed - 1
        } else {
            directed + 1
        }
    }

    /// Whether the simple interval is a unison, fourth or fifth, the ones
    /// that take perfect rather than major and minor qualities.
    pub fn is_perfectable(&self) -> bool {
        matches!(self.simple_undirected(), 1 | 4 | 5)
    }

    /// Pairs the interval with a quality.
    pub fn get_diatonic(&self, spec: Specifier) -> DiatonicInterval {
        DiatonicInterval::new(spec, self)
    }

    pub(crate) fn from_int(value: IntegerType) -> Result<Self> {
        let mut slf = Self { value: 1 };
        slf.value_setter(convert_generic(value))?;
        Ok(slf)
    }

    fn value_setter(&mut self, value: IntegerType) -> Result<()> {
        if value == 0 {
            return Err(Error::Interval("The Zeroth is not an interval".to_owned()));
        }
        // Its undirected size would be one past the largest integer.
        if value == IntegerType::MIN {
            return Err(Error::Interval(format!(
                "a generic interval of {value} is too large"
            )));
        }
        self.value = value;
        Ok(())
    }

    pub(crate) fn simple_steps_and_octaves(&self) -> (IntegerType, IntegerType) {
        let undirected = self.undirected();
        let mut octaves = undirected / 7;
        let mut steps = undirected % 7;
        if steps == 0 {
            octaves -= 1;
            steps = 7;
        }
        (steps, octaves)
    }
}

impl fmt::Display for GenericInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.value)
    }
}

/// music21's `convertGeneric` for a number: the number itself, since the
/// sign already carries the direction.
pub fn convert_generic(value: IntegerType) -> IntegerType {
    value
}
