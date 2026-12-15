//! Select a continuous pulse level between agreed performance anchors.
use super::{
    path::MeterBar,
    scale::{near, peaks},
    MeterEvidence, METERS,
};
const PHRASE_BARS: usize = 8;
use crate::{PulseCandidates, PulseTrack};

#[derive(Clone, Copy)]
struct Edge {
    start: usize,
    step: f64,
    inserted: [f64; 2],
    count: usize,
    cost: f64,
    parent: usize,
}

fn supported(t: f64, views: &[Vec<[f32; 2]>]) -> bool {
    let mut p = peaks(t, 0, views);
    p.sort_by(f64::total_cmp);
    p[1] > 0.5
}

// The alternative must begin and end at the same performed pulses.
// Inside, the two independent decoders must agree on every subdivision.
fn alternative(
    track: &PulseTrack,
    others: &PulseCandidates,
    times: &[f64],
    views: &[Vec<[f32; 2]>],
    i: usize,
    j: usize,
) -> Option<Edge> {
    let a = track.beats[i];
    let b = track.beats[j];
    let tolerance = (0.12 * (b - a)).min(0.055);
    let window = |pulses: &[f64]| {
        let begin = pulses.partition_point(|&t| t < a - tolerance);
        let end = pulses.partition_point(|&t| t <= b + tolerance);
        begin..end
    };
    let m = &others.meter.beats[window(&others.meter.beats)];
    let g = &others.guarded.beats[window(&others.guarded.beats)];
    if m.len() != g.len() || !(2..=4).contains(&m.len()) || m.len() - 1 == j - i {
        return None;
    }
    let count = m.len() - 1;
    let step = (b - a) / count as f64;
    if !(0.16..=1.6).contains(&step) {
        return None;
    }
    let mut edge = Edge {
        start: i,
        step,
        inserted: [0.0; 2],
        count,
        cost: 0.0,
        parent: 0,
    };
    for k in 0..=count {
        let t = a + step * k as f64;
        let tol = (step * 0.15).min(0.06);
        if (m[k] - t).abs() > tol || (g[k] - t).abs() > tol {
            return None;
        }
        if k > 0 && k < count {
            let at = (m[k] + g[k]) / 2.0;
            if !near(times, at, tol) {
                return None;
            }
            edge.inserted[k - 1] = at;
            edge.cost += if supported(at, views) { 0.01 } else { 0.20 };
        }
    }
    for &t in &track.beats[i + 1..j] {
        if near(&track.downbeats, t, 0.07) || supported(t, views) {
            return None;
        }
        edge.cost += 0.04;
    }
    Some(edge)
}

/// A node retains the last interval duration so competing pulse levels
/// can meet at one timestamp. Sum log tempo changes, paying separately
/// for simulated subdivisions and discarded weak beats.
pub(super) fn propose(
    track: &PulseTrack,
    candidates: &PulseCandidates,
    times: &[f64],
    views: &[Vec<[f32; 2]>],
) -> Option<Vec<f64>> {
    let beats = &track.beats;
    if beats.len() < 24 || beats == &candidates.meter.beats || beats == &candidates.guarded.beats {
        return None;
    }
    // At most one incumbent edge plus three alternatives can end here.
    let mut paths = vec![Vec::<Edge>::new(); beats.len()];
    for j in 1..beats.len() {
        let mut edges = vec![Edge {
            start: j - 1,
            step: beats[j] - beats[j - 1],
            inserted: [0.0; 2],
            count: 1,
            cost: 0.0,
            parent: 0,
        }];
        if j + 3 < beats.len() {
            for i in j.saturating_sub(3).max(3)..j {
                if let Some(edge) = alternative(track, candidates, times, views, i, j) {
                    edges.push(edge);
                }
            }
        }
        for edge in &mut edges {
            if edge.start == 0 {
                continue;
            }
            let (parent, cost) = paths[edge.start]
                .iter()
                .enumerate()
                .map(|(index, prior)| {
                    let change = (edge.step / prior.step).ln().abs();
                    (index, prior.cost + change)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            edge.parent = parent;
            edge.cost += cost;
        }
        paths[j] = edges;
    }
    let mut j = beats.len() - 1;
    // The beginning and end each retain three unmodified intervals.
    let mut index = 0;
    let mut result = vec![beats[j]];
    let mut changed = false;
    while j > 0 {
        let edge = paths[j][index];
        changed |= edge.start + 1 != j || edge.count != 1;
        result.extend(edge.inserted[..edge.count - 1].iter().rev());
        j = edge.start;
        result.push(beats[j]);
        index = edge.parent;
    }
    result.reverse();
    changed.then_some(result)
}

/// Look for a switch in the number of dotted beats per bar. The new
/// phase needs repeated contrast on both sides and sustained ternary
/// subdivisions. A change of accent alone may simply indicate syncopation.
pub(super) fn compound_turns(
    beats: &[f64],
    times: &[f64],
    views: &[Vec<[f32; 2]>],
) -> Vec<(usize, usize, usize)> {
    if beats.len() < 5 * PHRASE_BARS + 1 {
        return vec![];
    }
    let probabilities: Vec<_> = beats
        .iter()
        .map(|&t| {
            let mut p = peaks(t, 1, views);
            p.sort_by(f64::total_cmp);
            p[1]
        })
        .collect();
    let thirds: Vec<_> = beats
        .windows(2)
        .map(|w| {
            let gap = w[1] - w[0];
            [1.0, 2.0]
                .iter()
                .all(|part| near(times, w[0] + gap * part / 3.0, (gap / 14.0).min(0.055)))
        })
        .collect();
    let strength = |i: usize, count: usize| {
        let end = i + PHRASE_BARS * count;
        if end >= beats.len() || thirds[i..end].iter().filter(|&&v| v).count() * 2 < end - i {
            return 0;
        }
        probabilities[i..end]
            .chunks_exact(count)
            .filter(|bar| {
                let other = bar[1..].iter().copied().fold(0.0, f64::max);
                bar[0] - other > 0.3
            })
            .count()
    };
    let mut out: Vec<(usize, usize, usize, usize)> = Vec::new();
    for (i, &peak) in probabilities.iter().enumerate() {
        if peak < 0.6 {
            continue;
        }
        for (before, after) in [(2, 3), (3, 2)] {
            if i < before * PHRASE_BARS {
                continue;
            }
            let left = strength(i - before * PHRASE_BARS, before);
            let right = strength(i, after);
            if left.min(right) * 4 < PHRASE_BARS * 3 {
                continue;
            }
            // The same transition can win at neighboring common multiples
            // of the two periods. Keep the best supported boundary.
            let candidate = (i, before, after, left + right);
            if let Some(last) = out.last_mut().filter(|last| i - last.0 < PHRASE_BARS * 2) {
                if candidate.3 > last.3 {
                    *last = candidate;
                }
            } else {
                out.push(candidate);
            }
        }
    }
    out.into_iter().map(|(i, a, b, _)| (i, a, b)).collect()
}

/// Re-solve an established compound path with independently supported
/// transitions. Keep any earlier phrase and previously established changes.
pub(super) fn reconsider(
    input: &MeterEvidence<'_>,
    bars: &mut Vec<MeterBar>,
    turns: &[(usize, usize, usize)],
) {
    let mut required = input.required.to_vec();
    let mut allowed = input.allowed.to_vec();
    let mut arrivals = input.arrivals.to_vec();
    let mut first = None;
    if bars.iter().any(|b| !matches!(b.template, 3 | 4)) {
        return;
    }
    for &(at, before, after) in turns {
        let Ok(pos) = bars.binary_search_by_key(&at, |b| b.pulse) else {
            continue;
        };
        if pos < PHRASE_BARS
            || bars[pos - PHRASE_BARS..=pos]
                .iter()
                .any(|b| b.template != before + 1)
        {
            continue;
        }
        if required[at] {
            continue;
        }
        required[at] = true;
        allowed[at] = true;
        arrivals[at] = after;
        first.get_or_insert(pos);
    }
    let Some(start) = first else {
        return;
    };
    // A density landmark can fall inside a bar. Let the path rejoin
    // either neighboring original barline without moving later phrases.
    let mut boundary = input.boundary.to_vec();
    for bar in &bars[start..] {
        let i = bar.pulse;
        let count = METERS[bar.template].0;
        for j in i.saturating_sub(count)..=(i + count).min(input.last) {
            if input.allowed[j] && !input.required[j] {
                allowed[i] = true;
                boundary[i] = boundary[i].max(input.boundary[j]);
            }
        }
    }
    let alt = MeterEvidence {
        boundary: &boundary,
        required: &required,
        allowed: &allowed,
        arrivals: &arrivals,
        templates: &[3, 4],
        allow_changes: true,
        first_anchor: Some(bars[0].pulse),
        ..*input
    };
    if let Ok((proposed, _)) = super::solve_meter_path(&alt) {
        if proposed.get(..start) != Some(&bars[..start]) {
            return;
        }
        let mut changes = proposed
            .windows(2)
            .filter(|w| w[0].template != w[1].template);
        for pair in bars.windows(2).filter(|w| w[0].template != w[1].template) {
            if !changes.any(|w| w[1] == pair[1]) {
                return;
            }
        }
        *bars = proposed;
    }
}

/// A change between simple and compound meter can preserve the speed of
/// the eighth notes. Only re-label a stable grouping when both phrases
/// and the intervals immediately around the downbeat support the turn.
pub(super) fn written_clock(
    bars: &mut [MeterBar],
    beats: &[f64],
    times: &[f64],
    candidates: &PulseCandidates,
) {
    const PHRASE: usize = 4;
    if bars.len() < 2 * PHRASE + 1 || bars.iter().any(|bar| bar.template != bars[0].template) {
        return;
    }
    let count = METERS[bars[0].template].0;
    if bars
        .windows(2)
        .any(|pair| pair[1].pulse - pair[0].pulse != count)
    {
        return;
    }
    let fits = |a: usize, b: usize, div: usize| {
        let n = beats[a..=b]
            .windows(2)
            .filter(|w| {
                let gap = w[1] - w[0];
                let hit = |phase: f64| near(times, w[0] + gap * phase, (gap / 14.0).min(0.055));
                let thirds = hit(1.0 / 3.0) && hit(2.0 / 3.0);
                hit(0.0)
                    && if div == 3 {
                        thirds && !hit(0.5)
                    } else {
                        hit(0.5) && !thirds
                    }
            })
            .count();
        n * 4 >= (b - a) * 3
    };
    let mut turns = vec![];
    for i in PHRASE..bars.len() - PHRASE {
        let j = bars[i].pulse;
        let before = beats[j] - beats[j - 1];
        let after = beats[j + 1] - beats[j];
        let (l, r) = if before < after { (2, 3) } else { (3, 2) };
        let error = (after * l as f64 / (before * r as f64)).ln().abs();
        if error > 0.14 || !super::joint::corroborated(beats[j], candidates) {
            continue;
        }
        if fits(bars[i - PHRASE].pulse, j, l) && fits(j, bars[i + PHRASE].pulse, r) {
            turns.push((i, l, r));
        }
    }
    if turns.is_empty() || turns.windows(2).any(|w| w[0].2 != w[1].1) {
        return;
    }
    let mut start = 0;
    let mut unit = turns[0].1;
    for &(end, _, arrival) in &turns {
        if !fits(bars[start].pulse, bars[end].pulse, unit) {
            return;
        }
        start = end;
        unit = arrival;
    }
    if !fits(bars[start].pulse, bars.last().unwrap().pulse, unit) {
        return;
    }
    let mut start = 0;
    for (end, div, _) in turns.into_iter().chain([(bars.len(), unit, unit)]) {
        for bar in &mut bars[start..end] {
            bar.template = count - 2 + if div == 3 { 3 } else { 0 };
        }
        start = end;
    }
}

#[cfg(test)]
#[path = "../../tests/meter/segments.rs"]
mod tests;
