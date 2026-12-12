//! Respell inferred pitches after transposition.

use super::*;

impl Pitch {
    /// Simplifies this pitch's enharmonic spelling in place.
    pub(super) fn simplify_enharmonic_in_place(&mut self) -> Result<()> {
        const EXCLUDED_NAMES: [&str; 4] = ["E#", "B#", "Cb", "Fb"];
        if self.accidental().alter.abs().partial_cmp(&2.0) != Some(Ordering::Less)
            || EXCLUDED_NAMES.contains(&self.name().as_str())
        {
            // by resetting the pitch space value, we get a simpler enharmonic spelling
            let save_octave = self.octave;
            self.ps_setter(self.ps());
            if save_octave.is_none() {
                self.octave_setter(None);
            }
        }

        match self.name().as_str() {
            "D#" => {
                self.step_setter(StepName::E);
                self.accidental_setter(Accidental::new("flat")?);
            }
            "A#" => {
                self.step_setter(StepName::B);
                self.accidental_setter(Accidental::new("flat")?);
            }
            "Gb" => {
                self.step_setter(StepName::F);
                self.accidental_setter(Accidental::new("sharp")?);
            }
            "Db" => {
                self.step_setter(StepName::C);
                self.accidental_setter(Accidental::new("sharp")?);
            }
            _ => {}
        }

        Ok(())
    }
}
