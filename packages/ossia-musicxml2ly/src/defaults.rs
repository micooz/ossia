use crate::stepname::StepName;
use fraction::GenericFraction;

/// Signed values such as measure numbers and pitch intervals.
pub type IntegerType = i32;
/// Unsigned values such as time signature numerators and denominators.
pub type UnsignedIntegerType = u32;
/// Floating-point type used for pitch space, quarter lengths, and frequencies.
pub type FloatType = f64;

/// Fraction type used by ratio and interval helpers.
pub type FractionType = GenericFraction<IntegerType>;

/// Optional octave number, matching music21's absent-octave representation.
pub type Octave = Option<IntegerType>;

pub(crate) const PITCH_STEP: StepName = StepName::C;
pub(crate) const PITCH_OCTAVE: UnsignedIntegerType = 4;

pub(crate) const PITCH_SPACE_SIGNIFICANT_DIGITS: UnsignedIntegerType = 6;
