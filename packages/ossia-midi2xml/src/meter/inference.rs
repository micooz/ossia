//! Integrate pulse candidates and symbolic evidence into a meter grid.

use super::joint::{self, Support};
use super::{
    beat_likelihood, boundary_strength, build_meter_grid, choose_pulses,
    corroborated_count_changes, local_intervals, meter_probabilities, meter_weights,
    opening_pulses, persistent_switches, section_weights, solve_meter_path, stable_count_changes,
    subdivision_confidence, ternary_support, MeterEvidence, MeterGrid, PulseChoice, METERS,
};
use super::{continuity, segments};
use crate::{PerformanceNote, PulseCandidates, PulseTrack};
use ossia_types::AppError;

fn nearest(beats: &[f64], time: f64) -> usize {
    let right = beats
        .partition_point(|v| *v < time)
        .clamp(1, beats.len() - 1);
    if (beats[right - 1] - time).abs() < (beats[right] - time).abs() {
        right - 1
    } else {
        right
    }
}

/// Infer the beat-to-notation grid and meter changes from model and MIDI evidence.
pub fn infer_meter_grid(
    candidates: &PulseCandidates,
    notes: &[PerformanceNote],
    views: &[Vec<[f32; 2]>],
) -> Result<MeterGrid, AppError> {
    let (choice, compound) = choose_pulses(candidates, notes)?;
    let track = match choice {
        PulseChoice::Adaptive => &candidates.adaptive,
        PulseChoice::Meter => &candidates.meter,
        PulseChoice::Guarded => &candidates.guarded,
    };
    let probabilities = meter_probabilities(views)?;
    let mut times: Vec<_> = notes.iter().map(|n| n.start_seconds).collect();
    times.sort_by(f64::total_cmp);
    let regular = super::accents::regular_track(track, candidates, &times)?;
    let (alternative, compound) = match regular {
        Some((track, dotted)) => (Some(track), dotted),
        None => super::scale::compete(candidates, track, compound, &times, views),
    };
    // A periodic accent can also mark a phrase spanning multiple bars.
    // Keep pulse corrections already supported by the performed divisions
    // and activation contrast before considering a different decoder.
    let (alternative, compound) = match alternative {
        Some(resolved) => (Some(resolved), compound),
        None => match joint::consensus(track, candidates, &times, &probabilities) {
            Some((resolved, dotted)) => (Some(resolved), dotted || compound),
            None => (None, compound),
        },
    };
    let track = alternative.as_ref().unwrap_or(track);
    // Keep established level corrections and sustained changes of meter.
    let stable = alternative.is_none()
        && stable_count_changes(&track.beats, &track.downbeats, 8)?.is_empty();
    let recurring = if stable {
        joint::recurring_grid(track, notes, views)
    } else {
        None
    };
    let (track, compound) = match &recurring {
        Some((resolved, stride)) => (resolved, *stride == 3 || (*stride == 1 && compound)),
        None => (track, compound),
    };
    let solve = |track: &PulseTrack| {
        let solve_beats = |path: &PulseTrack| {
            solve_track(
                path,
                compound,
                notes,
                views,
                &probabilities,
                &times,
                candidates,
            )
        };
        let mut best = solve_beats(track)?;
        for repaired in [
            continuity::fill_gaps(&track.beats, candidates, &times),
            segments::propose(track, candidates, &times, views),
        ]
        .into_iter()
        .flatten()
        {
            let candidate = PulseTrack {
                beats: repaired,
                downbeats: track.downbeats.clone(),
            };
            if let Ok(proposal) = solve_beats(&candidate) {
                // Count removed pulses too. Opposite level changes can cancel
                // in the total length without being an isolated missing beat.
                let removed = track
                    .beats
                    .iter()
                    .filter(|t| {
                        candidate
                            .beats
                            .binary_search_by(|x| x.total_cmp(t))
                            .is_err()
                    })
                    .count();
                let edits = candidate.beats.len() + 2 * removed - track.beats.len();
                if proposal.1.preserves_bars(&best.1, edits) {
                    best = proposal;
                }
            }
        }
        Ok::<_, AppError>(best)
    };
    let (mut meter, support) = solve(track)?;
    if !compound
        && stable
        && recurring.is_none()
        && choice == PulseChoice::Adaptive
        && meter.signatures.len() == 1
        && track.beats.len() >= 32
        && joint::concur(&candidates.meter.beats, &candidates.guarded.beats)
    {
        // Compare complete grids, including each candidate's pickup.
        // A cleaner pulse sequence alone cannot justify a new meter.
        let base = joint::fit(&meter, &times)?;
        let initial = meter.signatures[0];
        let mut best = base - 0.003;
        for other in [&candidates.meter, &candidates.guarded] {
            let ratio = other.beats.len() as f64 / track.beats.len() as f64;
            if !(0.8..=1.2).contains(&ratio) || other.beats == track.beats {
                continue;
            }
            // A competing track may not span a complete bar of the
            // performance. Keep the valid path in that case.
            let Ok((candidate, evidence)) = solve(other) else {
                continue;
            };
            if candidate.signatures.len() != 1
                || evidence.opening < support.opening.max(3)
                || evidence.agreement + 0.1 < support.agreement
            {
                continue;
            }
            let loss = joint::fit(&candidate, &times)?;
            // Rewriting an unchanged pulse as a half or eighth note preserves
            // the bar grouping. Only regrouping needs additional bar support.
            if candidate.signatures[0].numerator != initial.numerator
                && (evidence.agreement <= support.agreement || loss * 2.0 > base)
            {
                continue;
            }
            // One extra subdivision costs the same as losing all bar support.
            let cost = loss + joint::DIVISION_COST * (support.agreement - evidence.agreement);
            if cost < best {
                meter = candidate;
                best = cost;
            }
        }
    }
    Ok(meter)
}

fn solve_track(
    track: &PulseTrack,
    compound: bool,
    notes: &[PerformanceNote],
    views: &[Vec<[f32; 2]>],
    probabilities: &[[f64; 2]],
    times: &[f64],
    candidates: &PulseCandidates,
) -> Result<(MeterGrid, Support), AppError> {
    let beats = opening_pulses(&track.beats, notes)?;
    let local = local_intervals(&beats)?;
    let mut strong = beat_likelihood(&beats, track, notes, probabilities)?;
    let attack = subdivision_confidence(&beats, notes)?;
    let phase = ternary_support(&beats, notes)?;
    let cue: Vec<_> = attack
        .iter()
        .zip(phase)
        .map(|(a, p)| {
            let v = (0.62 * a + 0.38 * p).clamp(-1.0, 1.0);
            if compound {
                (0.40 + 0.56 * v).clamp(-1.0, 1.0)
            } else {
                v
            }
        })
        .collect();
    let mut marks: Vec<_> = track
        .downbeats
        .iter()
        .map(|&t| nearest(&beats, t))
        .collect();
    marks.sort_unstable();
    marks.dedup();
    let mut counts = [0usize; 5];
    for pair in marks.windows(2) {
        let gap = pair[1] - pair[0];
        if gap < counts.len() {
            counts[gap] += 1;
        }
    }
    let dominant = (2..=4).max_by_key(|&i| (counts[i], 4 - i)).unwrap();
    let trusted = marks.len() >= 9 && counts[dominant] as f64 / (marks.len() - 1) as f64 >= 0.72;
    let mut changes = if compound {
        Vec::new()
    } else {
        stable_count_changes(&beats, &track.downbeats, 8)?
    };
    if !changes.is_empty() {
        changes = corroborated_count_changes(&changes, &boundary_strength(&beats, notes)?)?;
    }
    let mut templates = if compound {
        vec![0, 3, 4]
    } else {
        vec![0, 1, 2]
    };
    let first_attack = notes
        .iter()
        .map(|n| n.start_seconds)
        .fold(f64::INFINITY, f64::min);
    let last_attack = notes
        .iter()
        .map(|n| n.start_seconds)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut first = nearest(&beats, first_attack);
    if first > 0 && beats[first] > first_attack + 0.17 * local[first] {
        first -= 1;
    }
    let last = (first + 2)
        .max(beats.partition_point(|t| *t < last_attack))
        .min(beats.len() - 1);
    // An isolated early detection can otherwise anchor the entire piece
    // to the pickup. Require a stronger onset and three agreeing bars.
    if trusted
        && marks[0] >= first
        && marks[1] < first + dominant
        && marks[1..5].windows(2).all(|w| w[1] - w[0] == dominant)
        && strong[marks[0]] < 0.0
        && strong[marks[1]] > 0.0
    {
        marks.remove(0);
    }
    let accents = if !compound && last >= first + 4 * continuity::ACCENT_BARS {
        continuity::accent_changes(&beats, notes, views, candidates, first, last)
    } else {
        Vec::new()
    };
    let mut anchor = None;
    let mut extra_pulse = vec![false; beats.len()];
    if trusted && !compound && changes.is_empty() && accents.is_empty() {
        templates = vec![dominant - 2];
        // A single overlong bar can change the phase of every following
        // downbeat. Require three regular bars on each side of the gap.
        for group in marks.windows(8) {
            if group[4] - group[3] == dominant + 1
                && group[..4]
                    .windows(2)
                    .chain(group[4..].windows(2))
                    .all(|w| w[1] - w[0] == dominant)
            {
                // Keep the pulse count when every position has an actual attack.
                extra_pulse[group[4]] = beats[group[3] + 1..=group[4]].iter().any(|t| {
                    !notes
                        .iter()
                        .any(|note| (note.start_seconds - t).abs() <= 0.055)
                });
            }
        }
        for &i in &marks {
            strong[i] += 1.8;
        }
        if marks[0] >= first && marks[0] <= first + dominant {
            anchor = Some(marks[0]);
        }
    }
    if templates.len() == 1 {
        continuity::bridges(
            &beats,
            times,
            candidates,
            dominant,
            &mut extra_pulse,
            &mut strong,
        );
    }
    let turns = if compound {
        segments::compound_turns(&beats, times, views)
    } else {
        Vec::new()
    };
    let regular_compound = compound
        && trusted
        && counts[dominant] * 10 >= (marks.len() - 1) * 9
        && marks[0] >= first
        && marks[0] <= first + dominant
        && cue.iter().filter(|v| **v > 0.5).count() * 2 > cue.len()
        && stable_count_changes(&beats, &track.downbeats, 8)?.is_empty();
    let paired = regular_compound
        && dominant == 2
        && super::features::paired_accents(&beats[marks[0]..], views);
    let stable_compound = regular_compound && (dominant > 2 || paired);
    if stable_compound {
        let count = if paired { 4 } else { dominant };
        templates = vec![count + 1];
        anchor = Some(marks[0]);
    }
    let n = beats.len();
    let mut cadence = vec![[0.0; METERS.len()]; n];
    let mut boundary = vec![0.0; n];
    let mut allowed = vec![false; n];
    let mut required = vec![false; n];
    let mut arrivals = vec![0; n];
    let allow_changes =
        (compound && !stable_compound) || !changes.is_empty() || !accents.is_empty();
    let switch_cost = if compound { 4.1 } else { 5.0 };
    if compound && !stable_compound {
        let empty = MeterEvidence {
            times: &beats,
            strength: &strong,
            subdivision: &cue,
            local_interval: &local,
            first,
            last,
            templates: &templates,
            first_anchor: anchor,
            allow_changes,
            switch_cost,
            cadence: &cadence,
            boundary: &boundary,
            allowed: &vec![true; n],
            required: &required,
            extra_pulse: &extra_pulse,
            arrivals: &arrivals,
        };
        let (original, _) = solve_meter_path(&empty)?;
        let (_, energy) = meter_weights(&beats, notes, 4.0)?;
        let novelty = boundary_strength(&beats, notes)?;
        let (bonus, landmarks) = section_weights(&energy, &novelty)?;
        cadence = bonus;
        for &i in &landmarks {
            allowed[i] = true;
        }
        for pair in original.windows(2) {
            let index = pair[1].pulse;
            if pair[0].template != pair[1].template
                && landmarks.iter().all(|i| i.abs_diff(index) > 6)
            {
                allowed[index] = true;
            }
        }
        (required, arrivals) = persistent_switches(&energy, &landmarks)?;
        boundary = novelty.iter().map(|x| 7.0 * x).collect();
    } else {
        // Reward the supported grouping on each side of the boundary.
        // The path can decline a switch if it cannot place it consistently.
        for (i, before, after) in accents {
            allowed[i] = true;
            boundary[i] = switch_cost;
            for row in &mut cadence[i - before * continuity::ACCENT_BARS..i] {
                row[before - 2] = 1.0;
            }
            for row in &mut cadence[i..i + after * continuity::ACCENT_BARS] {
                row[after - 2] = 1.0;
            }
        }
        for index in changes {
            allowed[index] = true;
        }
    }
    let input = MeterEvidence {
        times: &beats,
        strength: &strong,
        subdivision: &cue,
        local_interval: &local,
        first,
        last,
        templates: &templates,
        first_anchor: anchor,
        allow_changes,
        switch_cost,
        cadence: &cadence,
        boundary: &boundary,
        allowed: &allowed,
        required: &required,
        extra_pulse: &extra_pulse,
        arrivals: &arrivals,
    };
    let (mut bars, _) = solve_meter_path(&input)?;
    if allow_changes {
        continuity::stabilize(&mut bars, &input, notes, views);
    }
    if !turns.is_empty() {
        segments::reconsider(&input, &mut bars, &turns);
    }
    let mut support = Support::measure(&beats, &bars, candidates);
    if anchor.is_none() && !allow_changes {
        let template = bars[0].template;
        if let Some(start) = joint::opening_anchor(&beats, first, METERS[template].0, candidates) {
            if start != bars[0].pulse && start + METERS[template].0 <= last {
                let anchored = MeterEvidence {
                    first_anchor: Some(start),
                    templates: &[template],
                    ..input
                };
                let proposed = solve_meter_path(&anchored)?.0;
                let evidence = Support::measure(&beats, &proposed, candidates);
                // Give each corroborated opening bar one extra vote. A
                // pickup must not move an otherwise well-supported path.
                if evidence.opening > support.opening
                    && evidence.agreement
                        + (evidence.opening - support.opening) as f64 / bars.len() as f64
                        >= support.agreement
                {
                    support = evidence;
                    bars = proposed;
                }
            }
        }
    }
    segments::written_clock(&mut bars, &beats, times, candidates);
    let mut meter = build_meter_grid(&beats, &bars, notes)?;
    // Pair only complete groups. Keep the original opening tempo and pickup
    // instead of interpolating them again across twice as many beats.
    if bars[0].pulse < first + 2 && super::accents::pair_simple_bars(&bars, &beats, times, views) {
        meter.signatures[0].numerator = 4;
        // The intervening two-beat marks are now midpoints, not bar starts.
        let paired: Vec<_> = bars.into_iter().step_by(2).collect();
        support = Support::measure(&beats, &paired, candidates);
    }
    Ok((meter, support))
}

#[cfg(test)]
#[path = "../../tests/meter/inference.rs"]
mod tests;
