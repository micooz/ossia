//! Select an opening meter from page-level evidence and rhythmic fit.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{BoxStaff, BoxSystem, ModelMetadata, Reading, ScoreAssembly, Symbol};
use anyhow::{bail, Result};
use std::collections::BTreeMap;

const METERS: [&str; 22] = [
    "2/2", "3/2", "4/2", "2/4", "3/4", "4/4", "5/4", "6/4", "7/4", "3/8", "5/8", "6/8", "7/8",
    "9/8", "12/8", "1/4", "1/8", "2/8", "4/8", "8/8", "9/4", "12/16",
];

fn ticks(meter: &str) -> usize {
    let (a, b) = meter.split_once('/').unwrap();
    a.parse::<usize>().unwrap() * 192 / b.parse::<usize>().unwrap()
}

/// Infer the page's opening meter from the first system and score hypotheses.
pub(super) fn infer_page_meter(
    symbols: &[Symbol],
    staves: &[BoxStaff],
    systems: &[BoxSystem],
    readings: &BTreeMap<usize, Reading>,
    meta: &ModelMetadata,
) -> Result<Option<String>> {
    let Some(first) = systems.first() else {
        return Ok(None);
    };
    let heads: Vec<_> = first
        .staves
        .iter()
        .filter_map(|i| staves.get(*i)?.bars.first())
        .filter_map(|i| readings.get(i))
        .filter(|r| !r.time_probabilities.is_empty())
        .collect();
    if heads.is_empty() {
        return Ok(None);
    }
    if heads.iter().any(|h| {
        h.time_probabilities.len() != 24
            || h.time_probabilities
                .iter()
                .any(|p| !p.is_finite() || *p < 0.0)
    }) {
        bail!("invalid Copisteria meter evidence");
    }
    let mut choices: Vec<_> = METERS
        .iter()
        .enumerate()
        .map(|(i, name)| {
            (
                *name,
                ticks(name),
                heads.iter().map(|h| h.time_probabilities[i]).sum::<f64>() / heads.len() as f64,
            )
        })
        .collect();
    let sum = choices.iter().map(|choice| choice.2).sum::<f64>();
    let normalizer = if sum > 0.0 { sum } else { 1.0 };
    choices.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut runs = Vec::new();
    for &(name, length, _) in &choices {
        if runs
            .iter()
            .any(|(seen, _): &(usize, Vec<f64>)| *seen == length)
            || runs.len() == 6
        {
            continue;
        }
        let mut score = ScoreAssembly::default();
        score.append_page_with_meter(symbols, staves, systems, readings, meta, Some(name))?;
        let scores = score
            .parts
            .iter()
            .flat_map(|part| &part.measures)
            .flat_map(|measure| &measure.staves)
            .flatten()
            .flat_map(|staff| staff.voices.scores.iter().copied())
            .collect();
        runs.push((length, scores));
    }
    let count = runs
        .iter()
        .map(|(_, scores)| scores.len())
        .min()
        .unwrap_or(0);
    let mut fits = vec![0.0; runs.len()];
    for i in 0..count {
        let best = runs
            .iter()
            .map(|(_, scores)| scores[i])
            .fold(f64::NEG_INFINITY, f64::max);
        for (j, (_, scores)) in runs.iter().enumerate() {
            fits[j] += (scores[i] - best).max(0.01f64.ln());
        }
    }
    // The reference resolves ties in the model vocabulary's original order.
    let mut best: Option<(&str, f64)> = None;
    for (i, name) in METERS.iter().enumerate() {
        let length = ticks(name);
        let Some(run) = runs.iter().position(|(value, _)| *value == length) else {
            continue;
        };
        let p = heads.iter().map(|h| h.time_probabilities[i]).sum::<f64>() / heads.len() as f64;
        let score = (p / normalizer).max(1e-9).ln() + fits[run];
        if best.is_none_or(|(_, previous)| score > previous) {
            best = Some((name, score));
        }
    }
    Ok(best.map(|(name, _)| name.to_owned()))
}
