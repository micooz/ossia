//! Symbolic texture evidence for pulse groups and phrase boundaries.

use crate::PerformanceNote;
use ossia_types::AppError;

fn quantile(mut values: Vec<f64>, fraction: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    let position = fraction * (values.len() - 1) as f64;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    values[lower] + (values[upper] - values[lower]) * position.fract()
}

fn validate(beats: &[f64], notes: &[PerformanceNote]) -> Result<(), AppError> {
    if beats.len() < 2
        || notes.is_empty()
        || beats.iter().any(|v| !v.is_finite())
        || beats.windows(2).any(|v| v[0] >= v[1])
        || notes.iter().any(|n| {
            !n.start_seconds.is_finite()
                || !n.end_seconds.is_finite()
                || n.end_seconds < n.start_seconds
        })
    {
        return Err(AppError::invalid("invalid meter texture inputs"));
    }
    Ok(())
}

// scipy's default Gaussian extension is half-sample symmetric (reflect).
fn smooth(values: &[f64], sigma: f64) -> Vec<f64> {
    let radius = (4.0 * sigma + 0.5) as isize;
    let weights: Vec<f64> = (-radius..=radius)
        .map(|x| (-(x * x) as f64 / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f64 = weights.iter().sum();
    let len = values.len() as isize;
    (0..len)
        .map(|i| {
            weights
                .iter()
                .enumerate()
                .map(|(j, w)| {
                    let mut index = (i + j as isize - radius).rem_euclid(2 * len);
                    if index >= len {
                        index = 2 * len - index - 1;
                    }
                    values[index as usize] * w / sum
                })
                .sum()
        })
        .collect()
}

/// Extract normalized onset count, bass, pitch and velocity at each pulse.
pub fn pulse_features(beats: &[f64], notes: &[PerformanceNote]) -> Result<Vec<[f64; 4]>, AppError> {
    validate(beats, notes)?;
    let pitches: Vec<_> = notes.iter().map(|n| f64::from(n.pitch)).collect();
    let velocities: Vec<_> = notes.iter().map(|n| f64::from(n.velocity)).collect();
    let median_pitch = quantile(pitches.clone(), 0.5);
    let median_velocity = quantile(velocities, 0.5);
    let mut buckets = vec![Vec::new(); beats.len()];
    for note in notes {
        let i = beats
            .partition_point(|b| *b < note.start_seconds + 0.045)
            .saturating_sub(1)
            .min(beats.len() - 1);
        buckets[i].push(note);
    }
    let rows: Vec<[f64; 4]> = buckets
        .iter()
        .map(|bucket| {
            if bucket.is_empty() {
                return [0.0, 0.0, median_pitch, median_velocity];
            }
            let pitch: Vec<_> = bucket.iter().map(|n| f64::from(n.pitch)).collect();
            [
                (bucket.len() as f64).ln_1p(),
                (bucket.iter().filter(|n| n.pitch < 55).count() as f64).ln_1p(),
                quantile(pitch, 0.25),
                bucket.iter().map(|n| f64::from(n.velocity)).sum::<f64>() / bucket.len() as f64,
            ]
        })
        .collect();
    let mut centered = vec![[0.0; 4]; beats.len()];
    for i in 0..beats.len() {
        for c in 0..4 {
            let local = (-7..=7)
                .map(|offset| {
                    rows[(i as isize + offset).clamp(0, beats.len() as isize - 1) as usize][c]
                })
                .collect();
            centered[i][c] = rows[i][c] - quantile(local, 0.5);
        }
    }
    let mut out = vec![[0.0; 4]; beats.len()];
    for (c, min_scale) in [0.28_f64, 0.28, 2.5, 4.0].into_iter().enumerate() {
        let squared: Vec<_> = centered.iter().map(|v| v[c] * v[c]).collect();
        for (i, variance) in smooth(&squared, 5.0).into_iter().enumerate() {
            out[i][c] = (centered[i][c] / variance.sqrt().max(min_scale)).clamp(-2.5, 2.5);
        }
    }
    Ok(out)
}

/// Estimate local evidence for two- and three-pulse periodicity.
pub fn repeated_groups(features: &[[f64; 4]]) -> Result<Vec<[f64; 2]>, AppError> {
    if features.is_empty() || features.iter().flatten().any(|v| !v.is_finite()) {
        return Err(AppError::invalid("invalid periodic texture features"));
    }
    let mut energy = vec![[0.0; 2]; features.len()];
    for (i, row) in energy.iter_mut().enumerate() {
        let vals = &features[i.saturating_sub(9)..(i + 10).min(features.len())];
        let n = vals.len();
        for (column, period) in [2, 3].into_iter().enumerate() {
            if n < 3 * period {
                continue;
            }
            for (c, weight) in [0.35, 0.16, 0.28, 0.21].into_iter().enumerate() {
                let mean = vals.iter().map(|v| v[c]).sum::<f64>() / n as f64;
                let variance =
                    (vals.iter().map(|v| (v[c] - mean).powi(2)).sum::<f64>() / n as f64).max(0.2);
                let groups: Vec<_> = (0..period)
                    .map(|phase| {
                        let mut count = 0;
                        let mut sum = 0.0;
                        for val in vals.iter().skip(phase).step_by(period) {
                            sum += val[c];
                            count += 1;
                        }
                        sum / count as f64
                    })
                    .collect();
                let avg = groups.iter().sum::<f64>() / period as f64;
                let explained = groups.iter().map(|v| (v - avg).powi(2)).sum::<f64>()
                    / period as f64
                    / variance;
                row[column] +=
                    weight * (explained - (period - 1) as f64 / (n - 1) as f64).clamp(0.0, 1.0);
            }
        }
    }
    for c in 0..2 {
        let values: Vec<_> = energy.iter().map(|v| v[c]).collect();
        for (row, value) in energy.iter_mut().zip(smooth(&values, 1.25)) {
            row[c] = value;
        }
    }
    Ok(energy)
}

type MeterWeights = (Vec<[f64; 5]>, Vec<[f64; 2]>);

/// Combine periodic texture evidence into the five meter template scores.
pub fn meter_weights(
    beats: &[f64],
    notes: &[PerformanceNote],
    strength: f64,
) -> Result<MeterWeights, AppError> {
    if !strength.is_finite() {
        return Err(AppError::invalid("invalid meter evidence strength"));
    }
    let energy = repeated_groups(&pulse_features(beats, notes)?)?;
    let score = energy
        .iter()
        .map(|row| {
            let diff = row[1] - row[0];
            let triple = (diff - 0.035).max(0.0);
            let duple = (-diff - 0.06).max(0.0);
            let two = strength * (1.5 * duple - 2.2 * triple);
            let three = strength * (2.7 * triple - 1.2 * duple);
            [
                two,
                three,
                strength * (0.35 * duple - 0.8 * triple),
                two,
                three,
            ]
        })
        .collect();
    Ok((score, energy))
}

/// Derive phrase-level meter preferences and independent change landmarks.
pub fn section_weights(
    energy: &[[f64; 2]],
    novelty: &[f64],
) -> Result<(Vec<[f64; 5]>, Vec<usize>), AppError> {
    if energy.is_empty()
        || energy.len() != novelty.len()
        || energy
            .iter()
            .flatten()
            .chain(novelty)
            .any(|v| !v.is_finite())
    {
        return Err(AppError::invalid("invalid section evidence"));
    }
    let mut landmarks: Vec<usize> = Vec::new();
    for i in 0..novelty.len() {
        if novelty[i] <= 0.50 {
            continue;
        }
        if let Some(last) = landmarks.last_mut() {
            if i - *last <= 6 {
                if novelty[i] > novelty[*last] {
                    *last = i;
                }
                continue;
            }
        }
        landmarks.push(i);
    }
    let boundaries: Vec<_> = std::iter::once(0)
        .chain(landmarks.iter().copied())
        .chain(std::iter::once(energy.len()))
        .collect();
    let mut result = vec![[0.0; 5]; energy.len()];
    for pair in boundaries.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b - a < 7 {
            continue;
        }
        let diff = energy[a..b].iter().map(|v| v[1] - v[0]).sum::<f64>() / (b - a) as f64;
        let triple = ((diff - 0.045) * 19.0).clamp(-0.64, 1.25);
        for row in &mut result[a..b] {
            *row = [-0.72 * triple, triple, 0.0, -0.72 * triple, triple];
        }
    }
    Ok((result, landmarks))
}

/// Require meter changes when adjacent phrases exhibit persistent contrasting groupings.
pub fn persistent_switches(
    energy: &[[f64; 2]],
    landmarks: &[usize],
) -> Result<(Vec<bool>, Vec<usize>), AppError> {
    if energy.is_empty()
        || energy.iter().flatten().any(|v| !v.is_finite())
        || landmarks.iter().any(|i| *i == 0 || *i >= energy.len())
        || landmarks.windows(2).any(|p| p[0] >= p[1])
    {
        return Err(AppError::invalid("invalid phrase landmarks"));
    }
    let sequence: Vec<_> = std::iter::once(0)
        .chain(landmarks.iter().copied())
        .chain(std::iter::once(energy.len()))
        .collect();
    let mut required = vec![false; energy.len()];
    let mut arrivals = vec![0; energy.len()];
    for triple in sequence.windows(3) {
        let (left, point, right) = (triple[0], triple[1], triple[2]);
        if (point - left).min(right - point) < 10 {
            continue;
        }
        let mean =
            |rows: &[[f64; 2]]| rows.iter().map(|v| v[1] - v[0]).sum::<f64>() / rows.len() as f64;
        let (before, after) = (mean(&energy[left..point]), mean(&energy[point..right]));
        if (after - before).abs() < 0.060 {
            continue;
        }
        if before < 0.04 && after > 0.065 {
            required[point] = true;
            arrivals[point] = 3;
        } else if before > 0.065 && after < 0.04 {
            required[point] = true;
            arrivals[point] = 2;
        }
    }
    Ok((required, arrivals))
}

/// Detect changes in note density, register and articulation near pulse boundaries.
pub fn boundary_strength(beats: &[f64], notes: &[PerformanceNote]) -> Result<Vec<f64>, AppError> {
    validate(beats, notes)?;
    let overall = quantile(notes.iter().map(|n| f64::from(n.pitch)).collect(), 0.5);
    let mut starts: Vec<_> = notes.iter().map(|n| n.start_seconds).collect();
    starts.sort_by(f64::total_cmp);
    let attacks: Vec<_> = starts
        .iter()
        .enumerate()
        .filter_map(|(i, &t)| (i == 0 || t - starts[i - 1] > 0.038).then_some(t))
        .collect();
    let gaps: Vec<_> = attacks
        .windows(2)
        .map(|p| ((p[1] - p[0]).max(0.026).ln(), (p[0] + p[1]) / 2.0))
        .collect();
    let mut rows = Vec::with_capacity(beats.len() - 1);
    for pair in beats.windows(2) {
        let active: Vec<_> = notes
            .iter()
            .filter(|n| n.start_seconds >= pair[0] - 0.035 && n.start_seconds < pair[1] - 0.035)
            .collect();
        let between: Vec<_> = gaps
            .iter()
            .filter_map(|(gap, center)| (*center >= pair[0] && *center < pair[1]).then_some(*gap))
            .collect();
        let pitches: Vec<_> = active.iter().map(|n| f64::from(n.pitch)).collect();
        rows.push([
            if between.is_empty() {
                0.25_f64.ln()
            } else {
                quantile(between, 0.5)
            },
            if active.is_empty() {
                0.25_f64.ln()
            } else {
                quantile(
                    active
                        .iter()
                        .map(|n| (n.end_seconds - n.start_seconds).max(0.025).ln())
                        .collect(),
                    0.5,
                )
            },
            (active.len() as f64).ln_1p(),
            if pitches.is_empty() {
                overall
            } else {
                quantile(pitches.clone(), 0.5)
            },
            if pitches.is_empty() {
                overall
            } else {
                quantile(pitches, 0.25)
            },
        ]);
    }
    for c in 0..5 {
        let values: Vec<_> = rows.iter().map(|row| row[c]).collect();
        let center = quantile(values.clone(), 0.5);
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let scale = (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64)
            .sqrt()
            .max(0.1);
        for row in &mut rows {
            row[c] = (row[c] - center) / scale;
        }
    }
    let mut novelty = vec![0.0; beats.len()];
    let width = 5;
    if rows.len() > width * 2 {
        for i in width..rows.len() - width {
            for (c, weight) in [1.0, 0.9, 0.5, 0.22, 0.38].into_iter().enumerate() {
                let before =
                    rows[i - width..i].iter().map(|row| row[c]).sum::<f64>() / width as f64;
                let after = rows[i..i + width].iter().map(|row| row[c]).sum::<f64>() / width as f64;
                novelty[i] += weight * (after - before).powi(2);
            }
        }
    }
    // Select local maxima in descending strength, keeping a three-pulse separation.
    let mut peaks = Vec::new();
    let mut i = 1;
    while i + 1 < novelty.len() {
        if novelty[i] > novelty[i - 1] {
            let mut end = i;
            while end + 1 < novelty.len() && novelty[end + 1] == novelty[i] {
                end += 1;
            }
            if end + 1 < novelty.len() && novelty[end] > novelty[end + 1] {
                peaks.push((i + end) / 2);
            }
            i = end;
        }
        i += 1;
    }
    peaks.sort_by(|&a, &b| novelty[b].total_cmp(&novelty[a]).then_with(|| b.cmp(&a)));
    let mut selected: Vec<usize> = Vec::new();
    for peak in peaks {
        if selected.iter().all(|p| p.abs_diff(peak) >= 3) {
            selected.push(peak);
        }
    }
    let scale = quantile(novelty.clone(), 0.88).max(1.0);
    let mut output = vec![0.0; beats.len()];
    for i in selected {
        output[i] = novelty[i] / (novelty[i] + 2.0 * scale);
    }
    Ok(output)
}

#[cfg(test)]
#[path = "../../tests/meter/cadence.rs"]
mod tests;
