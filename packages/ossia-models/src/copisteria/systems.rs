//! Reconcile measures across staves linked into a system.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{
    correct_system_links, decode_system_links, ink_run, ink_segment::segment_ink_system_with_cuts,
    system_link_probabilities, BoxStaff, InkMask, ModelMetadata, Symbol,
};
use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashSet};

/// Staff indices and their aligned measure columns within one system.
pub struct BoxSystem {
    pub staves: Vec<usize>,
    pub columns: Vec<Vec<usize>>,
}

fn upper(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}
fn cx(s: &Symbol) -> f64 {
    (s.bounds[0] + s.bounds[2]) / 2.0
}
fn cy(s: &Symbol) -> f64 {
    (s.bounds[1] + s.bounds[3]) / 2.0
}

/// Link measure-box staves into systems, reconciling bar boundaries with ink.
pub fn build_box_systems(
    symbols: &mut Vec<Symbol>,
    staves: &mut [BoxStaff],
    mask: &InkMask,
    page: &[u8],
    meta: &ModelMetadata,
) -> Result<Vec<BoxSystem>> {
    build_systems(symbols, staves, mask, page, meta, None)
}

/// Link ink-derived staff rows and segment them into measures.
pub fn build_ink_systems(
    symbols: &mut Vec<Symbol>,
    staves: &mut [BoxStaff],
    mask: &InkMask,
    page: &[u8],
    meta: &ModelMetadata,
) -> Result<Vec<BoxSystem>> {
    build_systems(symbols, staves, mask, page, meta, Some(&BTreeMap::new()))
}

pub(super) fn build_ink_systems_with_cuts(
    symbols: &mut Vec<Symbol>,
    staves: &mut [BoxStaff],
    mask: &InkMask,
    page: &[u8],
    meta: &ModelMetadata,
    cuts: &BTreeMap<usize, Vec<f64>>,
) -> Result<Vec<BoxSystem>> {
    build_systems(symbols, staves, mask, page, meta, Some(cuts))
}

fn build_systems(
    symbols: &mut Vec<Symbol>,
    staves: &mut [BoxStaff],
    mask: &InkMask,
    page: &[u8],
    meta: &ModelMetadata,
    cuts: Option<&BTreeMap<usize, Vec<f64>>>,
) -> Result<Vec<BoxSystem>> {
    let probabilities = system_link_probabilities(symbols, staves, meta)?;
    let mut links = decode_system_links(&probabilities)?;
    correct_system_links(&mut links, symbols, staves, mask, page, meta)?;
    let mut systems: Vec<BoxSystem> = Vec::new();
    for k in 0..staves.len() {
        if k > 0 && links[k - 1] {
            systems.last_mut().unwrap().staves.push(k);
        } else {
            systems.push(BoxSystem {
                staves: vec![k],
                columns: Vec::new(),
            });
        }
    }
    for (number, system) in systems.iter_mut().enumerate() {
        for (pos, k) in system.staves.iter().copied().enumerate() {
            staves[k].system = Some(number);
            staves[k].position = Some(pos);
        }
        let reference = *system
            .staves
            .iter()
            .max_by(|a, b| {
                let key = |i: usize| {
                    let real = staves[i]
                        .bars
                        .iter()
                        .filter(|n| !symbols[**n].synthetic)
                        .count();
                    let fake = staves[i].bars.len() - real;
                    (real, std::cmp::Reverse(fake))
                };
                key(**a).cmp(&key(**b)).then_with(|| b.cmp(a))
            })
            .unwrap();
        if let Some(cuts) = cuts {
            let forced = cuts.get(&system.staves[0]).map_or(&[][..], Vec::as_slice);
            segment_ink_system_with_cuts(symbols, staves, &system.staves, mask, meta, forced)?;
        } else if system.staves.len() > 1 {
            joint_bars(symbols, staves, &system.staves, mask, meta)?;
        }
        let refs: Vec<[f64; 4]> = staves[reference]
            .bars
            .iter()
            .map(|i| symbols[*i].bounds)
            .collect();
        system.columns = system
            .staves
            .iter()
            .map(|k| {
                staves[*k]
                    .bars
                    .iter()
                    .map(|i| {
                        let b = symbols[*i].bounds;
                        (0..refs.len())
                            .max_by(|a, c| {
                                let overlap =
                                    |j: usize| b[2].min(refs[j][2]) - b[0].max(refs[j][0]);
                                overlap(*a).total_cmp(&overlap(*c)).then_with(|| c.cmp(a))
                            })
                            .unwrap_or(0)
                    })
                    .collect()
            })
            .collect();
    }
    Ok(systems)
}

fn joint_bars(
    symbols: &mut Vec<Symbol>,
    staves: &mut [BoxStaff],
    ids: &[usize],
    mask: &InkMask,
    meta: &ModelMetadata,
) -> Result<()> {
    if ids.iter().any(|i| staves[*i].bars.is_empty()) {
        return Ok(());
    }
    let spacing = ids.iter().map(|i| staves[*i].spacing).sum::<f64>() / ids.len() as f64;
    let left = ids
        .iter()
        .map(|i| symbols[staves[*i].bars[0]].bounds[0])
        .reduce(f64::min)
        .unwrap();
    let right = ids
        .iter()
        .map(|i| symbols[*staves[*i].bars.last().unwrap()].bounds[2])
        .reduce(f64::max)
        .unwrap();
    let mut candidates: Vec<(f64, usize)> = Vec::new();
    for (position, id) in ids.iter().copied().enumerate() {
        let staff = &staves[id];
        for i in staff.bars.iter().take(staff.bars.len() - 1) {
            if !symbols[*i].synthetic {
                candidates.push((symbols[*i].bounds[2], position));
            }
        }
        for s in symbols.iter() {
            if meta
                .class(s.class_id)
                .is_some_and(|c| c.split('_').next() == Some("barLine"))
                && s.probability >= 0.4
                && staff.top - spacing <= cy(s)
                && cy(s) <= staff.bottom + spacing
            {
                candidates.push((cx(s), position));
            }
        }
    }
    candidates.retain(|(x, _)| left + 3.0 * spacing < *x && *x < right - 1.5 * spacing);
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut groups: Vec<Vec<(f64, usize)>> = Vec::new();
    for c in candidates {
        if let Some(last) = groups.last_mut() {
            if c.0 - last.last().unwrap().0 <= spacing {
                last.push(c);
                continue;
            }
        }
        groups.push(vec![c]);
    }
    let mut cuts = vec![left];
    for group in groups {
        let x = upper(group.iter().map(|c| c.0).collect());
        let seen: HashSet<usize> = group.iter().map(|c| c.1).collect();
        let evidence = ids
            .iter()
            .enumerate()
            .filter(|(j, id)| {
                seen.contains(j)
                    || ink_run(
                        mask,
                        x,
                        staves[**id].top + 1.0,
                        staves[**id].bottom - 1.0,
                        1,
                    ) >= 0.9
            })
            .count();
        if evidence as f64 >= 2.0f64.max(0.75 * ids.len() as f64) {
            cuts.push(x);
        }
    }
    cuts.push(right);
    let measure = meta.class_id("measure").context("missing measure class")?;
    for id in ids.iter().copied() {
        let old = staves[id].bars.clone();
        let mut fresh = Vec::new();
        for pair in cuts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let matched = old.iter().copied().find(|i| {
                !symbols[*i].synthetic
                    && (symbols[*i].bounds[0] - a).abs() < 1.5 * spacing
                    && (symbols[*i].bounds[2] - b).abs() < 1.5 * spacing
            });
            if let Some(i) = matched {
                symbols[i].bounds[0] = a;
                symbols[i].bounds[2] = b;
                fresh.push(i);
            } else {
                let mut bands: Vec<usize> = old
                    .iter()
                    .copied()
                    .filter(|i| symbols[*i].bounds[0] < b && symbols[*i].bounds[2] > a)
                    .collect();
                if bands.is_empty() {
                    bands.clone_from(&old);
                }
                let top = upper(bands.iter().map(|i| symbols[*i].bounds[1]).collect());
                let bottom = upper(bands.iter().map(|i| symbols[*i].bounds[3]).collect());
                let index = symbols.len();
                symbols.push(Symbol {
                    class_id: measure,
                    posterior: vec![(measure, 1.0)],
                    probability: 0.0,
                    count: 0,
                    bounds: [a, top, b, bottom],
                    attributes: BTreeMap::new(),
                    attribute_probability: BTreeMap::new(),
                    attribute_distribution: BTreeMap::new(),
                    staff: None,
                    bar: None,
                    synthetic: true,
                });
                fresh.push(index);
            }
        }
        staves[id].bars = fresh;
        staves[id].left = left;
        staves[id].right = right;
    }
    Ok(())
}
