//! Convert positioned symbols to the evidence model's token features.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{BoxStaff, BoxSystem, EvidenceInput, ModelMetadata, Symbol};
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

/// Evidence tokens and the source symbol indices in reading order.
pub struct TokenBatch {
    pub symbols: Vec<usize>,
    pub input: EvidenceInput,
}
fn cx(s: &Symbol) -> f64 {
    (s.bounds[0] + s.bounds[2]) / 2.0
}
fn cy(s: &Symbol) -> f64 {
    (s.bounds[1] + s.bounds[3]) / 2.0
}
fn family<'a>(s: &Symbol, m: &'a ModelMetadata) -> Result<&'a str> {
    Ok(m.class(s.class_id)
        .context("invalid Copista class")?
        .split('_')
        .next()
        .unwrap())
}
fn distribution(
    s: &Symbol,
    name: &str,
    fallback: &str,
    fold: impl Fn(&str) -> Option<usize>,
    count: usize,
) -> Vec<f32> {
    let source = s
        .attribute_distribution
        .get(name)
        .filter(|v| !v.is_empty())
        .cloned()
        .unwrap_or_else(|| {
            let mut d = BTreeMap::new();
            d.insert(
                s.attributes
                    .get(name)
                    .map(String::as_str)
                    .unwrap_or(fallback)
                    .to_string(),
                1.0,
            );
            d
        });
    let mut result = vec![0f64; count];
    for (name, p) in source {
        if let Some(i) = fold(&name) {
            result[i] += p;
        }
    }
    let sum: f64 = result.iter().sum();
    result
        .into_iter()
        .map(|v| if sum > 0.0 { (v / sum) as f32 } else { 0.0 })
        .collect()
}

/// Build all page tokens; callers split long sequences into model windows.
pub fn page_features(
    symbols: &[Symbol],
    staves: &[BoxStaff],
    systems: &[BoxSystem],
    meta: &ModelMetadata,
) -> Result<TokenBatch> {
    let mut indices: Vec<usize> = symbols
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.staff.map(|_| i))
        .collect();
    for &i in &indices {
        let s = &symbols[i];
        let staff = staves
            .get(s.staff.unwrap())
            .context("invalid symbol staff")?;
        let system = staff.system.context("staff has no system")?;
        let position = staff.position.context("staff has no system position")?;
        if system >= systems.len()
            || position >= systems[system].staves.len()
            || s.bar.is_none_or(|b| b >= staff.bars.len())
        {
            bail!("invalid Copisteria page structure");
        }
    }
    indices.sort_by(|a, b| {
        let key = |i: usize| {
            let s = &symbols[i];
            let st = &staves[s.staff.unwrap()];
            (
                st.system.unwrap(),
                st.position.unwrap(),
                s.bar.unwrap(),
                family(s, meta).unwrap_or("") != "measure",
            )
        };
        key(*a)
            .cmp(&key(*b))
            .then_with(|| cx(&symbols[*a]).total_cmp(&cx(&symbols[*b])))
            .then_with(|| cy(&symbols[*a]).total_cmp(&cy(&symbols[*b])))
    });
    let mut offsets = Vec::new();
    let mut offset = 0;
    for system in systems {
        offsets.push(offset);
        offset += 1 + system.columns.iter().flatten().copied().max().unwrap_or(0);
    }
    let families = meta.families();
    let mut counts = BTreeMap::new();
    for &i in &indices {
        let s = &symbols[i];
        *counts
            .entry((s.staff.unwrap(), s.bar.unwrap()))
            .or_insert(0usize) += 1;
    }
    let n = indices.len();
    let mut input = EvidenceInput {
        family: Vec::with_capacity(n),
        class_ids: Vec::with_capacity(n * 3),
        class_probabilities: Vec::with_capacity(n * 3),
        probability: Vec::with_capacity(n),
        geometry: Vec::with_capacity(n * 13),
        staff_position: Vec::with_capacity(n),
        staff_count: Vec::with_capacity(n),
        system: Vec::with_capacity(n),
        column: Vec::with_capacity(n),
        position_value: Vec::with_capacity(n),
        position_probability: Vec::with_capacity(n),
        dots: Vec::with_capacity(n * 4),
        voice: Vec::with_capacity(n * 4),
        grace: Vec::with_capacity(n * 3),
        stem: Vec::with_capacity(n * 3),
        class_mask: vec![0; n],
        attribute_mask: vec![0; n],
        padding: vec![false; n],
    };
    for &i in &indices {
        let s = &symbols[i];
        let staff = &staves[s.staff.unwrap()];
        let sys = staff.system.unwrap();
        let pos = staff.position.unwrap();
        let bar = s.bar.unwrap();
        let system = &systems[sys];
        let bar_symbol = symbols
            .get(staff.bars[bar])
            .context("invalid measure symbol")?;
        let [bx0, by0, bx1, by1] = bar_symbol.bounds;
        let sp = if bar_symbol.synthetic {
            staff.spacing
        } else {
            ((by1 - by0) / 4.0).max(1.0)
        };
        let mid = if bar_symbol.synthetic {
            (staff.top + staff.bottom) / 2.0
        } else {
            (by0 + by1) / 2.0
        };
        let rows: Vec<&BoxStaff> = system.staves.iter().map(|j| &staves[*j]).collect();
        let sx0 = rows.iter().map(|s| s.left).fold(f64::INFINITY, f64::min);
        let sx1 = rows
            .iter()
            .map(|s| s.right)
            .fold(f64::NEG_INFINITY, f64::max);
        let sy0 = rows.iter().map(|s| s.top).fold(f64::INFINITY, f64::min);
        let sy1 = rows
            .iter()
            .map(|s| s.bottom)
            .fold(f64::NEG_INFINITY, f64::max);
        let fam = family(s, meta)?;
        input.family.push(
            families
                .binary_search(&fam)
                .map_err(|_| anyhow::anyhow!("unknown symbol family"))? as i16,
        );
        let mut posterior = s.posterior.clone();
        posterior.sort_by(|a, b| b.1.total_cmp(&a.1));
        for k in 0..3 {
            let (id, p) = posterior.get(k).copied().unwrap_or((0, 0.0));
            input.class_ids.push(id as i16);
            input.class_probabilities.push(p as f32);
        }
        input.probability.push(if s.synthetic {
            0.5
        } else {
            s.probability as f32
        });
        let [x0, y0, x1, y1] = s.bounds;
        let geo = [
            (cx(s) - bx0) / sp / 10.0,
            (cx(s) - bx0) / (bx1 - bx0).max(1.0),
            (mid - cy(s)) / (sp / 2.0) / 10.0,
            (x1 - x0) / sp / 10.0,
            (y1 - y0) / sp / 10.0,
            (bx1 - bx0) / sp / 50.0,
            (cx(s) - sx0) / (sx1 - sx0).max(1.0),
            if sy1 > sy0 {
                (cy(s) - sy0) / (sy1 - sy0).max(1.0)
            } else {
                0.0
            },
            f64::from(bar == 0),
            f64::from(bar + 1 == staff.bars.len()),
            f64::from(s.synthetic),
            s.count.min(4) as f64 / 4.0,
            counts[&(s.staff.unwrap(), bar)].min(64) as f64 / 64.0,
        ];
        input.geometry.extend(geo.map(|v| v as f32));
        input.staff_position.push(pos.min(15) as i8);
        input.staff_count.push(rows.len().min(16) as i8);
        input.system.push(sys as i16);
        let col = system
            .columns
            .get(pos)
            .and_then(|v| v.get(bar))
            .context("invalid measure column")?;
        input.column.push((offsets[sys] + col) as i32);
        let position = if fam == "note" || fam == "rest" {
            s.attributes
                .get("staff_position")
                .and_then(|v| v.parse::<i8>().ok())
                .filter(|v| v.unsigned_abs() < 22)
        } else {
            None
        };
        input.position_value.push(position.unwrap_or(-99));
        input.position_probability.push(if position.is_some() {
            s.attribute_probability
                .get("staff_position")
                .copied()
                .unwrap_or(1.0) as f32
        } else {
            0.0
        });
        if fam == "note" || fam == "rest" {
            input.dots.extend(distribution(
                s,
                "dots",
                "<na>",
                |v| match v {
                    "<na>" => Some(0),
                    "1" => Some(1),
                    "2" => Some(2),
                    "3" | "4" => Some(3),
                    _ => None,
                },
                4,
            ));
            input.voice.extend(distribution(
                s,
                "voice_slot",
                "1",
                |v| {
                    v.parse::<usize>()
                        .ok()
                        .filter(|v| (1..=8).contains(v))
                        .map(|v| v.min(4) - 1)
                },
                4,
            ));
            input.grace.extend(distribution(
                s,
                "grace",
                "<na>",
                |v| match v {
                    "<na>" => Some(0),
                    "acc" => Some(1),
                    "unacc" => Some(2),
                    _ => None,
                },
                3,
            ));
            input.stem.extend(distribution(
                s,
                "stem_dir",
                "<na>",
                |v| match v {
                    "down" => Some(0),
                    "up" => Some(1),
                    "both" => Some(2),
                    _ => None,
                },
                3,
            ));
        } else {
            input.dots.extend([0.0; 4]);
            input.voice.extend([0.0; 4]);
            input.grace.extend([0.0; 3]);
            input.stem.extend([0.0; 3]);
        }
    }
    Ok(TokenBatch {
        symbols: indices,
        input,
    })
}
