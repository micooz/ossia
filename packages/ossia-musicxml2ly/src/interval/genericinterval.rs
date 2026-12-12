//! The generic half of an interval: a signed staff distance in scale steps,
//! music21's `interval.GenericInterval`.

use crate::{
    defaults::IntegerType,
    error::{Error, Result},
    stepname::StepName,
};

/// A directed interval counted in scale steps: `3` is a third up, `-3` a
/// third down, `1` a unison. Zero is not an interval.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct GenericInterval {
    value: IntegerType,
}

impl GenericInterval {
    pub fn directed(&self) -> IntegerType {
        self.value
    }

    pub fn simple_undirected(&self) -> IntegerType {
        (self.value.abs() - 1) % 7 + 1
    }

    /// Semitones in the corresponding perfect or major interval.
    pub fn base_semitones(&self) -> Result<IntegerType> {
        let octaves = (self.value.abs() - 1) / 7;
        let step = StepName::ALL[(self.simple_undirected() - 1) as usize];
        octaves
            .checked_mul(12)
            .and_then(|offset| offset.checked_add(step.step_ref()))
            .ok_or_else(|| {
                Error::Interval(format!("a generic interval of {} is too large", self.value))
            })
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

    pub(crate) fn from_int(value: IntegerType) -> Result<Self> {
        if value == 0 {
            return Err(Error::Interval("The Zeroth is not an interval".to_owned()));
        }
        // Its undirected size would be one past the largest integer.
        if value == IntegerType::MIN {
            return Err(Error::Interval(format!(
                "a generic interval of {value} is too large"
            )));
        }
        Ok(Self { value })
    }
}
