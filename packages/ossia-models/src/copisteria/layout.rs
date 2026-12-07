//! Symbol merging from Copisteria's geometric front end.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::Detection;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
struct Attribute {
    name: String,
    offset: usize,
    size: usize,
    vocab: Vec<String>,
}

/// Detector taxonomy and attribute vocabularies for the pinned model.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelMetadata {
    classes: Vec<String>,
    attrs: Vec<Attribute>,
    attr_class_prefixes: Vec<String>,
    links: LinkMetadata,
}

#[derive(Deserialize)]
struct LinkMetadata {
    w: Vec<f64>,
}

impl ModelMetadata {
    /// Read and validate the metadata distributed with the model graphs.
    pub fn load(directory: &Path) -> Result<Self> {
        let data = std::fs::read(directory.join("copista-meta.json"))?;
        let metadata: Self = serde_json::from_slice(&data).context("invalid Copista metadata")?;
        if metadata.classes.len() != 270
            || metadata.links.w.len() != 18
            || metadata.links.w.iter().any(|v| !v.is_finite())
            || metadata.attrs.is_empty()
            || metadata.attrs.iter().any(|a| {
                a.size == 0
                    || a.size != a.vocab.len()
                    || a.offset.checked_add(a.size).is_none_or(|end| end > 71)
            })
        {
            bail!("invalid Copista taxonomy or attribute dimensions");
        }
        Ok(metadata)
    }

    /// Return the class name for a detector class index.
    pub fn class(&self, id: usize) -> Option<&str> {
        self.classes.get(id).map(String::as_str)
    }

    /// Return the class index for a detector class name.
    pub fn class_id(&self, name: &str) -> Option<usize> {
        self.classes.iter().position(|item| item == name)
    }

    pub(super) fn families(&self) -> Vec<&str> {
        let mut result: Vec<_> = self.classes.iter().map(|name| family(name)).collect();
        result.sort_unstable();
        result.dedup();
        result
    }

    pub(super) fn link_weights(&self) -> &[f64] {
        &self.links.w
    }
}

/// One merged visual symbol before staff and measure assignment.
#[derive(Clone, Debug)]
pub struct Symbol {
    pub class_id: usize,
    pub posterior: Vec<(usize, f64)>,
    pub probability: f64,
    pub count: usize,
    pub bounds: [f64; 4],
    pub attributes: BTreeMap<String, String>,
    pub attribute_probability: BTreeMap<String, f64>,
    pub attribute_distribution: BTreeMap<String, BTreeMap<String, f64>>,
    pub staff: Option<usize>,
    pub bar: Option<usize>,
    pub synthetic: bool,
}

fn family(name: &str) -> &str {
    name.split('_').next().unwrap_or(name)
}
fn round(value: f64, n: i32) -> f64 {
    let scale = 10f64.powi(n);
    (value * scale).round() / scale
}
fn iou(a: [f64; 4], b: [f64; 4]) -> f64 {
    let w = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let h = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let intersection = w * h;
    if intersection == 0.0 {
        return 0.0;
    }
    intersection / ((a[2] - a[0]) * (a[3] - a[1]) + (b[2] - b[0]) * (b[3] - b[1]) - intersection)
}

/// Merge overlapping detections from the same visual family.
pub fn merge_detections(detections: &[Detection], metadata: &ModelMetadata) -> Result<Vec<Symbol>> {
    let mut order: Vec<usize> = (0..detections.len()).collect();
    order.sort_by(|a, b| {
        round(f64::from(detections[*b].score), 3)
            .total_cmp(&round(f64::from(detections[*a].score), 3))
            .then(a.cmp(b))
    });
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for index in order {
        let detection = &detections[index];
        let name = metadata
            .class(detection.class_id)
            .context("unknown Copista class")?;
        let bounds = detection.bounds.map(|x| round(x, 1));
        let found = groups.iter().position(|group| {
            let head = &detections[group[0]];
            metadata
                .class(head.class_id)
                .is_some_and(|n| family(n) == family(name))
                && iou(head.bounds.map(|x| round(x, 1)), bounds) >= 0.5
        });
        if let Some(i) = found {
            groups[i].push(index);
        } else {
            groups.push(vec![index]);
        }
    }
    let mut result = Vec::with_capacity(groups.len());
    for group in groups {
        let head = &detections[group[0]];
        let mut posterior: Vec<(usize, f64)> = Vec::new();
        let mut miss = 1.0;
        for &i in &group {
            let item = &detections[i];
            let confidence = round(f64::from(item.score), 3);
            if let Some((_, v)) = posterior.iter_mut().find(|(id, _)| *id == item.class_id) {
                *v += confidence;
            } else {
                posterior.push((item.class_id, confidence));
            }
            miss *= 1.0 - confidence.min(0.999);
        }
        let total: f64 = posterior.iter().map(|(_, v)| *v).sum();
        for (_, v) in &mut posterior {
            *v /= total;
        }
        let mut best = posterior[0];
        for &entry in &posterior[1..] {
            if entry.1 > best.1 {
                best = entry;
            }
        }
        let mut attrs = BTreeMap::new();
        let mut probs = BTreeMap::new();
        let mut dist = BTreeMap::new();
        let head_class = metadata.class(head.class_id).unwrap();
        if metadata
            .attr_class_prefixes
            .iter()
            .any(|prefix| prefix == family(head_class))
        {
            if head.attribute_logits.len() != 71 {
                bail!("invalid Copista attributes");
            }
            for a in &metadata.attrs {
                let logits = &head.attribute_logits[a.offset..a.offset + a.size];
                let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                let mut values: Vec<f32> = logits.iter().map(|v| (*v - max).exp()).collect();
                let sum: f64 = values.iter().map(|v| f64::from(*v)).sum();
                for v in &mut values {
                    *v = (f64::from(*v) / sum) as f32;
                }
                let mut best = 0;
                for i in 1..values.len() {
                    if values[i] > values[best] {
                        best = i;
                    }
                }
                attrs.insert(a.name.clone(), a.vocab[best].clone());
                probs.insert(a.name.clone(), round(f64::from(values[best]), 4));
                if a.size <= 12 {
                    dist.insert(
                        a.name.clone(),
                        a.vocab
                            .iter()
                            .zip(values)
                            .filter(|(_, p)| *p >= 0.005)
                            .map(|(value, p)| (value.clone(), round(f64::from(p), 4)))
                            .collect(),
                    );
                }
            }
        }
        result.push(Symbol {
            class_id: best.0,
            posterior,
            probability: 1.0 - miss,
            count: group.len(),
            bounds: head.bounds.map(|x| round(x, 1)),
            attributes: attrs,
            attribute_probability: probs,
            attribute_distribution: dist,
            staff: None,
            bar: None,
            synthetic: false,
        });
    }
    Ok(result)
}
