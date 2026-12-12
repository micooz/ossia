//! MusicXML note velocity, normalized to the MIDI range.
use crate::{
    defaults::FloatType,
    error::{Error, Result},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Volume(FloatType);

impl Volume {
    pub fn from_velocity_scalar(scalar: FloatType) -> Result<Self> {
        if scalar.is_nan() {
            return Err(Error::Volume(
                "value provided for velocityScalar must be a number, not NaN".to_string(),
            ));
        }
        Ok(Self(scalar.clamp(0.0, 1.0)))
    }
}

#[cfg(test)]
#[path = "../tests/volume.rs"]
mod tests;
