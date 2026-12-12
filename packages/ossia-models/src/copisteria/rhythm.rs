//! Joint onset and tuplet decoding on a 48-tick quarter-note grid.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use anyhow::{bail, Result};

const GRID: usize = 48;
pub(super) const STATES: usize = 16 * GRID;
const TUPLETS: [&str; 8] = ["none", "3/2", "2/3", "5/4", "6/4", "4/3", "7/4", "other"];

/// A sounding note or rest and its evidence-model onset distributions.
pub struct RhythmEvent {
    pub note_type: String,
    pub dots: u8,
    pub tuplet: String,
    pub beat_probabilities: Vec<f64>,
    pub fraction_probabilities: Vec<f64>,
    pub tuplet_probabilities: Option<Vec<f64>>,
    pub onset: Option<f64>,
    pub onset_probability: f64,
}

fn ticks(e: &RhythmEvent, tuplet: &str) -> Option<usize> {
    let denominator = match e.note_type.as_str() {
        "long" => 1,
        "breve" => 2,
        "whole" => 4,
        "half" => 8,
        "quarter" => 16,
        "eighth" => 32,
        "16th" => 64,
        "32nd" => 128,
        "64th" => 256,
        "128th" => 512,
        "256" => 1024,
        "512" => 2048,
        _ => 16,
    };
    if e.dots > 8 {
        return None;
    }
    let dot = 1usize << e.dots;
    let (a, b) = match tuplet {
        "none" => (1, 1),
        "3/2" => (3, 2),
        "2/3" => (2, 3),
        "5/4" => (5, 4),
        "6/4" => (6, 4),
        "4/3" => (4, 3),
        "7/4" => (7, 4),
        _ => return None,
    };
    let numerator = 16 * GRID * (2 * dot - 1) * b;
    let divisor = denominator * dot * a;
    if numerator.is_multiple_of(divisor) {
        Some(numerator / divisor)
    } else {
        None
    }
}
fn emit(event: &RhythmEvent, length: usize) -> Vec<f64> {
    let mut out = vec![0.0; STATES];
    for (b, pb) in event.beat_probabilities.iter().enumerate() {
        for (f, pf) in event.fraction_probabilities.iter().enumerate() {
            let k = b * event.fraction_probabilities.len() + f;
            if k < STATES {
                out[k] = pb.clamp(1e-6, 1.0).ln() + pf.clamp(1e-6, 1.0).ln();
            }
        }
    }
    for value in out.iter_mut().skip(length) {
        *value += 0.01f64.ln();
    }
    out
}
fn tuplet_logp(event: &RhythmEvent, tuplet: &str) -> f64 {
    match &event.tuplet_probabilities {
        Some(p) => p[TUPLETS.iter().position(|x| *x == tuplet).unwrap()]
            .max(1e-6)
            .ln(),
        None => {
            if tuplet == event.tuplet {
                0.0
            } else {
                0.05f64.ln()
            }
        }
    }
}
fn end_penalty(event: &RhythmEvent, length: usize, k: usize) -> (f64, f64) {
    match ticks(event, &event.tuplet).filter(|d| *d > 0) {
        Some(d) => (
            if k + d > length { 0.01f64.ln() } else { 0.0 },
            if k + d < length { 0.02f64.ln() } else { 0.0 },
        ),
        None => (0.0, 0.0),
    }
}

/// Decode onsets and tuplets for one ordered voice, returning its log score.
/// Events passed here must already exclude grace notes and chord members.
pub fn decode_rhythm(
    events: &mut [RhythmEvent],
    strict: bool,
    bar_length_ticks: Option<usize>,
) -> Result<Option<f64>> {
    if events.is_empty() {
        return Ok(None);
    }
    for event in events.iter() {
        if event.beat_probabilities.len() != 16
            || event.fraction_probabilities.len() != 48
            || event
                .tuplet_probabilities
                .as_ref()
                .is_some_and(|p| p.len() != 8)
            || event
                .beat_probabilities
                .iter()
                .chain(&event.fraction_probabilities)
                .chain(event.tuplet_probabilities.iter().flatten())
                .any(|v| !v.is_finite() || *v < 0.0 || *v > 1.0)
            || !TUPLETS.contains(&event.tuplet.as_str())
        {
            bail!("invalid Copisteria rhythm event");
        }
    }
    let length = bar_length_ticks.unwrap_or(STATES).min(STATES);
    if events.len() == 1 {
        let em = emit(&events[0], length);
        let mut best = f64::NEG_INFINITY;
        for (k, v) in em.iter().enumerate() {
            let (over, short) = end_penalty(&events[0], length, k);
            best = best.max(*v + over + short);
        }
        return Ok(Some(best));
    }
    let choices: Vec<Vec<String>> = events
        .iter()
        .map(|e| {
            let mut v = vec!["none".to_string(), "3/2".to_string()];
            if !v.contains(&e.tuplet) {
                v.push(e.tuplet.clone());
            }
            v.retain(|x| x != "other" && ticks(e, x).is_some_and(|t| t > 0));
            v
        })
        .collect();
    if choices.iter().take(events.len() - 1).any(Vec::is_empty) {
        bail!("unsupported Copisteria duration on 48-tick grid");
    }
    let mut score = emit(&events[0], length);
    let mut back: Vec<Vec<(usize, usize)>> = Vec::new();
    for i in 1..events.len() {
        let previous = &events[i - 1];
        let emission = emit(&events[i], length);
        let mut best = vec![-1e18; STATES];
        let mut arg = vec![(0, 0); STATES];
        let mut prefix = vec![0.0f64; STATES];
        let mut prefix_arg = vec![0; STATES];
        for k in 0..STATES {
            prefix[k] = if k > 0 {
                prefix[k - 1].max(score[k])
            } else {
                score[k]
            };
            let cand = if score[k] >= prefix[k] { k } else { 0 };
            prefix_arg[k] = if k > 0 {
                prefix_arg[k - 1].max(cand)
            } else {
                cand
            };
        }
        let mut suffix = vec![0.0f64; STATES];
        let mut suffix_arg = vec![0; STATES];
        for k in (0..STATES).rev() {
            suffix[k] = if k + 1 < STATES {
                suffix[k + 1].max(score[k])
            } else {
                score[k]
            };
        }
        for k in (0..STATES).rev() {
            let cand = if score[k] >= suffix[k] { k } else { STATES };
            suffix_arg[k] = if k + 1 < STATES {
                suffix_arg[k + 1].min(cand)
            } else {
                cand
            };
        }
        for (choice, t) in choices[i - 1].iter().enumerate() {
            let d = ticks(previous, t).unwrap();
            if d >= STATES {
                continue;
            }
            let tl = tuplet_logp(previous, t);
            for j in d..STATES {
                let v = score[j - d] + tl;
                if v > best[j] {
                    best[j] = v;
                    arg[j] = (j - d, choice);
                }
            }
            for j in d + 1..STATES {
                let v = prefix[j - d - 1] + tl + 0.02f64.ln();
                if v > best[j] {
                    best[j] = v;
                    arg[j] = (prefix_arg[j - d - 1], choice);
                }
            }
            if !strict {
                for j in 0..STATES {
                    let lo = (j as isize - d as isize + 1).clamp(0, (STATES - 1) as isize) as usize;
                    let mut value = suffix[lo] + tl + 0.02f64.ln();
                    let mut from = suffix_arg[lo];
                    let same = score[j] + tl + 0.05f64.ln();
                    if same > value {
                        value = same;
                        from = j;
                    }
                    if value > best[j] {
                        best[j] = value;
                        arg[j] = (from, choice);
                    }
                }
            }
        }
        score = best.into_iter().zip(emission).map(|(a, b)| a + b).collect();
        back.push(arg);
    }
    let last = events.len() - 1;
    let mut current = 0;
    for k in 0..STATES {
        score[k] += end_penalty(&events[last], length, k).0;
        if score[k] > score[current] {
            current = k;
        }
    }
    let total = score[current] + end_penalty(&events[last], length, current).1;
    let mut states = vec![current];
    let mut picks = Vec::new();
    for table in back.iter().rev() {
        let (from, choice) = table[current];
        picks.push(choice);
        states.push(from);
        current = from;
    }
    states.reverse();
    picks.reverse();
    for (i, event) in events.iter_mut().enumerate() {
        event.onset = Some(states[i] as f64 / GRID as f64);
        event.onset_probability = 1.0;
        if i < picks.len() {
            event.tuplet = choices[i][picks[i]].clone();
        }
    }
    Ok(Some(total))
}
