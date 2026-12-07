//! Meter-change evidence from detected beats and downbeats.

use ossia_types::AppError;

/// Find changes in locally stable two-, three- or four-pulse bar groupings.
pub fn stable_count_changes(
    beats: &[f64],
    downbeats: &[f64],
    span: usize,
) -> Result<Vec<usize>, AppError> {
    if beats.len() < 2
        || span < 2
        || beats
            .iter()
            .chain(downbeats)
            .any(|value| !value.is_finite())
        || beats.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return Err(AppError::invalid("invalid beat or downbeat times"));
    }
    let mut marked: Vec<usize> = downbeats
        .iter()
        .map(|time| {
            let right = beats
                .partition_point(|beat| beat < time)
                .clamp(1, beats.len() - 1);
            let left = right - 1;
            if (beats[left] - time).abs() < (beats[right] - time).abs() {
                left
            } else {
                right
            }
        })
        .collect();
    marked.sort_unstable();
    marked.dedup();
    let counts: Vec<usize> = marked.windows(2).map(|pair| pair[1] - pair[0]).collect();
    if counts.len() < 2 * span {
        return Ok(Vec::new());
    }
    let mut changes = Vec::new();
    for i in span..=counts.len() - span {
        let dominant = |window: &[usize]| {
            let mut count = [0usize; 3];
            for value in window {
                if (2..=4).contains(value) {
                    count[value - 2] += 1;
                }
            }
            let index = (0..3)
                .max_by_key(|&index| (count[index], 2 - index))
                .unwrap();
            (index, count[index])
        };
        let (left, left_count) = dominant(&counts[i - span..i]);
        let (right, right_count) = dominant(&counts[i..i + span]);
        if left_count >= span - 1 && right_count >= span - 1 && left != right {
            changes.push(marked[i]);
        }
    }
    Ok(changes)
}

/// Retain meter changes supported by independent texture novelty.
pub fn corroborated_count_changes(
    candidates: &[usize],
    novelty: &[f64],
) -> Result<Vec<usize>, AppError> {
    if novelty.iter().any(|value| !value.is_finite())
        || candidates.iter().any(|index| *index >= novelty.len())
    {
        return Err(AppError::invalid("invalid meter change evidence"));
    }
    Ok(candidates
        .iter()
        .copied()
        .filter(|index| {
            novelty[index.saturating_sub(1)..(index + 2).min(novelty.len())]
                .iter()
                .any(|value| *value > 0.45)
        })
        .collect())
}

use super::subdivision::subdivision_confidence;
use crate::{PerformanceNote, PulseCandidates, PulseTrack};

/// The pulse candidate selected for meter estimation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PulseChoice {
    Adaptive,
    Meter,
    Guarded,
}

/// Select between pulse candidates using rhythmic subdivisions and missing-beat evidence.
pub fn choose_pulses(
    candidates: &PulseCandidates,
    notes: &[PerformanceNote],
) -> Result<(PulseChoice, bool), AppError> {
    let candidates = [
        (PulseChoice::Adaptive, &candidates.adaptive),
        (PulseChoice::Meter, &candidates.meter),
        (PulseChoice::Guarded, &candidates.guarded),
    ];
    if candidates.iter().any(|(_, track)| {
        track.beats.len() < 2
            || track.beats.iter().any(|beat| !beat.is_finite())
            || track.beats.windows(2).any(|pair| pair[0] >= pair[1])
    }) {
        return Err(AppError::invalid("invalid pulse candidates"));
    }
    let compound_fraction = |track: &PulseTrack| -> Result<(f64, f64), AppError> {
        let mut evidence = subdivision_confidence(&track.beats, notes)?;
        let fraction =
            evidence.iter().filter(|value| **value > 0.24).count() as f64 / evidence.len() as f64;
        evidence.sort_by(f64::total_cmp);
        let middle = evidence.len() / 2;
        let median = if evidence.len() % 2 == 0 {
            (evidence[middle - 1] + evidence[middle]) / 2.0
        } else {
            evidence[middle]
        };
        Ok((fraction, median))
    };
    let primary = &candidates[0].1.beats;
    let (fraction, median) = compound_fraction(candidates[0].1)?;
    let likely_compound = fraction >= 0.22 && median > 0.025;
    if !likely_compound {
        // The adaptive path can follow the three subdivisions of each compound
        // beat. Evaluate an independently decoded slower track on its own scale.
        let mut slower = None;
        for (choice, track) in &candidates[1..] {
            let ratio = track.beats.len() as f64 / primary.len() as f64;
            if !(0.28..=0.45).contains(&ratio) {
                continue;
            }
            let aligned = track
                .beats
                .iter()
                .filter(|time| {
                    let right = primary
                        .partition_point(|beat| beat < *time)
                        .clamp(1, primary.len() - 1);
                    (primary[right - 1] - **time)
                        .abs()
                        .min((primary[right] - **time).abs())
                        <= 0.095
                })
                .count() as f64
                / track.beats.len() as f64;
            let (fraction, median) = compound_fraction(track)?;
            if aligned >= 0.8
                && fraction >= 0.55
                && median >= 0.15
                && slower.is_none_or(|(_, best)| fraction > best)
            {
                slower = Some((*choice, fraction));
            }
        }
        if let Some((choice, _)) = slower {
            return Ok((choice, true));
        }
        return Ok((PulseChoice::Adaptive, false));
    }
    let mut selected = PulseChoice::Adaptive;
    let mut best = f64::NEG_INFINITY;
    for (choice, track) in candidates {
        let beats = &track.beats;
        if choice != PulseChoice::Adaptive {
            let aligned = primary
                .iter()
                .filter(|time| {
                    let right = beats
                        .partition_point(|beat| beat < *time)
                        .clamp(1, beats.len() - 1);
                    let left = right - 1;
                    (beats[left] - **time)
                        .abs()
                        .min((beats[right] - **time).abs())
                        <= 0.095
                })
                .count() as f64
                / primary.len() as f64;
            let ratio = primary.len() as f64 / beats.len() as f64;
            if aligned < 0.68 || !(0.80..=1.15).contains(&ratio) {
                continue;
            }
        }
        let gaps: Vec<f64> = beats.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let holes = gaps
            .iter()
            .enumerate()
            .filter(|(i, gap)| {
                let mut local: Vec<f64> = (-6..=6)
                    .map(|offset| {
                        gaps[(*i as isize + offset).clamp(0, gaps.len() as isize - 1) as usize]
                    })
                    .collect();
                local.sort_by(f64::total_cmp);
                **gap > 1.62 * local[6]
            })
            .count() as f64
            / gaps.len() as f64;
        let (compound, _) = compound_fraction(track)?;
        let score = compound
            - 1.25 * holes
            - 0.10 * (beats.len() as f64 / primary.len() as f64 - 1.0).max(0.0);
        if score > best {
            best = score;
            selected = choice;
        }
    }
    Ok((selected, true))
}

#[cfg(test)]
#[path = "../../tests/meter/selection.rs"]
mod tests;
