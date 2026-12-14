//! Resolve pulse level, bar length and phase when the decoder tracks subdivisions.

use super::{path::MeterBar, scale::peaks, MeterGrid};
use crate::{PerformanceNote, PulseCandidates, PulseTrack};
use ossia_types::AppError;

pub(super) const DIVISION_COST: f64 = 0.04;
const TOLERANCE: f64 = 0.07;

#[derive(Clone, Copy)]
struct Accent {
    played: Option<f64>,
    downbeat: f64,
}

fn accents(beats: &[f64], notes: &[PerformanceNote], views: &[Vec<[f32; 2]>]) -> Vec<Accent> {
    let mut attacks: Vec<_> = notes.iter().collect();
    attacks.sort_by(|a, b| a.start_seconds.total_cmp(&b.start_seconds));
    beats
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            let step = if i == 0 {
                beats[1] - t
            } else {
                t - beats[i - 1]
            };
            let radius = (step / 5.0).min(TOLERANCE);
            let begin = attacks.partition_point(|n| n.start_seconds < t - radius);
            let end = attacks.partition_point(|n| n.start_seconds <= t + radius);
            let chord = &attacks[begin..end];
            let played = chord.iter().map(|n| n.pitch).min().map(|low| {
                let velocity = chord.iter().map(|n| n.velocity).max().unwrap();
                // An octave of bass motion, a chord doubling and a marked
                // velocity accent each supply about one unit of contrast.
                f64::from(velocity) / 32.0 - f64::from(low) / 12.0 + (chord.len() as f64).log2()
            });
            let mut model = peaks(t, 1, views);
            model.sort_by(f64::total_cmp);
            Accent {
                played,
                downbeat: model[1],
            }
        })
        .collect()
}

struct Hypothesis {
    stride: usize,
    count: usize,
    phase: usize,
    score: f64,
}

fn support(events: &[Accent], stride: usize, count: usize, phase: usize) -> Option<Hypothesis> {
    let groups = events[phase..].chunks_exact(stride * count);
    let bars = groups.len();
    if bars < 8 {
        return None;
    }
    let mut paired = 0;
    let mut accented = 0;
    let mut level = 0;
    for bar in groups {
        let mut strongest = f64::NEG_INFINITY;
        let mut model = f64::NEG_INFINITY;
        for beat in bar.chunks_exact(stride).skip(1) {
            let Some(main) = beat[0].played else { continue };
            strongest = strongest.max(main);
            model = model.max(beat[0].downbeat);
            // Compare subdivisions away from the downbeat. A single
            // recurring bar accent cannot identify the pulse level.
            if stride > 1
                && beat[1..]
                    .iter()
                    .all(|e| e.played.is_some_and(|x| main - x > 0.5))
            {
                level += 1;
            }
        }
        if strongest.is_finite() && bar[0].played.is_some_and(|v| v - strongest > 0.5) {
            accented += 1;
            if bar[0].downbeat > 0.5 && bar[0].downbeat - model > 0.2 {
                paired += 1;
            }
        }
    }
    if accented * 4 < bars * 3 || paired * 3 < bars * 2 {
        return None;
    }
    let level_support = level as f64 / ((count - 1) * bars) as f64;
    if stride > 1 && level_support < 2.0 / 3.0 {
        return None;
    }
    Some(Hypothesis {
        stride,
        count,
        phase,
        score: paired as f64 / bars as f64 + level_support,
    })
}

pub(super) fn recurring_grid(
    track: &PulseTrack,
    notes: &[PerformanceNote],
    views: &[Vec<[f32; 2]>],
) -> Option<(PulseTrack, usize)> {
    let beats = &track.beats;
    if beats.len() < 16 {
        return None;
    }
    let evidence = accents(beats, notes, views);
    let mut best: Option<Hypothesis> = None;
    for stride in 1..=3 {
        if stride > 1
            && beats
                .windows(stride + 1)
                .filter(|w| w[stride] - w[0] > 1.6)
                .count()
                * 4
                > beats.len()
        {
            continue;
        }
        for count in 2..=4 {
            for phase in 0..stride * count {
                if let Some(h) = support(&evidence, stride, count, phase) {
                    if best.as_ref().is_none_or(|prev| h.score > prev.score) {
                        best = Some(h);
                    }
                }
            }
        }
    }
    let h = best?;
    let downbeats = beats
        .iter()
        .skip(h.phase)
        .step_by(h.stride * h.count)
        .copied()
        .collect();
    let beats = beats
        .iter()
        .skip(h.phase % h.stride)
        .step_by(h.stride)
        .copied()
        .collect();
    Some((PulseTrack { beats, downbeats }, h.stride))
}

// Later tempo changes can shift the preferred phase of the whole path.
// Accept a local anchor only with repeated agreement near the opening.
pub(super) fn opening_anchor(
    beats: &[f64],
    first: usize,
    count: usize,
    candidates: &PulseCandidates,
) -> Option<usize> {
    let confirmed = |i: usize| beats.get(i).is_some_and(|&t| corroborated(t, candidates));
    let mut phases = (first..first + count)
        .filter(|&i| confirmed(i) && (1..4).filter(|j| confirmed(i + j * count)).count() >= 2);
    let first = phases.next()?;
    phases.next().is_none().then_some(first)
}

// Score alternative paths against the same performed attacks. Distances
// are fractions of a pulse. Prefer simpler divisions at equal error.
pub(super) fn fit(grid: &MeterGrid, times: &[f64]) -> Result<f64, AppError> {
    let mut loss = 0.0;
    for &time in times {
        let q = grid.grid.position(time)?;
        let distance = (q - q.round()).abs();
        loss += distance
            .min((0.5 - distance).abs())
            .min((0.25 - distance).abs() + DIVISION_COST)
            .min((1.0 / 3.0 - distance).abs() + DIVISION_COST);
    }
    Ok(loss / times.len() as f64)
}

// Match each pulse at most once, even during a trill.
fn matches(a: impl Iterator<Item = f64>, b: &[f64]) -> usize {
    let mut index = 0;
    let mut matched = 0;
    for t in a {
        while index < b.len() && b[index] < t - TOLERANCE {
            index += 1;
        }
        if index < b.len() && b[index] <= t + TOLERANCE {
            index += 1;
            matched += 1;
        }
    }
    matched
}

pub(super) fn concur(a: &[f64], b: &[f64]) -> bool {
    matches(a.iter().copied(), b) * 5 >= a.len().max(b.len()) * 4
}

fn corroborated(t: f64, candidates: &PulseCandidates) -> bool {
    [&candidates.adaptive, &candidates.guarded, &candidates.meter]
        .iter()
        .filter(|track| track.downbeats.iter().any(|d| (d - t).abs() <= TOLERANCE))
        .count()
        >= 2
}

pub(super) struct Support {
    pub opening: usize,
    pub agreement: f64,
}

impl Support {
    pub fn measure(beats: &[f64], bars: &[MeterBar], tracks: &PulseCandidates) -> Self {
        let starts = bars.iter().map(|bar| beats[bar.pulse]);
        let opening = starts
            .clone()
            .take(4)
            .filter(|&t| corroborated(t, tracks))
            .count();
        let mut score = 0.0;
        for track in [&tracks.adaptive, &tracks.guarded, &tracks.meter] {
            let marks = &track.downbeats;
            let matched = matches(starts.clone(), marks);
            score += 2.0 * matched as f64 / (marks.len() + bars.len()) as f64;
        }
        Self {
            opening,
            agreement: score / 3.0,
        }
    }
}
