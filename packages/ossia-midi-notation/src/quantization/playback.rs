use super::NotationGrid;
use ossia_types::AppError;

/// Playback clock for an inferred score, separate from its printed rhythm.
#[derive(Debug)]
pub struct InferredPlayback {
    /// Silence preceding score position zero.
    pub lead_in_ms: u32,
    /// Quarter-note BPM changes at 480 ticks per quarter.
    pub tempos: Vec<(u64, f64)>,
}

impl NotationGrid {
    /// Playback origin and integer quarter-note BPM for an inferred grid.
    /// A written pickup already occupies grid time. Only preserve silence
    /// before score position zero, ignoring small onset deviations.
    pub fn inferred_playback(&self) -> Result<InferredPlayback, AppError> {
        if self.quarters[0] != 0.0 {
            return Err(AppError::invalid(
                "inferred playback must start at score zero",
            ));
        }
        let origin = self.seconds[0];
        let millis = (origin * 1000.0).round();
        if millis > f64::from(u32::MAX) {
            return Err(AppError::invalid("notation lead-in is too long"));
        }
        let lead_in = if millis > 30.0 { millis as u32 } else { 0 };
        let mut elapsed = 0.0;
        let mut tempos = Vec::new();
        for (i, pair) in self.quarters.windows(2).enumerate() {
            let duration = self.seconds[i + 1] - self.seconds[i];
            let amount = 60.0 * (pair[1] - pair[0]);
            let exact = amount / duration;
            if !exact.is_finite() || exact < 0.5 {
                return Err(AppError::invalid("inferred tempo is out of range"));
            }
            // Carry the clock error forward. Restrict each correction to the
            // two adjacent integer tempos even across abrupt tempo changes.
            let target = self.seconds[i + 1] - origin;
            let low = exact.floor().max(1.0);
            let high = exact.ceil();
            let error = |bpm: f64| (elapsed + amount / bpm - target).abs();
            let bpm = if error(low) < error(high) { low } else { high };
            if tempos.last().is_none_or(|&(_, prev)| prev != bpm) {
                tempos.push(((pair[0] * 480.0).round() as u64, bpm));
            }
            elapsed += amount / bpm;
        }
        Ok(InferredPlayback {
            lead_in_ms: lead_in,
            tempos,
        })
    }
}

#[cfg(test)]
#[path = "../../tests/quantization/playback.rs"]
mod tests;
