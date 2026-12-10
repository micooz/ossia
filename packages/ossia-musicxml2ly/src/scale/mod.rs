use crate::stepname::StepName;

/// The named scales music21 exposes, realized from a tonic.
pub(crate) mod realized;
pub(crate) mod scaletype;

pub(crate) use scaletype::{Scale, ScaleType};

pub(crate) const FIFTHS_ORDER_SHARP: [StepName; 7] = [
    StepName::F,
    StepName::C,
    StepName::G,
    StepName::D,
    StepName::A,
    StepName::E,
    StepName::B,
];
