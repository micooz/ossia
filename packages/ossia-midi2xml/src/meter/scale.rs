//! Compare decoded pulse levels using activation contrast and performed subdivisions.

use crate::{PulseCandidates, PulseTrack};
use ossia_types::{BEAT_THIS_FPS, BEAT_THIS_NORMAL_VIEW};

const WINDOW: usize = 8;

struct Candidate {
    division: usize,
    phase: usize,
    contrast: f64,
}

// Compare the same pulses across views around the recording's natural
// speed. The outermost time stretches can change the perceived beat level.
pub(super) fn peaks(time: f64, channel: usize, views: &[Vec<[f32; 2]>]) -> [f64; 3] {
    let frame = (time * BEAT_THIS_FPS).round_ties_even() as usize;
    std::array::from_fn(|i| {
        let view = &views[BEAT_THIS_NORMAL_VIEW + i - 1];
        let start = frame.saturating_sub(2).min(view.len());
        let end = frame.saturating_add(3).min(view.len());
        let peak = view[start..end]
            .iter()
            .map(|x| x[channel])
            .fold(f32::NEG_INFINITY, f32::max);
        1.0 / (1.0 + (-f64::from(peak)).exp())
    })
}

pub(super) fn near(times: &[f64], time: f64, tolerance: f64) -> bool {
    times
        .get(times.partition_point(|&t| t < time - tolerance))
        .is_some_and(|&t| t <= time + tolerance)
}

// A denser decoder must preserve the slower pulses and explain recurring
// downbeats between them. Uniformly faster subdivisions alone are ambiguous.
fn finer(
    slow: &PulseTrack,
    fast: &PulseTrack,
    attacks: &[f64],
    views: &[Vec<[f32; 2]>],
) -> Option<f64> {
    let ratio = fast.beats.len() as f64 / slow.beats.len() as f64;
    if ![2.0, 3.0].iter().any(|d| (ratio - d).abs() < 0.125)
        || fast.downbeats.len() < WINDOW
        || fast.downbeats.windows(2).any(|p| p[0] >= p[1])
    {
        return None;
    }
    let supported = |t, channel| {
        let p = peaks(t, channel, views);
        p[1] > 0.5 && (p[0] > 0.5 || p[2] > 0.5)
    };
    let aligned = slow
        .beats
        .iter()
        .filter(|&&t| near(&fast.beats, t, 0.07))
        .count();
    let clear = fast
        .beats
        .iter()
        .filter(|&&t| near(attacks, t, 0.07) && supported(t, 0))
        .count();
    let additional = fast
        .downbeats
        .iter()
        .filter(|&&t| near(&fast.beats, t, 0.07) && !near(&slow.beats, t, 0.07) && supported(t, 1))
        .count();
    if aligned * 4 < slow.beats.len() * 3
        || clear * 4 < fast.beats.len() * 3
        || additional * 3 < fast.downbeats.len()
    {
        return None;
    }
    Some(clear as f64 / fast.beats.len() as f64 * additional as f64 / fast.downbeats.len() as f64)
}

fn candidate(peaks: &[[f64; 3]], division: usize) -> Option<Candidate> {
    let windows = peaks.chunks_exact(WINDOW * division);
    let count = windows.len();
    if count < 3 {
        return None;
    }
    let mut opening = [0.0; 3];
    let mut total = 0.0;
    let mut support = 0;
    for (index, window) in windows.enumerate() {
        // Each view must separate the main pulse from *every* other
        // phase. A single slow view or an isolated accent cannot win.
        let mut best = (0, 0.0);
        for offset in 0..division {
            let mut contrasts: [f64; 3] = std::array::from_fn(|view| {
                let mean = |start| {
                    window
                        .iter()
                        .skip(start)
                        .step_by(division)
                        .map(|x| x[view])
                        .sum::<f64>()
                        / WINDOW as f64
                };
                let main = mean(offset);
                let other = (0..division)
                    .filter(|&i| i != offset)
                    .map(mean)
                    .fold(0.0, f64::max);
                if main > 0.5 && other < 0.5 {
                    main - other
                } else {
                    0.0
                }
            });
            if contrasts[1] == 0.0 {
                continue;
            }
            contrasts.sort_by(f64::total_cmp);
            if contrasts[1] > best.1 {
                best = (offset, contrasts[1]);
            }
        }
        // Pool the opening windows so a single weak or displaced
        // accent cannot shift the phase throughout the piece.
        if index < 3 {
            opening[best.0] += best.1;
        }
        support += usize::from(best.1 > 0.25);
        total += best.1;
    }
    if support * 3 < count * 2 || opening.iter().sum::<f64>() == 0.0 {
        return None;
    }
    Some(Candidate {
        division,
        phase: (0..division).max_by(|&a, &b| opening[a].total_cmp(&opening[b]))?,
        contrast: total / count as f64,
    })
}

#[derive(Default)]
struct Slots {
    halves: usize,
    thirds: usize,
    mixed: bool,
}

// Count each slot once even when several voices attack together.
// Require the main beat too: syncopation alone is not evidence that
// alternating model pulses are subdivisions.
fn subdivisions(beats: &[f64], attacks: &[f64]) -> Slots {
    let mut slots = Slots::default();
    let mut straight = 0;
    let mut ternary = 0;
    let mut mixed = 0;
    for (i, pair) in beats.windows(2).enumerate() {
        let span = pair[1] - pair[0];
        let hit = |part: f64| {
            let t = pair[0] + span * part;
            let tolerance = (span / 16.0).min(0.07);
            near(attacks, t, tolerance)
        };
        if hit(0.0) {
            let half = hit(0.5);
            let third = hit(1.0 / 3.0) && hit(2.0 / 3.0);
            slots.halves += usize::from(half);
            slots.thirds += usize::from(third);
            straight += usize::from(half && !third);
            ternary += usize::from(!half && third);
        }
        if (i + 1).is_multiple_of(WINDOW) {
            // Require repeated contrast within short phrases, not a
            // transition from one stable meter to another.
            mixed += usize::from(straight >= WINDOW / 4 && ternary >= WINDOW / 4);
            straight = 0;
            ternary = 0;
        }
    }
    let windows = (beats.len() - 1) / WINDOW;
    slots.mixed = windows >= 3 && mixed * 3 >= windows * 2;
    slots
}

pub(super) fn compete(
    candidates: &PulseCandidates,
    track: &PulseTrack,
    compound: bool,
    attacks: &[f64],
    views: &[Vec<[f32; 2]>],
) -> (Option<PulseTrack>, bool) {
    let evidence: Vec<_> = track.beats.iter().map(|&t| peaks(t, 0, views)).collect();
    let best = [2, 3]
        .into_iter()
        .filter_map(|d| candidate(&evidence, d))
        .filter_map(|c| {
            let beats: Vec<_> = track
                .beats
                .iter()
                .skip(c.phase)
                .step_by(c.division)
                .copied()
                .collect();
            let n = beats.len() - 1;
            // Stay within the period range supported by the pulse decoder.
            if beats.windows(2).filter(|p| p[1] - p[0] <= 1.6).count() * 4 < n * 3 {
                return None;
            }
            let slots = subdivisions(&beats, attacks);
            let aligned = if c.division == 2 {
                slots.halves
            } else {
                slots.thirds
            };
            let score = c.contrast * aligned as f64 / n as f64;
            (aligned * 3 >= n * 2).then_some((score, beats, slots))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let faster_candidate = [&candidates.adaptive, &candidates.meter, &candidates.guarded]
        .into_iter()
        .filter_map(|other| finer(track, other, attacks, views).map(|score| (score, other)))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((score, faster)) = faster_candidate {
        if best.as_ref().is_none_or(|b| score > b.0) {
            let slots = subdivisions(&faster.beats, attacks);
            let dotted = !slots.mixed
                && slots.thirds > slots.halves
                && slots.thirds * 2 >= faster.beats.len() - 1;
            return (Some(faster.clone()), dotted);
        }
    }
    let Some((_, beats, slots)) = best else {
        // A mixture of straight beats and triplet runs can produce
        // strong ternary evidence without a change of quarter length.
        return (None, compound && !subdivisions(&track.beats, attacks).mixed);
    };
    // Weak alternating peaks can also mean that just one decoder placed
    // the intervening pulses too late. Let complete meter paths compete
    // if two other tracks recover those attacks with model support.
    let restored = |other: &PulseTrack| {
        let n = other.beats.len();
        if n.abs_diff(track.beats.len()) * 10 > track.beats.len() {
            return false;
        }
        let mut missing = 0;
        let mut supported = 0;
        for &t in &other.beats {
            if near(&beats, t, 0.07) {
                continue;
            }
            missing += 1;
            let p = peaks(t, 0, views);
            if near(attacks, t, 0.055) && p[1] > 0.5 && (p[0] > 0.5 || p[2] > 0.5) {
                supported += 1;
            }
        }
        missing * 3 >= n && supported * 4 >= 3 * missing
    };
    if super::joint::concur(&candidates.meter.beats, &candidates.guarded.beats)
        && restored(&candidates.meter)
        && restored(&candidates.guarded)
    {
        return (None, compound);
    }
    let dotted = !slots.mixed && slots.thirds > slots.halves;
    // Fast-track bar labels may now fall between beats. Preserve only
    // labels that still coincide with an actual beat.
    let downbeats = track
        .downbeats
        .iter()
        .copied()
        .filter(|t| beats.binary_search_by(|b| b.total_cmp(t)).is_ok())
        .collect();
    (Some(PulseTrack { beats, downbeats }), dotted)
}

/// Infer the note value of a simple pulse from tempo and occupied slots.
/// Simultaneous notes contribute only once to each subdivision.
pub(super) fn written_pulse(
    beats: &[f64],
    notes: &[crate::PerformanceNote],
    (count, num, den): (usize, u8, u8),
) -> (usize, u8, u8) {
    if beats.len() < 8 * count + 1 || den != 4 {
        return (count, num, den);
    }
    let mut times: Vec<_> = notes.iter().map(|n| n.start_seconds).collect();
    times.sort_by(f64::total_cmp);
    let mut dense = 0;
    let mut light = 0;
    for pair in beats.windows(2) {
        let step = pair[1] - pair[0];
        let hit = |slot: f64| near(&times, pair[0] + slot * step, (step / 12.0).min(0.055));
        if !hit(0.0) {
            continue;
        }
        let middle = hit(0.5);
        let thirds = hit(1.0 / 3.0) && hit(2.0 / 3.0);
        let quarters = hit(0.25) && hit(0.75);
        dense += usize::from(step >= 0.8 && middle && quarters);
        light += usize::from(step <= 1.0 / 3.0 && middle && !quarters && !thirds);
    }
    let n = beats.len() - 1;
    // A slow pulse with a continuous four-way subdivision can be written
    // as two quarters. A fast triple bar with binary divisions fits 3/8.
    // Keep the conventional quarter when tempo and texture disagree.
    if dense * 3 >= n * 2 {
        (count, num, 2)
    } else if count == 3 && light * 2 >= n {
        (count, num, 8)
    } else {
        (count, num, den)
    }
}
