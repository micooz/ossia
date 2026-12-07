//! Decode contextual model heads to musical symbol readings.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{ModelMetadata, Symbol};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// A categorical model reading and its confidence.
#[derive(Clone)]
pub struct Head {
    pub value: Value,
    pub probability: f64,
}

/// Contextual interpretation of one visual symbol.
#[derive(Clone)]
pub struct Reading {
    pub real: f64,
    pub heads: BTreeMap<String, Head>,
    pub time_probabilities: Vec<f64>,
    pub chord: Option<f64>,
    pub tie: Option<f64>,
    pub onset: Option<f64>,
    pub onset_probability: Option<f64>,
    pub onset_beats: Vec<f64>,
    pub onset_fractions: Vec<f64>,
    pub tuplets: Vec<f64>,
}

const TIMES: [&str; 23] = [
    "2/2", "3/2", "4/2", "2/4", "3/4", "4/4", "5/4", "6/4", "7/4", "3/8", "5/8", "6/8", "7/8",
    "9/8", "12/8", "1/4", "1/8", "2/8", "4/8", "8/8", "9/4", "12/16", "other",
];
const CLEFS: [&str; 20] = [
    "G2", "F4", "C3", "C4", "C1", "C2", "C5", "G1", "F3", "F5", "G2_8b", "G2_8a", "G2_15b",
    "G2_15a", "F4_8b", "F4_8a", "F4_15b", "F4_15a", "perc", "other",
];
const TUPLETS: [&str; 8] = ["none", "3/2", "2/3", "5/4", "6/4", "4/3", "7/4", "other"];
const GRACE: [&str; 3] = ["none", "acc", "unacc"];
fn round(value: f64, n: i32) -> f64 {
    let scale = 10f64.powi(n);
    (value * scale).round() / scale
}
fn argmax(values: &[f32]) -> Result<usize> {
    if values.is_empty() || values.iter().any(|v| !v.is_finite()) {
        bail!("invalid Copisteria prediction head");
    }
    Ok(values
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1).then_with(|| b.0.cmp(&a.0)))
        .unwrap()
        .0)
}
fn softmax(values: &[f32]) -> Result<Vec<f64>> {
    let max = f64::from(values[argmax(values)?]);
    let p: Vec<f64> = values.iter().map(|v| (f64::from(*v) - max).exp()).collect();
    let sum: f64 = p.iter().sum();
    Ok(p.into_iter().map(|v| v / sum).collect())
}
fn sigmoid(v: f32) -> f64 {
    1.0 / (1.0 + (-f64::from(v)).exp())
}
fn logits<'a>(
    values: &'a BTreeMap<String, Vec<f32>>,
    name: &str,
    size: usize,
) -> Result<&'a [f32]> {
    let row = values
        .get(name)
        .context(format!("missing Copisteria head {name}"))?;
    if row.len() != size {
        bail!("invalid Copisteria head {name}");
    }
    Ok(row)
}
fn head(name: &str, row: &[f32], meta: &ModelMetadata) -> Result<Head> {
    let index = argmax(row)?;
    let p = softmax(row)?;
    let value = match name {
        "cls" => json!(meta.class(index).context("invalid predicted class")?),
        "pos" => json!(index as i32 - 24),
        "voice" => json!(index + 1),
        "dots" => json!(index),
        "alter" => {
            if index == 0 {
                json!("key")
            } else {
                json!(index as i32 - 3)
            }
        }
        "grace" => json!(GRACE.get(index).context("invalid grace")?),
        "tup" => json!(TUPLETS.get(index).context("invalid tuplet")?),
        "key" => {
            if index == 15 {
                Value::Null
            } else {
                json!(index as i32 - 7)
            }
        }
        "time" => TIMES.get(index).map_or(Value::Null, |v| json!(v)),
        "clef" => CLEFS.get(index).map_or(Value::Null, |v| json!(v)),
        _ => bail!("unknown Copisteria prediction head"),
    };
    Ok(Head {
        value,
        probability: round(p[index], 4),
    })
}

/// Interpret evidence-model output for all symbols in a page.
pub fn interpret_context(
    symbols: &[Symbol],
    outputs: &BTreeMap<usize, BTreeMap<String, Vec<f32>>>,
    meta: &ModelMetadata,
) -> Result<BTreeMap<usize, Reading>> {
    let mut result = BTreeMap::new();
    for (&index, values) in outputs {
        let symbol = symbols.get(index).context("invalid reading symbol index")?;
        let class = head("cls", logits(values, "cls", 270)?, meta)?;
        let detected = meta
            .class(symbol.class_id)
            .context("invalid symbol class")?
            .split('_')
            .next()
            .unwrap();
        let predicted = class
            .value
            .as_str()
            .context("invalid class reading")?
            .split('_')
            .next()
            .unwrap();
        let note = detected == "note" || predicted == "note";
        let rest = detected == "rest" || predicted == "rest";
        let measure = detected == "measure" || predicted == "measure";
        let mut heads = BTreeMap::new();
        heads.insert("cls".into(), class);
        if note || rest {
            for (name, width) in [("dots", 4), ("pos", 49), ("voice", 4), ("tup", 8)] {
                heads.insert(name.into(), head(name, logits(values, name, width)?, meta)?);
            }
        }
        if note {
            for (name, width) in [("alter", 6), ("grace", 3)] {
                heads.insert(name.into(), head(name, logits(values, name, width)?, meta)?);
            }
        }
        if measure {
            for (name, width) in [("key", 16), ("time", 24), ("clef", 21)] {
                heads.insert(name.into(), head(name, logits(values, name, width)?, meta)?);
            }
        }
        let probabilities = |name, width| -> Result<Vec<f64>> {
            Ok(softmax(logits(values, name, width)?)?
                .into_iter()
                .map(|v| round(v, 5))
                .collect())
        };
        let (mut onset, mut onset_probability, mut beats, mut fractions, mut tuplets) =
            (None, None, Vec::new(), Vec::new(), Vec::new());
        if note || rest {
            let b = logits(values, "onset_beat", 16)?;
            let f = logits(values, "onset_frac", 48)?;
            let pb = softmax(b)?;
            let pf = softmax(f)?;
            let bi = argmax(b)?;
            let fi = argmax(f)?;
            onset = Some(round(bi as f64 + fi as f64 / f.len() as f64, 4));
            onset_probability = Some(round(pb[bi] * pf[fi], 4));
            beats = pb.into_iter().map(|p| round(p, 5)).collect();
            fractions = pf.into_iter().map(|p| round(p, 5)).collect();
            tuplets = probabilities("tup", 8)?;
        }
        let scalar = |name| -> Result<f64> { Ok(round(sigmoid(logits(values, name, 1)?[0]), 4)) };
        result.insert(
            index,
            Reading {
                real: scalar("real")?,
                heads,
                time_probabilities: if measure {
                    probabilities("time", 24)?
                } else {
                    Vec::new()
                },
                chord: if note { Some(scalar("chord")?) } else { None },
                tie: if note { Some(scalar("tie")?) } else { None },
                onset,
                onset_probability,
                onset_beats: beats,
                onset_fractions: fractions,
                tuplets,
            },
        );
    }
    Ok(result)
}
