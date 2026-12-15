//! Beat-relative attack spacing evidence for distinguishing compound meter.

use crate::PerformanceNote;
use ossia_types::AppError;

/// Estimate ternary versus binary subdivision support around each pulse.
pub fn subdivision_confidence(
    beats: &[f64],
    notes: &[PerformanceNote],
) -> Result<Vec<f64>, AppError> {
    if beats.len() < 2
        || beats.iter().any(|t| !t.is_finite())
        || beats.windows(2).any(|pair| pair[0] >= pair[1])
        || notes.iter().any(|note| !note.start_seconds.is_finite())
    {
        return Err(AppError::invalid("invalid beats or performance note times"));
    }
    let mut attacks: Vec<f64> = notes.iter().map(|note| note.start_seconds).collect();
    attacks.sort_by(f64::total_cmp);
    // Collapse adjacent near-simultaneous attacks using the original sequence.
    let mut filtered = Vec::with_capacity(attacks.len());
    for (index, time) in attacks.iter().copied().enumerate() {
        if index == 0 || time - attacks[index - 1] > 0.022 {
            filtered.push(time);
        }
    }
    if filtered.len() < 2 {
        return Ok(vec![0.0; beats.len()]);
    }
    let mut gaps: Vec<f64> = beats.windows(2).map(|pair| pair[1] - pair[0]).collect();
    gaps.push(*gaps.last().unwrap());
    let typical: Vec<f64> = (0..beats.len())
        .map(|i| {
            let mut window = [-0.0; 5];
            for (j, item) in window.iter_mut().enumerate() {
                *item =
                    gaps[(i as isize + j as isize - 2).clamp(0, gaps.len() as isize - 1) as usize];
            }
            window.sort_by(f64::total_cmp);
            window[2]
        })
        .collect();

    let mut votes = Vec::with_capacity(filtered.len() - 1);
    for pair in filtered.windows(2) {
        let moment = (pair[0] + pair[1]) / 2.0;
        let pulse = beats
            .partition_point(|beat| *beat < moment)
            .saturating_sub(1)
            .min(beats.len() - 1);
        let fraction = (pair[1] - pair[0]) / typical[pulse];
        let active = moment > beats[0]
            && moment < beats[beats.len() - 1]
            && fraction > 0.087
            && fraction < 0.41;
        let binary_distance = [0.125_f64, 0.25, 0.375]
            .iter()
            .map(|value| (fraction - value).abs())
            .fold(f64::INFINITY, f64::min);
        let ternary_distance = [1.0 / 6.0, 1.0 / 3.0]
            .iter()
            .map(|value| (fraction - value).abs())
            .fold(f64::INFINITY, f64::min);
        let ternary =
            active && ternary_distance <= 0.026 && binary_distance - ternary_distance > 0.012;
        let binary =
            active && binary_distance <= 0.025 && ternary_distance - binary_distance > 0.012;
        votes.push((pulse, ternary, binary));
    }
    let mut weights = vec![0.0; beats.len()];
    let mut evidence = vec![0.0; beats.len()];
    for (i, &(pulse, ternary, binary)) in votes.iter().enumerate() {
        let adjacent = |index: usize, ternary_kind: bool| -> bool {
            votes
                .get(index)
                .is_some_and(|entry| if ternary_kind { entry.1 } else { entry.2 })
        };
        let weight = if ternary {
            0.35 + 0.65 * f64::from((i > 0 && adjacent(i - 1, true)) || adjacent(i + 1, true))
        } else if binary {
            0.35 + 0.65 * f64::from((i > 0 && adjacent(i - 1, false)) || adjacent(i + 1, false))
        } else {
            0.0
        };
        weights[pulse] += if ternary { weight } else { -weight };
        evidence[pulse] += weight;
    }
    let kernel = 15usize.min(beats.len());
    let left_radius = kernel / 2;
    let right_radius = (kernel - 1) / 2;
    Ok((0..beats.len())
        .map(|i| {
            let left = i.saturating_sub(left_radius);
            let right = (i + right_radius + 1).min(beats.len());
            weights[left..right].iter().sum::<f64>()
                / (3.0 + evidence[left..right].iter().sum::<f64>())
        })
        .collect())
}

#[cfg(test)]
#[path = "../../tests/meter/subdivision.rs"]
mod tests;
