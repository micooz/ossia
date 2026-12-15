//! Evidence spanning several bars on either side of a proposed change.
use super::{
    joint::accents,
    path::{solve_to_boundary, MeterBar},
    scale::near,
    solve_meter_path, MeterEvidence, METERS,
};
use crate::{PerformanceNote, PulseCandidates};

pub(super) const ACCENT_BARS: usize = 6;

/// Repeated bass, dynamic or chord accents may change period while the
/// overall texture stays constant. Require complete runs on both sides.
pub(super) fn accent_changes(
    beats: &[f64],
    notes: &[PerformanceNote],
    views: &[Vec<[f32; 2]>],
    candidates: &PulseCandidates,
    first: usize,
    last: usize,
) -> Vec<(usize, usize, usize)> {
    let events = accents(beats, notes, views);
    let mut peaks = Vec::new();
    for i in first..=last {
        let Some(main) = events[i].played else {
            continue;
        };
        let other = [i.checked_sub(1), Some(i + 1)]
            .into_iter()
            .flatten()
            .filter_map(|j| events.get(j)?.played)
            .max_by(f64::total_cmp);
        if other.is_some_and(|v| main - v > 1.0) {
            peaks.push(i);
        }
    }
    let mut changes = Vec::new();

    for window in peaks.windows(ACCENT_BARS * 2 + 1) {
        let point = window[ACCENT_BARS];
        let before = point - window[ACCENT_BARS - 1];
        let after = window[ACCENT_BARS + 1] - point;
        if !(2..=4).contains(&before) || !(2..=4).contains(&after) || before == after {
            continue;
        }
        let steady = |slice: &[usize], count: usize| {
            slice.windows(2).all(|w| w[1] - w[0] == count)
                && slice
                    .iter()
                    .filter(|&&j| {
                        events[j].downbeat > 0.5 || super::joint::corroborated(beats[j], candidates)
                    })
                    .count()
                    * 2
                    >= slice.len()
        };
        if steady(&window[..=ACCENT_BARS], before) && steady(&window[ACCENT_BARS..], after) {
            changes.push((point, before, after));
        }
    }
    changes
}

/// Look on both sides of a suspected slip. A gap or an unplayed detector
/// pulse is insufficient without a sustained new phase on the far side.
pub(super) fn bridges(
    beats: &[f64],
    times: &[f64],
    candidates: &PulseCandidates,
    count: usize,
    extra: &mut [bool],
    strength: &mut [f64],
) {
    let votes: Vec<_> = beats
        .iter()
        .map(|&t| {
            [&candidates.adaptive, &candidates.guarded, &candidates.meter]
                .iter()
                .filter(|track| near(&track.downbeats, t, 0.07))
                .count()
        })
        .collect();
    // Four bars need two decoder votes per bar on average and at least
    // one vote per bar of contrast over every other candidate phase.
    let width = 4 * count;
    let supports = |window: &[usize], phase: usize| {
        let sum = |k| window.iter().skip(k).step_by(count).sum::<usize>();
        let main = sum(phase);
        main >= 8 && (0..count).all(|i| i == phase || main >= sum(i) + 4)
    };
    for j in width + count..beats.len().saturating_sub(width) {
        let i = j - count - 1;
        if votes[j] < 2
            || !(0..=2).any(|k| {
                let end = (i + 1).saturating_sub(k * count);
                end >= width && supports(&votes[end - width..end], count - 1)
            })
            || !supports(&votes[j..j + width], 0)
        {
            continue;
        }
        if beats[i + 1..j].iter().any(|&t| !near(times, t, 0.055)) {
            extra[j] = true;
            for k in (j..j + width).step_by(count) {
                if votes[k] >= 2 {
                    strength[k] += 1.0;
                }
            }
        }
    }
}

/// A short return to the original meter may be a displaced accent. Check
/// interior bars against other phases before accepting the two switches.
fn unsupported(
    bars: &[MeterBar],
    beats: &[f64],
    notes: &[PerformanceNote],
    views: &[Vec<[f32; 2]>],
) -> Vec<(usize, usize)> {
    let cuts: Vec<_> = (1..bars.len())
        .filter(|&j| bars[j].template != bars[j - 1].template)
        .collect();
    if cuts.len() < 2 {
        return Vec::new();
    }
    let evidence = accents(beats, notes, views);
    let mut rejected = Vec::new();
    for pair in cuts.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        // Both neighboring runs must outlast the excursion. Equal-length
        // alternation is ambiguous and cannot authorize overlapping repairs.
        let flank = end - start + 1;
        if end - start > 4
            || start < flank
            || end + flank >= bars.len()
            || bars[start - flank..start]
                .iter()
                .chain(&bars[end..end + flank])
                .any(|b| b.template != bars[end].template)
            || METERS[bars[start].template].0 == METERS[bars[end].template].0
        {
            continue;
        }
        let mut clear = 0;
        // The entry is shared with the preceding meter and the return is
        // shared with the next one. Only interior downbeats distinguish them.
        for j in start + 1..end {
            let span = &evidence[bars[j].pulse..bars[j + 1].pulse];
            let top = span[0];
            let others = &span[1..];
            let model = others.iter().map(|x| x.downbeat).fold(0.0, f64::max);
            let played = others
                .iter()
                .filter_map(|x| x.played)
                .max_by(f64::total_cmp);
            if top.downbeat > 0.5 && top.downbeat - model > 0.2
                || top.played.zip(played).is_some_and(|(a, b)| a - b > 1.0)
            {
                clear += 1;
            }
        }
        if clear * 2 < end - start {
            rejected.push((start, end));
        }
    }
    rejected
}

/// Look for a gap of one pulse in a decoder. Keep the two bracketing
/// pulses fixed and require both alternative tracks to agree in between.
fn missing(a: f64, b: f64, candidates: &PulseCandidates) -> Option<f64> {
    let step = (b - a) / 2.0;
    let tolerance = (step * 0.15).min(0.07);
    let mut sum = 0.0;
    let mut count = 0;
    for track in [&candidates.adaptive, &candidates.meter, &candidates.guarded] {
        let index = track.beats.partition_point(|&t| t < a - tolerance);
        let Some(group) = track.beats.get(index..index + 3) else {
            continue;
        };
        if (group[0] - a).abs() <= tolerance
            && (group[1] - a - step).abs() <= tolerance
            && (group[2] - b).abs() <= tolerance
        {
            sum += group[1];
            count += 1;
        }
    }
    (count >= 2).then(|| sum / count as f64)
}

/// Only restore a faster passage when the primary path rejoins it on both
/// sides. Isolated missed pulses may be silent. Longer runs need recurring
/// performed attacks at the omitted positions.
pub(super) fn fill_gaps(
    beats: &[f64],
    candidates: &PulseCandidates,
    times: &[f64],
) -> Option<Vec<f64>> {
    let mut start = 0;
    let mut result = Vec::new();
    let mut i = 3;
    while i + 4 < beats.len() {
        let Some(mid) = missing(beats[i], beats[i + 1], candidates) else {
            i += 1;
            continue;
        };
        let mut middle = vec![mid];
        let mut end = i + 1;
        while end + 4 < beats.len() {
            let Some(t) = missing(beats[end], beats[end + 1], candidates) else {
                break;
            };
            middle.push(t);
            end += 1;
        }
        let joined = |edges: &[f64], step: f64| {
            edges
                .windows(2)
                .all(|w| (w[1] - w[0] - step).abs() <= step * 0.2)
                && [&candidates.meter, &candidates.guarded]
                    .iter()
                    .all(|track| {
                        edges
                            .iter()
                            .all(|&t| near(&track.beats, t, (step * 0.15).min(0.07)))
                    })
        };
        if joined(&beats[i - 3..=i], (beats[i + 1] - beats[i]) / 2.0)
            && joined(&beats[end..=end + 3], (beats[end] - beats[end - 1]) / 2.0)
            && (middle.len() == 1
                || middle.iter().filter(|&&t| near(times, t, 0.055)).count() * 4
                    >= middle.len() * 3)
        {
            result.extend_from_slice(&beats[start..i]);
            for (&t, m) in beats[i..end].iter().zip(middle) {
                result.extend([t, m]);
            }
            start = end;
        }
        i = end;
    }
    if start == 0 {
        return None;
    }
    result.extend_from_slice(&beats[start..]);
    Some(result)
}

/// Prefer a local replacement that rejoins both existing barlines. If the
/// phase cannot meet the right edge, stop at the next confirmed change.
pub(super) fn stabilize(
    bars: &mut Vec<MeterBar>,
    input: &MeterEvidence<'_>,
    notes: &[PerformanceNote],
    views: &[Vec<[f32; 2]>],
) {
    let rejected = unsupported(bars, input.times, notes, views);
    if rejected.is_empty() {
        return;
    }
    let no_changes = vec![false; input.times.len()];
    // Splice from right to left so the earlier indices remain valid.
    for (i, j) in rejected.into_iter().rev() {
        let template = bars[j].template;
        let first = bars[i].pulse;
        let last = bars[j].pulse;
        let mut region = MeterEvidence {
            first,
            last,
            first_anchor: Some(first),
            allow_changes: false,
            templates: &[template],
            required: &no_changes,
            ..*input
        };
        if let Ok((mut fixed, _)) = solve_to_boundary(&region) {
            fixed.pop();
            bars.splice(i..j, fixed);
        } else if bars[j..].iter().all(|b| b.template == template) {
            region.last = input.last;
            if let Ok((fixed, _)) = solve_meter_path(&region) {
                bars.splice(i.., fixed);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/meter/continuity.rs"]
mod tests;
