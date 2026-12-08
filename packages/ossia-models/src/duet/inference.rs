//! CPU inference for the split, cached DuET ONNX export.

use super::{duet_window, DuetPerformance};
use anyhow::{bail, Context, Result};
use ort::{
    session::{Session, SessionInputValue},
    value::{DynValue, Tensor},
};
use serde::Deserialize;
use std::{collections::HashMap, path::Path};

const WIDTH: usize = 11;
const MAX_NOTES: usize = 4096;

/// Predicted score attributes associated with an original input note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuetRecord {
    pub input_id: usize,
    pub pitch: u8,
    pub bar: i64,
    pub fields: [i64; WIDTH],
}

#[derive(Deserialize)]
struct Vocabulary {
    fraction_ticks: Vec<i64>,
    bar_length_ticks: Vec<i64>,
}

/// Loaded DuET encoder, cross-attention projection, and decoder.
pub struct DuetPredictor {
    encoder: Session,
    cross: Session,
    decoder: Session,
    vocabulary: Vocabulary,
}

fn tensor<
    T: ort::value::PrimitiveTensorElementType + std::fmt::Debug + Clone + Send + Sync + 'static,
>(
    shape: Vec<usize>,
    data: Vec<T>,
) -> Result<DynValue> {
    Ok(Tensor::from_array((shape, data))?.into_dyn())
}

fn run(
    session: &mut Session,
    data: &HashMap<String, &DynValue>,
) -> Result<HashMap<String, DynValue>> {
    let names: Vec<String> = session
        .inputs()
        .iter()
        .map(|i| i.name().to_owned())
        .collect();
    let inputs: Vec<(&str, SessionInputValue<'_>)> = names
        .iter()
        .map(|n| {
            data.get(n)
                .map(|value| (n.as_str(), (*value).into()))
                .with_context(|| format!("missing DuET input {n}"))
        })
        .collect::<Result<_>>()?;
    Ok(session
        .run(inputs)?
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect())
}

fn argmax(scores: &[f32]) -> Result<usize> {
    if scores.is_empty()
        || scores.iter().any(|v| v.is_nan() || *v == f32::INFINITY)
        || !scores.iter().any(|v| v.is_finite())
    {
        bail!("invalid DuET logits");
    }
    Ok(scores
        .iter()
        .enumerate()
        .fold(
            (0, f32::NEG_INFINITY),
            |a, (i, &x)| if x > a.1 { (i, x) } else { a },
        )
        .0)
}

fn decode(mut scores: Vec<Vec<f32>>, anchor: i64, vocabulary: &Vocabulary) -> Result<[i64; WIDTH]> {
    if scores.len() != WIDTH
        || scores[1].len() != 64
        || scores[2].len() != vocabulary.fraction_ticks.len()
        || scores[5].len() != vocabulary.bar_length_ticks.len()
        || scores[3].len() < 2
    {
        bail!("invalid DuET output dimensions");
    }
    for (i, x) in scores[0].iter_mut().enumerate() {
        if i as i64 - 256 + anchor < 0 {
            *x = f32::NEG_INFINITY;
        }
    }
    for (i, x) in scores[5].iter_mut().enumerate() {
        if vocabulary.bar_length_ticks[i] <= 0 {
            *x = f32::NEG_INFINITY;
        }
    }
    let mut row = [0; WIDTH];
    for (field, score) in scores.iter().enumerate() {
        row[field] = argmax(score)? as i64;
    }
    let length = vocabulary.bar_length_ticks[row[5] as usize];
    let mut best = (f32::NEG_INFINITY, 0, 0);
    for (quarter, &value) in scores[1].iter().enumerate() {
        for (index, &fraction) in vocabulary.fraction_ticks.iter().enumerate() {
            if quarter as i64 * 480 + fraction < length {
                let score = value + scores[2][index];
                if score > best.0 {
                    best = (score, quarter, index);
                }
            }
        }
    }
    if !best.0.is_finite() {
        bail!("DuET produced no valid score position");
    }
    row[1] = best.1 as i64;
    row[2] = best.2 as i64;
    if row[10] != 0 {
        row[3] = 0;
    } else {
        scores[3][0] = f32::NEG_INFINITY;
        row[3] = argmax(&scores[3])? as i64;
    }
    Ok(row)
}

impl DuetPredictor {
    /// Load the three corresponding ONNX files from a verified model directory.
    pub fn load(directory: &Path) -> Result<Self> {
        let env = ort::init()
            .with_execution_providers([ort::ep::CPU::default().build()])
            .build()?;
        let load = |name: &str| -> Result<Session> {
            Ok(Session::builder(&env)?
                .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .with_intra_threads(4)
                .map_err(|e| anyhow::anyhow!("{e}"))?
                .commit_from_file(directory.join(name))?)
        };
        Ok(Self {
            encoder: load("encoder.onnx")?,
            cross: load("cross-cache.onnx")?,
            decoder: load("decoder-cached.onnx")?,
            vocabulary: serde_json::from_str(include_str!("vocabulary.json"))?,
        })
    }

    /// Infer a score record for every input note, carrying context across windows.
    pub fn infer(&mut self, performance: &DuetPerformance) -> Result<Vec<DuetRecord>> {
        if performance.notes.is_empty() {
            bail!("DuET requires at least one note");
        }
        if performance.notes.iter().any(|n| {
            !n.start_seconds.is_finite()
                || !n.end_seconds.is_finite()
                || n.start_seconds < 0.0
                || n.end_seconds <= n.start_seconds
        }) || performance.notes.len() > 200_000
        {
            bail!("invalid or oversized DuET performance");
        }
        let latest = performance
            .notes
            .iter()
            .map(|n| n.start_seconds)
            .fold(0.0_f64, f64::max);
        if latest > 24.0 * 60.0 * 60.0 {
            bail!("DuET performance exceeds 24 hours");
        }
        let mut committed: HashMap<usize, DuetRecord> = HashMap::new();
        let mut records = Vec::new();
        let mut start = 0.0;
        while start <= latest {
            if !performance
                .notes
                .iter()
                .any(|n| n.start_seconds >= start && n.start_seconds < start + 32.0)
            {
                start += 32.0;
                continue;
            }
            let window = duet_window(performance, start).map_err(|e| anyhow::anyhow!("{e:?}"))?;
            let n = window.notes.len();
            if n > MAX_NOTES {
                bail!("DuET window exceeds {MAX_NOTES} notes");
            }
            let history = window.note_context.iter().take_while(|x| **x).count();
            let anchor = window.note_ids[..history]
                .iter()
                .map(|id| {
                    committed
                        .get(id)
                        .map(|r| r.bar)
                        .context("missing DuET history")
                })
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .min()
                .unwrap_or_else(|| {
                    records
                        .iter()
                        .map(|r: &DuetRecord| r.bar)
                        .max()
                        .unwrap_or(0)
                });
            let mut prefix = Vec::with_capacity(history);
            for id in &window.note_ids[..history] {
                let r = committed.get(id).context("missing DuET history note")?;
                let mut fields = r.fields;
                fields[0] = r.bar - anchor + 256;
                if !(0..512).contains(&fields[0]) {
                    bail!("DuET history exceeds bar vocabulary");
                }
                prefix.push(fields);
            }
            let mut input = HashMap::new();
            input.insert(
                "roll".into(),
                tensor(vec![1, 354, window.frames], window.roll)?,
            );
            input.insert(
                "frame_times_rel".into(),
                tensor(vec![1, window.frames], window.frame_times.clone())?,
            );
            input.insert(
                "frame_valid".into(),
                tensor(vec![1, window.frames], window.frame_valid)?,
            );
            input.insert(
                "frame_is_context".into(),
                tensor(vec![1, window.frames], window.frame_context)?,
            );
            input.insert(
                "note_pitch".into(),
                tensor(
                    vec![1, n],
                    window.notes.iter().map(|v| i64::from(v.pitch)).collect(),
                )?,
            );
            input.insert(
                "note_onset_rel".into(),
                tensor(vec![1, n], window.note_times.clone())?,
            );
            input.insert(
                "note_duration_sec".into(),
                tensor(vec![1, n], window.note_durations)?,
            );
            input.insert(
                "note_velocity".into(),
                tensor(vec![1, n], window.note_velocities)?,
            );
            input.insert("note_mask".into(), tensor(vec![1, n], vec![true; n])?);
            input.insert("note_masked".into(), tensor(vec![1, n], vec![false; n])?);
            input.insert(
                "note_is_context".into(),
                tensor(vec![1, n], window.note_context)?,
            );
            let encoded = run(
                &mut self.encoder,
                &input
                    .iter()
                    .map(|(k, v): (&String, &DynValue)| (k.clone(), v))
                    .collect(),
            )?;
            let mut coords: Vec<f32> = window
                .notes
                .iter()
                .zip(&window.note_times)
                .flat_map(|(note, &time)| [time, f32::from(note.pitch) - 60., 1.])
                .collect();
            coords.extend([0., 0., 0.]);
            let frame_keys: Vec<f32> = window
                .frame_times
                .iter()
                .map(|t| t / 0.02)
                .chain([0.])
                .collect();
            let mut projected = HashMap::new();
            projected.insert(
                "note_keys".into(),
                tensor(vec![1, n + 1, 3], coords.clone())?,
            );
            projected.insert(
                "frame_keys".into(),
                tensor(vec![1, frame_keys.len()], frame_keys)?,
            );
            let mut refs: HashMap<String, &DynValue> = projected
                .iter()
                .map(|(k, v): (&String, &DynValue)| (k.clone(), v))
                .collect();
            refs.insert(
                "note_memory".into(),
                encoded
                    .get("note_memory")
                    .context("missing DuET note memory")?,
            );
            refs.insert(
                "frame_memory".into(),
                encoded
                    .get("frame_memory")
                    .context("missing DuET frame memory")?,
            );
            let cross = run(&mut self.cross, &refs)?;
            let mut cache = (0..16)
                .map(|_| tensor(vec![1, 8, 0, 64], Vec::<f32>::new()))
                .collect::<Result<Vec<_>>>()?;
            let mut previous = [0_i64; WIDTH];
            for (i, &id) in window.note_ids.iter().enumerate() {
                let mut values: HashMap<String, DynValue> = HashMap::new();
                values.insert("ids".into(), tensor(vec![1, 1, WIDTH], previous.to_vec())?);
                values.insert(
                    "known".into(),
                    tensor(vec![1, 1, WIDTH], vec![i > 0; WIDTH])?,
                );
                values.insert("context".into(), tensor(vec![1, 1], vec![i < history])?);
                values.insert(
                    "pitch".into(),
                    tensor(vec![1, 1], vec![i64::from(window.notes[i].pitch)])?,
                );
                values.insert("position".into(), tensor(vec![], vec![i as i64])?);
                values.insert(
                    "note_query".into(),
                    tensor(vec![1, 1, 3], coords[i * 3..i * 3 + 3].to_vec())?,
                );
                values.insert(
                    "frame_query".into(),
                    tensor(vec![1, 1], vec![window.note_times[i] / 0.02])?,
                );
                let mut refs: HashMap<String, &DynValue> =
                    values.iter().map(|(k, v)| (k.clone(), v)).collect();
                refs.insert(
                    "note_valid".into(),
                    encoded
                        .get("note_valid_out")
                        .context("missing DuET note mask")?,
                );
                refs.insert(
                    "frame_valid".into(),
                    encoded
                        .get("frame_valid_out")
                        .context("missing DuET frame mask")?,
                );
                for (j, v) in cache.iter().enumerate() {
                    refs.insert(format!("kv{j}"), v);
                }
                for (k, v) in &cross {
                    refs.insert(k.clone(), v);
                }
                let mut out =
                    run(&mut self.decoder, &refs).with_context(|| format!("DuET note {id}"))?;
                let logits = (0..WIDTH)
                    .map(|j| {
                        out.get(&format!("logit{j}"))
                            .context("missing DuET logits")?
                            .try_extract_tensor::<f32>()
                            .map(|(_, v)| v.to_vec())
                            .map_err(Into::into)
                    })
                    .collect::<Result<Vec<_>>>()?;
                cache = (0..16)
                    .map(|j| {
                        out.remove(&format!("newkv{j}"))
                            .context("missing DuET cache")
                    })
                    .collect::<Result<_>>()?;
                let fields = if i < history {
                    prefix[i]
                } else {
                    decode(logits, anchor, &self.vocabulary)?
                };
                previous = fields;
                if i >= history {
                    let record = DuetRecord {
                        input_id: id,
                        pitch: window.notes[i].pitch,
                        bar: fields[0] - 256 + anchor,
                        fields,
                    };
                    if committed.insert(id, record.clone()).is_some() {
                        bail!("DuET repeated note");
                    }
                    records.push(record);
                }
            }
            start += 32.0;
        }
        if committed.len() != performance.notes.len() {
            bail!("DuET did not cover every input note");
        }
        Ok(records)
    }
}
