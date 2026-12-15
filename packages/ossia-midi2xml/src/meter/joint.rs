//! Resolve pulse level, bar length and phase when the decoder tracks subdivisions.

use super::{
    path::MeterBar,
    scale::{near, peaks},
    MeterGrid,
};
use crate::{PerformanceNote, PulseCandidates, PulseTrack};
use ossia_types::AppError;

pub(super) const DIVISION_COST: f64 = 0.04;
const TOLERANCE: f64 = 0.07;

#[derive(Clone, Copy)]
pub(super) struct Accent {
    pub(super) played: Option<f64>,
    pub(super) downbeat: f64,
}

pub(super) fn accents(
    beats: &[f64],
    notes: &[PerformanceNote],
    views: &[Vec<[f32; 2]>],
) -> Vec<Accent> {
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
    let unit = grid.signatures[0].beat_ticks() as f64 / 480.0;
    let mut loss = 0.0;
    for &time in times {
        let q = grid.grid.position(time)? / unit;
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

pub(super) fn corroborated(t: f64, candidates: &PulseCandidates) -> bool {
    [&candidates.adaptive, &candidates.guarded, &candidates.meter]
        .iter()
        .filter(|track| track.downbeats.iter().any(|d| (d - t).abs() <= TOLERANCE))
        .count()
        >= 2
}

pub(super) struct Support {
    pub opening: usize,
    pub agreement: f64,
    per_track: [f64; 3],
}

impl Support {
    pub fn measure(beats: &[f64], bars: &[MeterBar], tracks: &PulseCandidates) -> Self {
        let starts = bars.iter().map(|bar| beats[bar.pulse]);
        let opening = starts
            .clone()
            .take(4)
            .filter(|&t| corroborated(t, tracks))
            .count();
        let per_track = [&tracks.adaptive, &tracks.guarded, &tracks.meter].map(|track| {
            let marks = &track.downbeats;
            let matched = matches(starts.clone(), marks);
            2.0 * matched as f64 / (marks.len() + bars.len()) as f64
        });
        Self {
            opening,
            agreement: per_track.iter().sum::<f64>() / 3.0,
            per_track,
        }
    }

    /// Restoring pulses should also preserve the surrounding bar structure.
    pub fn preserves_bars(&self, baseline: &Self, gap_count: usize) -> bool {
        let consensus = self.per_track.iter().filter(|&&f| f >= 0.9).count() >= 2;
        let support = self
            .per_track
            .iter()
            .zip(baseline.per_track)
            .filter(|(a, b)| **a >= *b)
            .count();
        self.agreement >= baseline.agreement
            && (consensus || support == 3 || (gap_count == 1 && support >= 2))
    }
}

/// Estimate period and phase from multiple independent four-bar windows.
/// Competing phases include the midpoint of a possible four-beat bar.
struct Cycle {
    count: usize,
    phase: usize,
    confidence: f64,
}

fn cycle(track: &PulseTrack, probabilities: &[[f64; 2]]) -> Option<Cycle> {
    let levels: Vec<_> = track
        .beats
        .iter()
        .map(|&time| {
            let frame = (time * ossia_types::BEAT_THIS_FPS).round() as usize;
            let start = frame.saturating_sub(2).min(probabilities.len());
            let end = frame.saturating_add(3).min(probabilities.len());
            probabilities[start..end]
                .iter()
                .map(|p| p[1])
                .fold(0.0, f64::max)
        })
        .collect();
    let mut best: Option<Cycle> = None;
    for count in 2..=4 {
        let windows = levels.chunks_exact(count * 4);
        let n = windows.len();
        if n < 3 {
            continue;
        }
        let mut votes = [0; 4];
        let mut first = None;
        for (index, window) in windows.enumerate() {
            let mut mean = [0.0; 4];
            for (i, &value) in window.iter().enumerate() {
                mean[i % count] += value / 4.0;
            }
            let phase = (0..count).max_by(|&a, &b| mean[a].total_cmp(&mean[b]))?;
            let lead = mean[phase];
            mean[phase] = 0.0;
            let other = mean.into_iter().fold(0.0, f64::max);
            if lead >= 0.35 && lead - other > 0.20 {
                votes[phase] += 1;
                if index == 0 {
                    first = Some(phase);
                }
            }
        }
        let Some(phase) = first else {
            continue;
        };
        let confidence = votes[phase] as f64 / n as f64;
        if best.as_ref().is_none_or(|b| confidence > b.confidence) {
            best = Some(Cycle {
                count,
                phase,
                confidence,
            });
        }
    }
    best
}

/// A decoder may follow subdivisions or drift off the played pulse. Compare
/// its timing with an independent meter path before choosing a bar phase.
pub(super) fn consensus(
    primary: &PulseTrack,
    candidates: &PulseCandidates,
    times: &[f64],
    probabilities: &[[f64; 2]],
) -> Option<(PulseTrack, bool)> {
    // A clear cycle on the original path vetoes slower alternatives that
    // would swallow genuine downbeats (e.g. a sparse accompaniment).
    if primary.beats.len() < 24
        || cycle(primary, probabilities).is_some_and(|c| c.confidence >= 0.75)
    {
        return None;
    }
    let on_attack = |t: f64| near(times, t, 0.055);
    let coverage = |b: &[f64]| b.iter().filter(|&&t| on_attack(t)).count() as f64 / b.len() as f64;
    let base = coverage(&primary.beats);
    for track in [&candidates.meter, &candidates.guarded] {
        if track.beats == primary.beats || track.beats.len() < 24 {
            continue;
        }
        let supported = coverage(&track.beats);
        if supported < 0.8 {
            continue;
        }
        let ratio = primary.beats.len() as f64 / track.beats.len() as f64;
        let division = ratio.round() as usize;
        if !(1..=3).contains(&division) || (ratio - division as f64).abs() > 0.2 {
            continue;
        }
        // Phase can slip through an expressive tempo change. Compare the
        // actual timestamps of common pulses and bar starts in that case.
        if division > 1
            && track.downbeats.len() >= 8
            && supported >= base + 0.1
            && matches(track.beats.iter().copied(), &primary.beats) * 5 >= track.beats.len() * 4
            && matches(track.downbeats.iter().copied(), &primary.downbeats) * 5
                >= track.downbeats.len() * 4
        {
            return Some((track.clone(), division == 3));
        }
        let Some(c) = cycle(track, probabilities) else {
            continue;
        };
        if c.confidence < 0.75 {
            continue;
        }
        if division == 1 {
            // For two tracks at the same rate require independent agreement
            // on both the pulse positions and the bar starts.
            if supported < base + 0.1
                || !concur(&candidates.meter.beats, &candidates.guarded.beats)
                || !concur(&candidates.meter.downbeats, &candidates.guarded.downbeats)
            {
                continue;
            }
        } else {
            // A slower, strictly periodic path must explain the intervening
            // attacks at the faster decoder's actual pulse times.
            let n = track.beats.len() - 1;
            let hits = track
                .beats
                .windows(2)
                .filter(|pair| {
                    let gap = pair[1] - pair[0];
                    (0..division).all(|j| {
                        let at = pair[0] + gap * j as f64 / division as f64;
                        let tol = TOLERANCE.min(gap / (division * 4) as f64);
                        on_attack(at) && near(&primary.beats, at, tol)
                    })
                })
                .count();
            if hits * 3 < n * 2 {
                continue;
            }
        }
        let beats = track.beats.clone();
        let downbeats = beats
            .iter()
            .skip(c.phase)
            .step_by(c.count)
            .copied()
            .collect();
        return Some((PulseTrack { beats, downbeats }, division == 3));
    }
    None
}
