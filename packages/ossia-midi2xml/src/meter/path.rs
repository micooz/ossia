//! Dynamic programming over bar starts, meter and minimum meter duration.

use super::METERS;
use ossia_types::AppError;

const DWELL: usize = 3;

/// Evidence and constraints for choosing a sequence of notated bars.
pub struct MeterEvidence<'a> {
    pub times: &'a [f64],
    pub strength: &'a [f64],
    pub subdivision: &'a [f64],
    pub local_interval: &'a [f64],
    pub first: usize,
    pub last: usize,
    pub templates: &'a [usize],
    pub first_anchor: Option<usize>,
    pub allow_changes: bool,
    pub switch_cost: f64,
    pub cadence: &'a [[f64; METERS.len()]],
    pub boundary: &'a [f64],
    pub allowed: &'a [bool],
    pub required: &'a [bool],
    pub extra_pulse: &'a [bool],
    pub arrivals: &'a [usize],
}

/// A bar's starting pulse index and meter template index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterBar {
    pub pulse: usize,
    pub template: usize,
}

/// Choose a meter path with optional independent change constraints.
pub fn solve_meter_path(input: &MeterEvidence<'_>) -> Result<(Vec<MeterBar>, f64), AppError> {
    solve(input, false)
}

/// Require the path to rejoin the existing grid exactly at the last pulse.
pub(super) fn solve_to_boundary(
    input: &MeterEvidence<'_>,
) -> Result<(Vec<MeterBar>, f64), AppError> {
    solve(input, true)
}

fn solve(input: &MeterEvidence<'_>, exact_end: bool) -> Result<(Vec<MeterBar>, f64), AppError> {
    let n = input.times.len();
    if n < 4
        || input.first >= n
        || input.last >= n
        || input.first >= input.last
        || input.templates.is_empty()
        || input.templates.iter().any(|index| *index >= METERS.len())
        || input.strength.len() != n
        || input.subdivision.len() != n
        || input.local_interval.len() != n
        || input.cadence.len() != n
        || input.boundary.len() != n
        || input.allowed.len() != n
        || input.required.len() != n
        || input.extra_pulse.len() != n
        || input.arrivals.len() != n
        || input.first_anchor.is_some_and(|index| index >= n)
        || input.times.windows(2).any(|pair| pair[0] >= pair[1])
        || input
            .times
            .iter()
            .chain(input.strength)
            .chain(input.subdivision)
            .chain(input.local_interval)
            .chain(input.boundary)
            .any(|v| !v.is_finite())
        || input.local_interval.iter().any(|value| *value <= 0.0)
        || input
            .cadence
            .iter()
            .flatten()
            .any(|value| !value.is_finite())
        || !input.switch_cost.is_finite()
        || input.switch_cost < 0.0
    {
        return Err(AppError::invalid("invalid meter path evidence"));
    }
    let count = input.templates.len();
    let mut dp = vec![-1e10; (input.last - input.first + 1) * count * (DWELL + 1)];
    let mut before = vec![None; dp.len()];
    let index = |i: usize, m: usize, c: usize| ((i - input.first) * count + m) * (DWELL + 1) + c;
    for (m, &template) in input.templates.iter().enumerate() {
        let end = (input.first + METERS[template].0 + 1)
            .min(n - 2)
            .min(input.last + 1);
        for start in input.first..end {
            if input.first_anchor.is_some_and(|anchor| start != anchor) {
                continue;
            }
            dp[index(start, m, DWELL)] =
                input.strength[start] - 0.25 * (start - input.first) as f64;
        }
    }
    let mut best = -1e10;
    let mut finish = None;
    for i in input.first..=input.last {
        for (m, &state) in input.templates.iter().enumerate() {
            let meter = METERS[state].0;
            for c in 1..=DWELL {
                let value = dp[index(i, m, c)];
                if value <= -1e9 {
                    continue;
                }
                let left = input.last - i;
                if left < meter && (!exact_end || left == 0) {
                    let tail = value - 0.24 * left as f64;
                    if tail > best {
                        best = tail;
                        finish = Some((i, m, c));
                    }
                }
                for offset in -1isize..=1 {
                    let span = (meter as isize + offset) as usize;
                    let j = i + span;
                    if j > input.last
                        || j >= n
                        || input.required[i + 1..j].iter().any(|required| *required)
                    {
                        continue;
                    }
                    let period = (input.times[j] - input.times[i]) / meter as f64;
                    let mut intervals = input.local_interval[i..=j].to_vec();
                    intervals.sort_by(f64::total_cmp);
                    let middle = intervals.len() / 2;
                    let estimate = if intervals.len().is_multiple_of(2) {
                        (intervals[middle - 1] + intervals[middle]) / 2.0
                    } else {
                        intervals[middle]
                    };
                    let normal = (period / estimate).ln().abs();
                    let flexible = input.required[j] || (offset == 1 && input.extra_pulse[j]);
                    let limit = if flexible { 0.52 } else { 0.23 };
                    if offset != 0 && normal > limit {
                        continue;
                    }
                    let cost = 2.2 * normal
                        + 1.1 * offset.unsigned_abs() as f64
                        + 0.37
                            * input.strength[i + 1..j]
                                .iter()
                                .map(|value| value.max(0.0))
                                .sum::<f64>();
                    let cue = input.subdivision[i..j].iter().sum::<f64>() / span as f64;
                    let harmony = if state >= 3 {
                        0.94 * (cue - 0.28) * meter as f64
                    } else {
                        0.0
                    };
                    let complexity = match meter {
                        2 => 0.13,
                        3 => 0.08,
                        _ => 0.0,
                    };
                    let cadence = input.cadence[i..j]
                        .iter()
                        .map(|row| row[state])
                        .sum::<f64>()
                        / span as f64
                        * meter as f64;
                    let edge = value + input.strength[j] - cost + harmony - complexity + cadence;
                    for (target, &next_template) in input.templates.iter().enumerate() {
                        let changing = m != target;
                        if input.required[j]
                            && (!changing || METERS[next_template].0 != input.arrivals[j])
                        {
                            continue;
                        }
                        if changing
                            && (!input.allow_changes
                                || c != DWELL
                                || left < 3 * METERS[next_template].0
                                || !input.allowed[j])
                        {
                            continue;
                        }
                        let next_count = if changing { 1 } else { DWELL.min(c + 1) };
                        let penalty = if changing {
                            (input.switch_cost - input.boundary[j]).max(0.0)
                                + if (state >= 3) != (next_template >= 3) {
                                    2.2
                                } else {
                                    0.0
                                }
                        } else {
                            0.0
                        };
                        let target_index = index(j, target, next_count);
                        let candidate = edge - penalty;
                        if candidate > dp[target_index] {
                            dp[target_index] = candidate;
                            before[target_index] = Some((i, m, c));
                        }
                    }
                }
            }
        }
    }
    let mut current = finish.ok_or_else(|| AppError::invalid("no complete meter hypothesis"))?;
    let mut bars = Vec::new();
    loop {
        bars.push(MeterBar {
            pulse: current.0,
            template: input.templates[current.1],
        });
        match before[index(current.0, current.1, current.2)] {
            Some(previous) => current = previous,
            None => break,
        }
    }
    bars.reverse();
    Ok((bars, best))
}

#[cfg(test)]
#[path = "../../tests/meter/path.rs"]
mod tests;
