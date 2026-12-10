//! How loud a note is: music21's `volume.Volume`.
//!
//! A volume is one number held two ways — a MIDI velocity from 0 to 127 and
//! the same value as a scalar from 0 to 1 — plus the rule for reading it
//! against the dynamic marks around it. A volume does not know the note it
//! belongs to, so [`Volume::realized_with`] takes the dynamic scalar and the
//! articulation shift as arguments; the marks themselves are found in a
//! stream by [`dynamic_context`], [`dynamics_in_force`] and
//! [`realize_volume`].

use std::cmp::Ordering;
use std::fmt;

use crate::{
    defaults::{FloatType, IntegerType},
    dynamics::{Dynamic, dynamic_str_from_decimal as dynamic_name},
    error::{Error, Result},
};

/// The velocity music21 assumes when none was set, as a scalar. It is the
/// `0.5` base level shifted by `0.20866`, which is what makes an unset note
/// sound at a natural mezzo-forte rather than at half volume.
const UNSET_VELOCITY_SHIFT: FloatType = 0.20866;

/// The middle of the dynamic range that scalars move away from.
const BASE_LEVEL: FloatType = 0.5;

/// How loud a note is: music21's `volume.Volume`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[must_use]
pub struct Volume {
    velocity_scalar: Option<FloatType>,
    velocity_is_relative: bool,
}

impl Default for Volume {
    /// A volume with no velocity set, which reads as music21's default
    /// loudness rather than as silence.
    fn default() -> Self {
        Self {
            velocity_scalar: None,
            velocity_is_relative: true,
        }
    }
}

impl Volume {
    /// A volume with no velocity of its own.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes everything another volume says, the velocity and whether it is
    /// relative: music21's `mergeAttributes`.
    pub fn merge_attributes(&mut self, other: &Volume) {
        self.velocity_scalar = other.velocity_scalar;
        self.velocity_is_relative = other.velocity_is_relative;
    }

    /// A volume at a MIDI velocity, `0` to `127`, clamped to that range.
    pub fn from_velocity(velocity: IntegerType) -> Self {
        let mut volume = Self::new();
        volume.set_velocity(Some(velocity));
        volume
    }

    /// A volume at a scalar between `0` and `1`, clamped to that range.
    pub fn from_velocity_scalar(scalar: FloatType) -> Result<Self> {
        let mut volume = Self::new();
        volume.set_velocity_scalar(Some(scalar))?;
        Ok(volume)
    }

    /// The MIDI velocity, `0` to `127`, or `None` when none was set.
    pub fn velocity(&self) -> Option<IntegerType> {
        let scalar = self.velocity_scalar?;
        let velocity = (scalar * 127.0).clamp(0.0, 127.0);
        Some(velocity.round_ties_even() as IntegerType)
    }

    /// Sets the MIDI velocity, clamped to `0` through `127`, or clears it.
    pub fn set_velocity(&mut self, velocity: Option<IntegerType>) {
        self.velocity_scalar = velocity.map(|velocity| {
            if velocity <= 0 {
                0.0
            } else if velocity >= 127 {
                1.0
            } else {
                FloatType::from(velocity) / 127.0
            }
        });
    }

    /// The velocity as a scalar between `0` and `1`, or `None` when none was
    /// set.
    pub fn velocity_scalar(&self) -> Option<FloatType> {
        self.velocity_scalar
    }

    /// Sets the velocity from a scalar, clamped to `0` through `1`, or
    /// clears it. A value that is not a number is an error, as in music21.
    pub fn set_velocity_scalar(&mut self, scalar: Option<FloatType>) -> Result<()> {
        match scalar {
            None => self.velocity_scalar = None,
            Some(scalar) if scalar.is_nan() => {
                return Err(Error::Volume(
                    "value provided for velocityScalar must be a number, not NaN".to_string(),
                ));
            }
            Some(scalar) => self.velocity_scalar = Some(scalar.clamp(0.0, 1.0)),
        }
        Ok(())
    }

    /// Whether the velocity shifts the dynamics around it (music21's
    /// default) or fixes the loudness on its own, as a velocity read from a
    /// MIDI file does.
    pub fn velocity_is_relative(&self) -> bool {
        self.velocity_is_relative
    }

    /// Sets whether the velocity is relative to its context.
    pub fn set_velocity_is_relative(&mut self, relative: bool) {
        self.velocity_is_relative = relative;
    }

    /// Whether a velocity was ever set: music21's `hasVolumeInformation` on
    /// the note that owns it.
    pub fn has_velocity_information(&self) -> bool {
        self.velocity_scalar.is_some()
    }

    /// The loudness this volume comes to on its own, between `0` and `1`:
    /// music21's `realized` with no dynamic or articulation context.
    pub fn realized(&self) -> FloatType {
        self.realized_with(None, 0.0, BASE_LEVEL, true)
    }

    /// The loudness this volume comes to against the dynamic in force and
    /// whatever the articulations add: music21's `getRealized`, with the
    /// context search it would do through a stream replaced by its answers.
    ///
    /// A relative velocity doubles the scalar range, so `0.5` leaves the base
    /// level alone and `0.7` raises it; an absolute one decides the answer by
    /// itself. The dynamic scales; an articulation *shifts*, which is why an
    /// accent on a note nobody has marked lifts it rather than doubling it.
    /// `clip` holds the result inside `0` to `1`.
    pub fn realized_with(
        &self,
        dynamic_scalar: Option<FloatType>,
        articulation_shift: FloatType,
        base_level: FloatType,
        clip: bool,
    ) -> FloatType {
        self.realize(true, dynamic_scalar, articulation_shift, base_level, clip)
    }

    /// [`Volume::realized_with`] leaving this volume's velocity out: music21's
    /// `getRealized(useVelocity=False)`. The base level stands in for the
    /// velocity, with no shift for its being unset, and the dynamic and the
    /// articulations then act on it as they would.
    pub fn realized_without_velocity(
        &self,
        dynamic_scalar: Option<FloatType>,
        articulation_shift: FloatType,
        base_level: FloatType,
        clip: bool,
    ) -> FloatType {
        self.realize(false, dynamic_scalar, articulation_shift, base_level, clip)
    }

    fn realize(
        &self,
        use_velocity: bool,
        dynamic_scalar: Option<FloatType>,
        articulation_shift: FloatType,
        base_level: FloatType,
        clip: bool,
    ) -> FloatType {
        let mut value = base_level;
        if use_velocity {
            match self.velocity_scalar {
                Some(scalar) if !self.velocity_is_relative => value = scalar,
                Some(scalar) => value *= scalar * 2.0,
                None => value += UNSET_VELOCITY_SHIFT,
            }
        }
        if self.velocity_is_relative {
            if let Some(dynamic_scalar) = dynamic_scalar {
                value *= dynamic_scalar * 2.0;
            }
            value += articulation_shift;
        }
        if clip {
            value = value.clamp(0.0, 1.0);
        }
        value
    }

    /// The realized loudness as one of music21's dynamic marks, `ppp`
    /// through `fff`: `dynamics.dynamicStrFromDecimal` of the realized value.
    pub fn realized_dynamic(&self) -> &'static str {
        dynamic_name(self.realized())
    }

    /// The realized loudness written out to two places, which is what
    /// music21's `getRealizedStr` and `cachedRealizedStr` answer.
    pub fn realized_str(&self) -> String {
        rounded_str(self.realized())
    }
}

/// A loudness written out the way Python writes `str(round(value, 2))`: to
/// two places, with the trailing zeros dropped but never the point.
pub fn rounded_str(value: FloatType) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let written = format!("{rounded}");
    if written.contains('.') {
        written
    } else {
        format!("{written}.0")
    }
}

/// Where [`realize_volume`] looks for the dynamic a note sounds under:
/// music21's `useDynamicContext`, which is `True`, `False` or a `Dynamic`.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum DynamicContext {
    /// The dynamics in the stream, each in force until the next. A note
    /// before the first of them sounds under none.
    #[default]
    FromStream,
    /// No dynamic at all.
    Ignored,
    /// One dynamic for everything, whatever the stream holds.
    Fixed(Dynamic),
}

/// An offset as music21 holds one once `opFrac` has had it: a float where it
/// is a binary fraction, and the exact fraction otherwise.
#[derive(Clone, Copy, Debug)]
enum Held {
    Float(FloatType),
    Exact(i128, i128),
}

impl Held {}

impl fmt::Display for Volume {
    /// music21's `repr` body, `realized=0.71`.
    ///
    /// music21 writes `round(self.realized, 2)` into an f-string, so Python's
    /// float formatting drops a trailing zero the way `{:.2}` does not: half
    /// velocity reads `realized=0.5`, not `realized=0.50`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut rounded = format!("{:.2}", self.realized());
        while rounded.ends_with('0') && !rounded.ends_with(".0") {
            rounded.pop();
        }
        write!(f, "realized={rounded}")
    }
}
