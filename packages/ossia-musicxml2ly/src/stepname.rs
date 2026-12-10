use crate::{
    defaults::IntegerType,
    error::{Error, Result},
};
use std::convert::TryFrom;

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[repr(u8)]
pub(crate) enum StepName {
    C = 1,
    D = 2,
    E = 3,
    F = 4,
    G = 5,
    A = 6,
    B = 7,
}

pub(crate) type StepType = IntegerType;

impl StepName {
    /// The seven steps in order, `C` first: indexed by steps above C.
    pub(crate) const ALL: [StepName; 7] = [
        StepName::C,
        StepName::D,
        StepName::E,
        StepName::F,
        StepName::G,
        StepName::A,
        StepName::B,
    ];

    pub(crate) fn step_to_dnn_offset(&self) -> StepType {
        *self as StepType
    }

    /// Returns the letter this step is written with.
    ///
    /// Pitch names are part of the crate's public output, so they are spelled
    /// here explicitly rather than being read back out of the `Debug` impl.
    pub(crate) fn as_char(&self) -> char {
        match self {
            StepName::C => 'C',
            StepName::D => 'D',
            StepName::E => 'E',
            StepName::F => 'F',
            StepName::G => 'G',
            StepName::A => 'A',
            StepName::B => 'B',
        }
    }

    pub(crate) fn step_ref(&self) -> StepType {
        match self {
            StepName::C => 0,
            StepName::D => 2,
            StepName::E => 4,
            StepName::F => 5,
            StepName::G => 7,
            StepName::A => 9,
            StepName::B => 11,
        }
    }

    pub(crate) fn ref_to_step(n: StepType) -> Result<Self> {
        match n {
            0 => Ok(StepName::C),
            2 => Ok(StepName::D),
            4 => Ok(StepName::E),
            5 => Ok(StepName::F),
            7 => Ok(StepName::G),
            9 => Ok(StepName::A),
            11 => Ok(StepName::B),
            _ => Err(Error::StepName(format!("ref doesn't match any step: {n}"))),
        }
    }
}

impl TryFrom<u8> for StepName {
    type Error = crate::error::Error;

    fn try_from(value: u8) -> Result<Self> {
        match value {
            1 => Ok(StepName::C),
            2 => Ok(StepName::D),
            3 => Ok(StepName::E),
            4 => Ok(StepName::F),
            5 => Ok(StepName::G),
            6 => Ok(StepName::A),
            7 => Ok(StepName::B),
            _ => Err(Error::StepName(format!(
                "Invalid value for StepName: {value}"
            ))),
        }
    }
}

impl TryFrom<char> for StepName {
    type Error = crate::error::Error;

    fn try_from(value: char) -> Result<Self> {
        match value.to_ascii_uppercase() {
            'A' => Ok(StepName::A),
            'B' => Ok(StepName::B),
            'C' => Ok(StepName::C),
            'D' => Ok(StepName::D),
            'E' => Ok(StepName::E),
            'F' => Ok(StepName::F),
            'G' => Ok(StepName::G),
            _ => Err(Error::StepName(format!(
                "cannot make StepName out of {value}"
            ))),
        }
    }
}
