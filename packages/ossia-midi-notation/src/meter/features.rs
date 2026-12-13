//! Audio and note features supporting meter estimation.

use crate::{PerformanceNote, PulseTrack};
use ossia_types::AppError;

/// Peak probability within three activation frames of a pulse.
fn downbeat_peak(view: &[[f32; 2]], time: f64) -> f64 {
    let frame = (ossia_types::BEAT_THIS_FPS * time).round_ties_even() as usize;
    let start = frame.saturating_sub(3).min(view.len());
    let end = frame.saturating_add(4).min(view.len());
    let logit = view[start..end]
        .iter()
        .map(|v| v[1])
        .fold(f32::NEG_INFINITY, f32::max);
    1.0 / (1.0 + (-f64::from(logit)).exp())
}

/// Compound duple and quadruple share the same dotted-quarter pulse. Pair
/// consecutive two-pulse groups only when multiple scales repeatedly
/// distinguish the first accent from the halfway accent.
pub(super) fn paired_accents(beats: &[f64], views: &[Vec<[f32; 2]>]) -> bool {
    let pairs = beats.len() / 4;
    if pairs < 4 {
        return false;
    }
    let mut supporting = 0;
    for view in views {
        let mut contrast = 0.0;
        let mut stronger = 0;
        for group in beats.as_chunks::<4>().0 {
            let delta = downbeat_peak(view, group[0]) - downbeat_peak(view, group[2]);
            contrast += delta;
            stronger += usize::from(delta > 0.1);
        }
        let average = contrast / pairs as f64;
        if average < -0.2 {
            return false;
        }
        if average > 0.25 && stronger * 2 > pairs {
            supporting += 1;
        }
    }
    supporting >= 2
}

/// Average smoothed beat and downbeat probabilities across all model views.
pub fn meter_probabilities(views: &[Vec<[f32; 2]>]) -> Result<Vec<[f64; 2]>, AppError> {
    if views.len() != ossia_types::BEAT_THIS_SCALES.len()
        || views[0].is_empty()
        || views.iter().any(|view| {
            view.len() != views[0].len() || view.iter().flatten().any(|value| !value.is_finite())
        })
    {
        return Err(AppError::invalid("invalid beat model activations"));
    }
    let mut probabilities = vec![[0.0; 2]; views[0].len()];
    for view in views {
        for channel in 0..2 {
            let sigmoid: Vec<f64> = view
                .iter()
                .map(|row| 1.0 / (1.0 + (-(row[channel] as f64)).exp()))
                .collect();
            for (target, value) in probabilities
                .iter_mut()
                .zip(super::beat_decode::gaussian(&sigmoid, 0.8))
            {
                target[channel] += value / views.len() as f64;
            }
        }
    }
    Ok(probabilities)
}

fn median(values: &[f64]) -> f64 {
    let mut values = values.to_vec();
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[middle - 1] + values[middle]) / 2.0
    } else {
        values[middle]
    }
}

/// Extend the inferred beat sequence to the first note using its opening tempo.
pub fn opening_pulses(beats: &[f64], notes: &[PerformanceNote]) -> Result<Vec<f64>, AppError> {
    if beats.len() < 2
        || notes.is_empty()
        || beats.iter().any(|v| !v.is_finite())
        || beats.windows(2).any(|pair| pair[0] >= pair[1])
        || notes.iter().any(|note| !note.start_seconds.is_finite())
    {
        return Err(AppError::invalid("invalid opening beat evidence"));
    }
    let first_attack = notes
        .iter()
        .map(|note| note.start_seconds)
        .fold(f64::INFINITY, f64::min);
    let gaps: Vec<f64> = beats[..beats.len().min(12)]
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .collect();
    let interval = median(&gaps);
    let count = ((beats[0] - first_attack - 0.045) / interval)
        .ceil()
        .max(0.0) as usize;
    if count > 100_000 {
        return Err(AppError::invalid("too many opening pulses"));
    }
    let mut extended = Vec::with_capacity(count + beats.len());
    for index in (1..=count).rev() {
        extended.push(beats[0] - interval * index as f64);
    }
    extended.extend_from_slice(beats);
    Ok(extended)
}

/// Estimate pulse intervals with a 13-pulse median filter.
pub fn local_intervals(beats: &[f64]) -> Result<Vec<f64>, AppError> {
    if beats.len() < 2
        || beats.iter().any(|value| !value.is_finite())
        || beats.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(AppError::invalid("invalid beat times"));
    }
    let gaps: Vec<f64> = beats.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let mut centers = Vec::with_capacity(beats.len());
    for index in 0..gaps.len() {
        let window: Vec<f64> = (-6..=6)
            .map(|offset| {
                gaps[(index as isize + offset).clamp(0, gaps.len() as isize - 1) as usize]
            })
            .collect();
        centers.push(median(&window));
    }
    centers.push(*centers.last().unwrap());
    Ok(centers)
}

fn nearest(beats: &[f64], time: f64) -> usize {
    let right = beats
        .partition_point(|beat| *beat < time)
        .clamp(1, beats.len() - 1);
    let left = right - 1;
    if (beats[left] - time).abs() < (beats[right] - time).abs() {
        left
    } else {
        right
    }
}

/// Combine beat-model downbeat probabilities with symbolic note accents.
pub fn beat_likelihood(
    beats: &[f64],
    track: &PulseTrack,
    notes: &[PerformanceNote],
    probabilities: &[[f64; 2]],
) -> Result<Vec<f64>, AppError> {
    if beats.len() < 2
        || probabilities.is_empty()
        || beats.iter().chain(&track.downbeats).any(|v| !v.is_finite())
        || beats.windows(2).any(|pair| pair[0] >= pair[1])
        || probabilities
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
    {
        return Err(AppError::invalid("invalid beat likelihood inputs"));
    }
    let mut marks = vec![false; beats.len()];
    for &time in &track.downbeats {
        marks[nearest(beats, time)] = true;
    }
    Ok(beats
        .iter()
        .enumerate()
        .map(|(i, time)| {
            let frame = (ossia_types::BEAT_THIS_FPS * time)
                .round_ties_even()
                .clamp(0.0, (probabilities.len() - 1) as f64) as usize;
            let down = probabilities[frame.saturating_sub(3)..(frame + 4).min(probabilities.len())]
                .iter()
                .map(|row| row[1])
                .fold(0.0f64, f64::max)
                .clamp(0.08, 0.92);
            let audio = (down / (1.0 - down)).ln().clamp(-2.5, 2.5);
            let mut count = 0usize;
            let mut velocity = 0usize;
            let mut bass = false;
            for note in notes {
                if (note.start_seconds - time).abs() <= 0.055 {
                    count += 1;
                    velocity += usize::from(note.velocity);
                    bass |= note.pitch < 50;
                }
            }
            let accent = if count > 0 {
                0.22 * (count as f64).ln_1p()
                    + if bass { 0.45 } else { 0.0 }
                    + 0.16 * velocity as f64 / count as f64 / 127.0
            } else {
                0.0
            };
            0.70 * audio + if marks[i] { 0.34 } else { 0.0 } + accent
        })
        .collect())
}

/// Measure whether attack phases favor ternary or binary beat subdivisions.
pub fn ternary_support(beats: &[f64], notes: &[PerformanceNote]) -> Result<Vec<f64>, AppError> {
    if beats.len() < 2
        || beats.iter().any(|v| !v.is_finite())
        || beats.windows(2).any(|pair| pair[0] >= pair[1])
        || notes.iter().any(|note| !note.start_seconds.is_finite())
    {
        return Err(AppError::invalid("invalid ternary support inputs"));
    }
    let mut times: Vec<f64> = notes
        .iter()
        .map(|note| note.start_seconds)
        .filter(|time| *time >= beats[0] && *time < beats[beats.len() - 1])
        .collect();
    times.sort_by(f64::total_cmp);
    let mut support = vec![0.0; beats.len()];
    let mut distribution = vec![0.0; beats.len()];
    for (index, &time) in times.iter().enumerate() {
        if index > 0 && time - times[index - 1] <= 0.025 {
            continue;
        }
        let left = beats
            .partition_point(|beat| *beat <= time)
            .saturating_sub(1)
            .min(beats.len() - 2);
        let phase = left as f64 + (time - beats[left]) * (1.0 / (beats[left + 1] - beats[left]));
        let position = phase.fract();
        let binary = (position - (4.0 * position).round_ties_even() / 4.0).abs();
        let ternary = (position - (6.0 * position).round_ties_even() / 6.0).abs();
        let thirds = (position - (3.0 * position).round_ties_even() / 3.0).abs();
        let ternary_hit = thirds < 0.037 && binary - ternary > 0.043;
        let binary_hit = binary < 0.037 && binary - ternary < -0.043;
        let pulse = (phase as usize).min(beats.len() - 1);
        support[pulse] += f64::from(ternary_hit) - 1.1 * f64::from(binary_hit);
        distribution[pulse] += f64::from(ternary_hit) + f64::from(binary_hit);
    }
    let radius = 10.min((beats.len() - 1) / 2);
    Ok((0..beats.len())
        .map(|index| {
            let left = index.saturating_sub(radius);
            let right = (index + radius + 1).min(beats.len());
            (support[left..right].iter().sum::<f64>()
                / (3.0 + distribution[left..right].iter().sum::<f64>()))
            .clamp(-1.0, 1.0)
        })
        .collect())
}

#[cfg(test)]
#[path = "../../tests/meter/features.rs"]
mod tests;
