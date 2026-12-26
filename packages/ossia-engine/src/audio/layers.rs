use super::{audio_error, Instrument, Mapping, Sample};
use ossia_types::{AppError, PlaybackNote, SampleInstrument};
use std::collections::HashMap;

// Match sampleLayers.ts. Halve amplitude every 32 velocity steps below forte
// on plain and level-matched piano recordings, leaving the loudest attacks unchanged.
const PIANO_FORTE: u8 = 96;
const PIANO_HALF_GAIN_STEPS: f32 = 32.0;

impl Instrument {
    // Choose the root first. An absent layer must not redirect a note to a
    // different root. Equal-distance ties and repeated takes use catalog order.
    fn select(
        &self,
        pitch: u8,
        velocity: u8,
        rotations: &mut HashMap<usize, usize>,
    ) -> Result<&Sample, AppError> {
        let root = match self.mapping {
            Mapping::Exact => pitch,
            Mapping::Nearest => {
                self.samples
                    .iter()
                    .min_by_key(|s| pitch.abs_diff(s.pitch))
                    .unwrap()
                    .pitch
            }
        };
        let matches = self
            .samples
            .iter()
            .enumerate()
            .filter(|(_, sample)| {
                sample.pitch == root
                    && match (sample.min_velocity, sample.max_velocity) {
                        (None, None) => true,
                        (Some(low), Some(high)) => {
                            low > 0 && high <= 127 && (low..=high).contains(&velocity)
                        }
                        _ => false,
                    }
            })
            .collect::<Vec<_>>();
        let Some(&(first, _)) = matches.first() else {
            return Err(audio_error(format!(
                "missing sample for MIDI key {pitch}, velocity {velocity}"
            )));
        };
        if matches.len() == 1 {
            return Ok(&self.samples[first]);
        }
        let counter = rotations.entry(first).or_default();
        let take = matches[*counter % matches.len()].1;
        *counter += 1;
        Ok(take)
    }

    // Anchors are level-matched recordings. Interpolate timbre while normalizing
    // the power of two correlated waveforms, as in the browser sampler.
    pub(super) fn layers(
        &self,
        note: &PlaybackNote,
        analysis_gain: Option<f32>,
        rotations: &mut HashMap<usize, usize>,
    ) -> Result<Vec<(&Sample, f32)>, AppError> {
        let velocity = note.velocity.unwrap_or(80);
        if !(1..=127).contains(&velocity) {
            return Err(audio_error(format!("invalid velocity {velocity}")));
        }
        let piano = note.instrument == SampleInstrument::Piano;
        let mut select = |v| self.select(note.pitch, v, rotations);
        let mut gain = (f32::from(velocity) / 127.0).sqrt();
        let centers = self.piano_velocities.filter(|_| piano);
        // Keep the original center recording and linear gain for beat analysis.
        if let Some(analysis) = analysis_gain {
            if let Some([_, middle, _]) = centers {
                return Ok(vec![(select(middle)?, analysis)]);
            }
            let entry = select(velocity)?;
            return Ok(vec![(
                entry,
                if entry.min_velocity.is_none() {
                    analysis
                } else {
                    gain
                },
            )]);
        }
        let mut layers = if let Some([soft, middle, loud]) = centers {
            if !(soft > 0 && soft < middle && middle < loud && loud <= 127) {
                return Err(audio_error("invalid piano velocity centers"));
            }
            let v = note.velocity.unwrap_or(middle).clamp(soft, loud);
            if v == soft || v == middle || v == loud {
                vec![(select(v)?, 1.)]
            } else {
                let (lo, hi) = if v < middle {
                    (soft, middle)
                } else {
                    (middle, loud)
                };
                let lower = select(lo)?;
                let correlation = lower
                    .correlation_to_next
                    .filter(|x| (0.0..=1.).contains(x))
                    .ok_or_else(|| {
                        audio_error(format!(
                            "invalid piano correlation at MIDI key {}",
                            lower.pitch
                        ))
                    })?;
                let t = f32::from(v - lo) / f32::from(hi - lo);
                let power = 1. - 2. * (1. - correlation) * t * (1. - t);
                let rms = power.sqrt();
                vec![(lower, (1. - t) / rms), (select(hi)?, t / rms)]
            }
        } else {
            vec![(select(velocity)?, 1.)]
        };
        // Tremolo already compensates for the square-root response. Ordinary
        // uncalibrated velocity layers carry their own recorded dynamics.
        if piano
            && note.velocity.is_some()
            && note.tremolo.is_none()
            && (centers.is_some() || layers[0].0.min_velocity.is_none())
        {
            let steps = f32::from(PIANO_FORTE.saturating_sub(velocity));
            gain *= (-steps / PIANO_HALF_GAIN_STEPS).exp2();
        }
        if piano {
            if let Some(balance) = note.piano_balance_gain.filter(|&g| g > 0. && g <= 1.) {
                gain *= balance as f32;
            }
        }
        for (sample, weight) in &mut layers {
            if !sample.gain.is_finite() || sample.gain <= 0.0 {
                return Err(audio_error(format!(
                    "invalid {} sample gain",
                    note.instrument.catalog_key()
                )));
            }
            *weight *= sample.gain * gain;
        }
        Ok(layers)
    }
}
