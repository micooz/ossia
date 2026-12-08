//! Mapping performance-time notes onto a detected notation grid.

use ossia_types::AppError;

/// Monotonically increasing audio and score positions at detected pulses.
#[derive(Debug, Clone)]
pub struct NotationGrid {
    seconds: Vec<f64>,
    quarters: Vec<f64>,
}

impl NotationGrid {
    /// Tempo changes implied by consecutive grid positions, at 480 ticks per quarter.
    pub fn tempos(&self) -> Vec<(u64, f64)> {
        let mut result: Vec<(u64, f64)> = Vec::new();
        for index in 0..self.seconds.len() - 1 {
            let tick = (self.quarters[index].max(0.0) * 480.0).round() as u64;
            let bpm = 60.0 * (self.quarters[index + 1] - self.quarters[index])
                / (self.seconds[index + 1] - self.seconds[index]);
            if let Some(last) = result.last_mut().filter(|last| last.0 == tick) {
                last.1 = bpm;
            } else if result
                .last()
                .is_none_or(|last| (last.1 - bpm).abs() > 0.0001)
            {
                result.push((tick, bpm));
            }
        }
        if result[0].0 != 0 {
            result.insert(0, (0, result[0].1));
        }
        result
    }
    /// Create a grid from matching times in seconds and quarter-note positions.
    pub fn new(seconds: Vec<f64>, quarters: Vec<f64>) -> Result<Self, AppError> {
        if seconds.len() < 2
            || seconds.len() != quarters.len()
            || seconds
                .iter()
                .chain(&quarters)
                .any(|value| !value.is_finite())
            || seconds.windows(2).any(|pair| pair[0] >= pair[1])
            || quarters.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(AppError::invalid(
                "notation grid must have increasing finite positions",
            ));
        }
        Ok(Self { seconds, quarters })
    }

    /// Map a performance time to a score position, extrapolating at the ends.
    pub fn position(&self, seconds: f64) -> Result<f64, AppError> {
        if !seconds.is_finite() {
            return Err(AppError::invalid("performance time must be finite"));
        }
        let right = self.seconds.partition_point(|value| *value < seconds);
        let left = right.saturating_sub(1).min(self.seconds.len() - 2);
        Ok(self.quarters[left]
            + (seconds - self.seconds[left]) * (self.quarters[left + 1] - self.quarters[left])
                / (self.seconds[left + 1] - self.seconds[left]))
    }

    /// Shift score position zero to the supplied performance time without changing tempo.
    pub fn anchored_at(&self, seconds: f64) -> Result<Self, AppError> {
        if seconds < 0.0 {
            return Err(AppError::invalid("score start time must be non-negative"));
        }
        let offset = self.position(seconds)?;
        Self::new(
            self.seconds.clone(),
            self.quarters.iter().map(|q| q - offset).collect(),
        )
    }
}

/// One note with performance time in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerformanceNote {
    pub pitch: u8,
    pub velocity: u8,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

/// One quantized note, expressed in ticks at 480 ticks per quarter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizedNote {
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub end_tick: u64,
}

/// Quantized notes and the number of attacks affected by grid collisions or clamping.
#[derive(Debug)]
pub struct QuantizedNotes {
    pub notes: Vec<QuantizedNote>,
    pub collisions: usize,
    pub clamped_onsets: usize,
    /// Same-pitch notes shortened by a later attack.
    pub truncated: usize,
}

/// Infer written melody durations across short articulation gaps.
///
/// Leaves overlapping neighborhoods untouched and returns the number of inferred ends.
pub fn simplify_melody_gaps(notes: &mut [QuantizedNote]) -> usize {
    notes.sort_by_key(|note| note.start_tick);
    let mut inferred = 0;
    let mut previous_end = 0;
    for index in 0..notes.len().saturating_sub(1) {
        if index > 0 {
            previous_end = previous_end.max(notes[index - 1].end_tick);
        }
        if previous_end > notes[index].start_tick
            || notes[index].end_tick > notes[index + 1].start_tick
            || (index + 2 < notes.len() && notes[index + 1].end_tick > notes[index + 2].start_tick)
        {
            continue;
        }
        let next = notes[index + 1].start_tick;
        let note = &mut notes[index];
        let gap = next - note.end_tick;
        let duration = note.end_tick - note.start_tick;
        if gap > 0 && gap <= 240 && duration >= gap {
            note.end_tick = next;
            inferred += 1;
        }
    }
    inferred
}

/// Quantize notes, refining the grid when it preserves more equal-pitch attacks.
pub fn quantize_notes(
    grid: &NotationGrid,
    notes: &[PerformanceNote],
) -> Result<QuantizedNotes, AppError> {
    let mut best = quantize_on_grid(grid, notes, 120)?;
    for step in [60, 30, 15] {
        if best.collisions == 0 {
            break;
        }
        let finer = quantize_on_grid(grid, notes, step)?;
        if finer.collisions < best.collisions {
            best = finer;
        }
    }
    Ok(best)
}

fn quantize_on_grid(
    grid: &NotationGrid,
    notes: &[PerformanceNote],
    step: u64,
) -> Result<QuantizedNotes, AppError> {
    let mut input = notes.to_vec();
    if input.iter().any(|note| {
        note.pitch > 127
            || note.velocity == 0
            || note.velocity > 127
            || !note.start_seconds.is_finite()
            || !note.end_seconds.is_finite()
            || note.start_seconds < 0.0
            || note.end_seconds <= note.start_seconds
    }) {
        return Err(AppError::invalid("invalid performance note"));
    }
    input.sort_by(|a, b| a.start_seconds.total_cmp(&b.start_seconds));
    let mut by_pitch: Vec<Vec<QuantizedNote>> = vec![Vec::new(); 128];
    let mut clamped_onsets = 0;
    for note in input {
        let units = 480.0 / step as f64;
        let position = (grid.position(note.start_seconds)? * units).round_ties_even();
        let end = (grid.position(note.end_seconds)? * units).round_ties_even();
        if position > (u64::MAX / step) as f64 || end > (u64::MAX / step) as f64 {
            return Err(AppError::invalid("quantized note time is too large"));
        }
        clamped_onsets += usize::from(position < 0.0);
        let start_tick = (position.max(0.0) as u64)
            .checked_mul(step)
            .ok_or_else(|| AppError::invalid("quantized note time is too large"))?;
        let end_tick = (end.max(0.0) as u64)
            .checked_mul(step)
            .ok_or_else(|| AppError::invalid("quantized note time is too large"))?
            .max(
                start_tick
                    .checked_add(step)
                    .ok_or_else(|| AppError::invalid("quantized note time is too large"))?,
            );
        by_pitch[note.pitch as usize].push(QuantizedNote {
            pitch: note.pitch,
            velocity: note.velocity,
            start_tick,
            end_tick,
        });
    }
    let mut result = Vec::with_capacity(notes.len());
    let mut collisions = 0;
    let mut truncated = 0;
    for pitch in by_pitch {
        for (index, note) in pitch.iter().enumerate() {
            let mut note = *note;
            if let Some(next) = pitch.get(index + 1) {
                truncated += usize::from(
                    note.end_tick > next.start_tick && note.start_tick < next.start_tick,
                );
                note.end_tick = note.end_tick.min(next.start_tick);
            }
            if note.end_tick <= note.start_tick {
                collisions += 1;
            } else {
                result.push(note);
            }
        }
    }
    Ok(QuantizedNotes {
        notes: result,
        collisions,
        clamped_onsets,
        truncated,
    })
}

#[cfg(test)]
#[path = "../tests/quantization.rs"]
mod tests;
