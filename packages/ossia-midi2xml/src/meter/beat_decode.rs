//! Adaptive beat decoding using model activations and MIDI attacks.

use crate::PerformanceNote;
use ossia_types::AppError;

use ossia_types::{BEAT_THIS_FPS as FPS, BEAT_THIS_NORMAL_VIEW, BEAT_THIS_SCALES as SCALES};

/// Beat and downbeat times in performance seconds.
#[derive(Debug, Clone)]
pub struct PulseTrack {
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
}

/// Three alternative pulse interpretations used by meter decoding.
#[derive(Debug)]
pub struct PulseCandidates {
    pub adaptive: PulseTrack,
    pub meter: PulseTrack,
    pub guarded: PulseTrack,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Adaptive,
    Meter,
    Guarded,
    Local,
}

pub(crate) fn gaussian(input: &[f64], sigma: f64) -> Vec<f64> {
    let radius = (4.0 * sigma + 0.5) as isize;
    let weights: Vec<f64> = (-radius..=radius)
        .map(|x| (-(x * x) as f64 / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f64 = weights.iter().sum();
    (0..input.len())
        .map(|i| {
            weights
                .iter()
                .enumerate()
                .map(|(j, w)| {
                    let index = (i as isize + j as isize - radius)
                        .clamp(0, input.len() as isize - 1)
                        as usize;
                    input[index] * w
                })
                .sum::<f64>()
                / total
        })
        .collect()
}

fn activation(views: &[Vec<[f32; 2]>], mode: Mode) -> Vec<[f64; 2]> {
    let selected: Vec<usize> = (0..SCALES.len())
        .filter(|&index| match mode {
            Mode::Local => index == BEAT_THIS_NORMAL_VIEW,
            Mode::Meter => SCALES[index] >= 2.0 / 3.0 && SCALES[index] <= 1.5,
            _ => true,
        })
        .collect();
    let frames = views[0].len();
    let mut support = vec![vec![[0.0; 2]; frames]; selected.len()];
    for (view, &source) in selected.iter().enumerate() {
        for channel in 0..2 {
            let probabilities: Vec<f64> = views[source]
                .iter()
                .map(|row| 1.0 / (1.0 + (-(row[channel] as f64)).exp()))
                .collect();
            let blurred = gaussian(&probabilities, 0.8);
            for frame in 0..frames {
                let high = blurred[frame.saturating_sub(1)..(frame + 2).min(frames)]
                    .iter()
                    .copied()
                    .fold(f64::NEG_INFINITY, f64::max);
                support[view][frame][channel] = 0.65 * blurred[frame] + 0.35 * high;
            }
        }
    }
    (0..frames)
        .map(|frame| {
            let mut row = [0.0; 2];
            for channel in 0..2 {
                let mut values: Vec<f64> =
                    support.iter().map(|view| view[frame][channel]).collect();
                let mean = values.iter().sum::<f64>() / values.len() as f64;
                if matches!(mode, Mode::Guarded | Mode::Adaptive) {
                    values.sort_by(f64::total_cmp);
                    let high = (values[values.len() - 1] + values[values.len() - 2]) / 2.0;
                    row[channel] = 0.52 * mean + 0.48 * high;
                } else {
                    row[channel] = mean;
                }
            }
            row
        })
        .collect()
}

fn onset_evidence(notes: &[PerformanceNote], frames: usize) -> Vec<f64> {
    let mut values = vec![0.0; frames];
    for note in notes {
        let index = (FPS * note.start_seconds).round_ties_even() as usize;
        if index < frames {
            values[index] +=
                (0.5 + f64::from(note.velocity) / 127.0) * if note.pitch < 55 { 1.25 } else { 1.0 };
        }
    }
    let values: Vec<f64> = values.into_iter().map(f64::ln_1p).collect();
    gaussian(&values, 1.0)
        .into_iter()
        .map(|value| (value / 0.6).clamp(0.0, 1.0))
        .collect()
}

fn median(values: &[f64]) -> f64 {
    let mut values = values.to_vec();
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[middle - 1] + values[middle]) / 2.0
    } else {
        values[middle]
    }
}

fn local_repair(raw: &[f64], support: &[[f64; 2]]) -> Vec<f64> {
    let primary: Vec<usize> = raw
        .iter()
        .map(|v| (FPS * v).round_ties_even() as usize)
        .collect();
    let gaps: Vec<f64> = primary.windows(2).map(|x| (x[1] - x[0]) as f64).collect();
    let mut cleaned = vec![primary[0]];
    for (i, &last) in primary.iter().enumerate().skip(1) {
        let mut local = Vec::with_capacity(11);
        for offset in -5..=5 {
            local.push(gaps[(i as isize - 1 + offset).clamp(0, gaps.len() as isize - 1) as usize]);
        }
        let duration = median(&local);
        let gap = last as f64 - *cleaned.last().unwrap() as f64;
        if gap < 0.48 * duration {
            let previous = cleaned.last_mut().unwrap();
            if support[last][0] > support[*previous][0] {
                *previous = last;
            }
            continue;
        }
        let steps = (gap / duration).round_ties_even() as usize;
        if (2..=4).contains(&steps) && (gap / steps as f64 / duration - 1.0).abs() <= 0.18 {
            let start = *cleaned.last().unwrap() as f64;
            for step in 1..steps {
                let center = start + gap * step as f64 / steps as f64;
                let radius = 0.15 * duration;
                let lo = ((center - radius).round_ties_even() as isize).max(0) as usize;
                let hi = (((center + radius).round_ties_even() as usize) + 1).min(support.len());
                if lo >= hi {
                    continue;
                }
                let point = (lo..hi)
                    .max_by(|a, b| {
                        let score = |i: &usize| {
                            support[*i][0] - 0.18 * ((*i as f64 - center) / radius.max(1.0)).powi(2)
                        };
                        score(a).total_cmp(&score(b)).then_with(|| b.cmp(a))
                    })
                    .unwrap();
                if support[point][0] >= 0.10 {
                    cleaned.push(point);
                }
            }
        }
        cleaned.push(last);
    }
    cleaned
        .into_iter()
        .map(|index| index as f64 / FPS)
        .collect()
}

#[derive(Debug)]
struct Candidate {
    score: f64,
    multiplier: f64,
    beats: Vec<usize>,
}

fn pulse_path(
    observations: &[f64],
    lo: usize,
    hi: usize,
    first: usize,
    last: usize,
) -> (Vec<usize>, f64) {
    let width = hi - lo + 1;
    let mut dp = vec![-1e8; observations.len() * width];
    let mut previous = vec![-1i16; dp.len()];
    let mut penalties = vec![0.0; width * width];
    for p in 0..width {
        for q in 0..width {
            let delta = (((p + lo) as f64) / ((q + lo) as f64)).ln().abs();
            penalties[p * width + q] =
                12.0 * delta * delta + if delta > 1.6f64.ln() { 4.0 } else { 0.0 };
        }
    }
    for time in first..=last {
        for p in 0..width {
            let period = p + lo;
            if time < first + period {
                dp[time * width + p] = observations[time] - 0.012 * (time - first) as f64;
                continue;
            }
            let mut best = -1e8;
            let mut state = -1;
            for q in 0..width {
                let score = dp[(time - period) * width + q] - penalties[p * width + q];
                if score > best {
                    best = score;
                    state = q as i16;
                }
            }
            dp[time * width + p] = best + observations[time];
            previous[time * width + p] = state;
        }
    }
    let mut best = -1e8;
    let mut finish = (last, 0usize);
    for time in first.max(last.saturating_sub(hi - 1))..=last {
        for p in 0..width {
            let value = dp[time * width + p] - 0.012 * (last - time) as f64;
            if value > best {
                best = value;
                finish = (time, p);
            }
        }
    }
    let mut path = Vec::new();
    let (mut time, mut p) = (finish.0 as isize, finish.1 as isize);
    while time >= first as isize && p >= 0 {
        path.push(time as usize);
        let next = previous[time as usize * width + p as usize] as isize;
        time -= (p as usize + lo) as isize;
        p = next;
    }
    path.reverse();
    (path, best)
}

fn tempo_candidates(
    support: &[[f64; 2]],
    midi: &[f64],
    first: usize,
    last: usize,
    typical: f64,
    consensus: bool,
) -> Result<Vec<Candidate>, AppError> {
    let observations: Vec<f64> = support
        .iter()
        .zip(midi)
        .map(|(row, midi)| {
            3.0 * (0.86 * row[0] + 0.14 * midi - if consensus { 0.28 } else { 0.31 })
        })
        .collect();
    let mut bands = Vec::new();
    let mut choices = Vec::new();
    for multiplier in [1.0, 0.5, 2.0] {
        let central = typical * multiplier;
        let lo = (central * 0.62).round_ties_even().max(10.0) as usize;
        let hi = (central * 1.62).round_ties_even().min(80.0) as usize;
        if hi < lo + 6 || bands.contains(&(lo, hi)) {
            continue;
        }
        bands.push((lo, hi));
        let (beats, score) = pulse_path(&observations, lo, hi, first, last);
        choices.push(Candidate {
            score: score
                - if multiplier != 1.0 {
                    0.015 * beats.len() as f64
                } else {
                    0.0
                },
            multiplier,
            beats,
        });
    }
    choices.sort_by(|a, b| b.score.total_cmp(&a.score));
    if choices.is_empty() {
        return Err(AppError::invalid(
            "detected pulse is outside the supported range",
        ));
    }
    Ok(choices)
}

fn closest_downbeats(beats: &[f64], downbeats: &[f64]) -> Vec<f64> {
    let mut indices: Vec<usize> = downbeats
        .iter()
        .filter_map(|time| {
            let right = beats
                .partition_point(|beat| beat < time)
                .clamp(1, beats.len() - 1);
            let left = right - 1;
            let selected = if (beats[left] - time).abs() < (beats[right] - time).abs() {
                left
            } else {
                right
            };
            ((beats[selected] - time).abs() <= 0.105).then_some(selected)
        })
        .collect();
    indices.sort_unstable();
    indices.dedup();
    indices.into_iter().map(|index| beats[index]).collect()
}

fn infer_bars(beats: &[f64], activation: &[[f64; 2]], midi: &[f64], switch_cost: f64) -> Vec<f64> {
    const INTERVALS: [usize; 3] = [2, 3, 4];
    let evidence: Vec<f64> = beats
        .iter()
        .map(|time| {
            let frame = (time * FPS).round_ties_even() as usize;
            let high = activation[frame.saturating_sub(3)..(frame + 4).min(activation.len())]
                .iter()
                .map(|row| row[1])
                .fold(0.0f64, f64::max)
                .clamp(0.03, 0.97);
            ((high / (1.0 - high)).ln() + 0.55).clamp(-1.9, 2.3) + 0.15 * midi[frame]
        })
        .collect();
    let n = evidence.len();
    let mut dp = vec![[-1e8; 3]; n];
    let mut previous = vec![[-1i8; 3]; n];
    let mut sum = vec![0.0; n + 1];
    for i in 0..n {
        sum[i + 1] = sum[i] + evidence[i].max(0.0);
    }
    for i in 0..n {
        for (k, &meter) in INTERVALS.iter().enumerate() {
            if i < meter {
                dp[i][k] = evidence[i] - 0.65 * sum[i];
                continue;
            }
            let last = i - meter;
            let mut best = -1e8;
            for (j, &prior) in dp[last].iter().enumerate() {
                let value = prior - if j != k { switch_cost } else { 0.0 };
                if value > best {
                    best = value;
                    previous[i][k] = j as i8;
                }
            }
            dp[i][k] = best + evidence[i] - 0.65 * (sum[i] - sum[last + 1]);
        }
    }
    let mut best = -1e8;
    let mut finish = (n - 1, 0usize);
    for i in n.saturating_sub(4)..n {
        for k in 0..3 {
            if n - i > INTERVALS[k] {
                continue;
            }
            let value = dp[i][k] - 0.65 * (sum[n] - sum[i + 1]);
            if value > best {
                best = value;
                finish = (i, k);
            }
        }
    }
    let mut result = Vec::new();
    let (mut i, mut k) = (finish.0 as isize, finish.1 as isize);
    while i >= 0 && k >= 0 {
        result.push(beats[i as usize]);
        let next = previous[i as usize][k as usize];
        i -= INTERVALS[k as usize] as isize;
        k = next as isize;
    }
    result.reverse();
    result
}

/// Decode three beat and downbeat hypotheses from seven scaled model views.
pub fn decode_pulses(
    raw: &[f64],
    raw_downbeats: &[f64],
    views: &[Vec<[f32; 2]>],
    notes: &[PerformanceNote],
) -> Result<PulseCandidates, AppError> {
    if raw.len() < 3
        || notes.is_empty()
        || views.len() != SCALES.len()
        || views[0].len() < 4
        || views.iter().any(|view| {
            view.len() != views[0].len() || view.iter().flatten().any(|v| !v.is_finite())
        })
        || raw
            .iter()
            .chain(raw_downbeats)
            .any(|v| !v.is_finite() || *v < 0.0)
        || raw.windows(2).any(|x| x[0] >= x[1])
        || notes
            .iter()
            .any(|n| !n.start_seconds.is_finite() || n.start_seconds < 0.0)
        || notes
            .windows(2)
            .any(|pair| pair[0].start_seconds > pair[1].start_seconds)
    {
        return Err(AppError::invalid("invalid beat decoding input"));
    }
    let frames = views[0].len();
    if (raw.last().unwrap() * FPS).round_ties_even() >= frames as f64
        || notes.last().unwrap().start_seconds * FPS >= frames as f64
    {
        return Err(AppError::invalid(
            "beat or MIDI attack exceeds audio duration",
        ));
    }
    let midi = onset_evidence(notes, frames);
    let first = ((notes[0].start_seconds * FPS).round_ties_even() as usize).saturating_sub(3);
    let last = ((notes[notes.len() - 1].start_seconds * FPS).round_ties_even() as usize + 4)
        .min(frames - 1);
    let typical = median(
        &raw.windows(2)
            .map(|pair| (pair[1] - pair[0]) * FPS)
            .collect::<Vec<_>>(),
    );
    let decode = |mode: Mode| -> Result<PulseTrack, AppError> {
        let support = activation(views, mode);
        let choices = tempo_candidates(&support, &midi, first, last, typical, mode != Mode::Meter)?;
        let mut selected = &choices[0];
        if mode != Mode::Meter
            && selected.multiplier != 1.0
            && choices.len() > 1
            && selected.score - choices[1].score < 0.08 * choices[1].score.abs().max(1.0)
        {
            selected = choices
                .iter()
                .find(|option| option.multiplier == 1.0)
                .unwrap_or(selected);
        }
        let mut beats: Vec<f64> = selected
            .beats
            .iter()
            .map(|time| *time as f64 / FPS)
            .collect();
        if beats.len() < 3 {
            return Err(AppError::invalid("too few decoded beats"));
        }
        if mode == Mode::Adaptive && selected.multiplier == 1.0 {
            beats = local_repair(raw, &activation(views, Mode::Local));
            return Ok(PulseTrack {
                downbeats: closest_downbeats(&beats, raw_downbeats),
                beats,
            });
        }
        let mut downbeats = infer_bars(
            &beats,
            &support,
            &midi,
            if mode == Mode::Meter { 2.4 } else { 6.0 },
        );
        if mode == Mode::Guarded {
            downbeats = closest_downbeats(&beats, &downbeats);
        } else if mode == Mode::Adaptive
            && selected.multiplier == 0.5
            && median(&beats.windows(2).map(|x| x[1] - x[0]).collect::<Vec<_>>()) >= 0.42
        {
            let mean = activation(views, Mode::Meter);
            let coarse: Vec<f64> = tempo_candidates(&mean, &midi, first, last, typical, false)?[0]
                .beats
                .iter()
                .map(|t| *t as f64 / FPS)
                .collect();
            let old = infer_bars(&coarse, &mean, &midi, 2.4);
            let aligned = closest_downbeats(&beats, &old);
            if aligned.len() as f64 >= 0.85 * old.len() as f64
                && aligned.len() as f64 >= 0.40 * downbeats.len() as f64
            {
                downbeats = aligned;
            }
        }
        Ok(PulseTrack { beats, downbeats })
    };
    Ok(PulseCandidates {
        adaptive: decode(Mode::Adaptive)?,
        meter: decode(Mode::Meter)?,
        guarded: decode(Mode::Guarded)?,
    })
}

#[cfg(test)]
#[path = "../../tests/meter/beat_decode.rs"]
mod tests;
