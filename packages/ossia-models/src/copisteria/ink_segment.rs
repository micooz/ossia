//! Find measure boundaries in systems whose staves were detected from ink.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{ink_run, BoxStaff, InkMask, ModelMetadata, Symbol};
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone)]
struct Candidate {
    x: f64,
    staff: isize,
    kind: &'static str,
    probability: f64,
}
fn cx(s: &Symbol) -> f64 {
    (s.bounds[0] + s.bounds[2]) / 2.0
}
fn cy(s: &Symbol) -> f64 {
    (s.bounds[1] + s.bounds[3]) / 2.0
}
fn family<'a>(s: &Symbol, meta: &'a ModelMetadata) -> Result<&'a str> {
    Ok(meta
        .class(s.class_id)
        .context("invalid Copisteria class")?
        .split('_')
        .next()
        .unwrap())
}
fn upper(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}
fn column_ink(mask: &InkMask, x: isize, y0: isize, y1: isize) -> f64 {
    if y1 <= y0 || x < 0 || x >= mask.width as isize || y0 < 0 || y1 > mask.height as isize {
        return f64::NAN;
    }
    (y0..y1)
        .map(|y| usize::from(mask.data[y as usize * mask.width + x as usize]))
        .sum::<usize>() as f64
        / (y1 - y0) as f64
}

/// Segment a linked ink-staff system into measures.
pub fn segment_ink_system(
    symbols: &mut Vec<Symbol>,
    staves: &mut [BoxStaff],
    ids: &[usize],
    mask: &InkMask,
    meta: &ModelMetadata,
) -> Result<()> {
    segment_ink_system_with_cuts(symbols, staves, ids, mask, meta, &[])
}

/// Segment an ink system using additional bar lines found by the revision pass.
pub fn segment_ink_system_with_cuts(
    symbols: &mut Vec<Symbol>,
    staves: &mut [BoxStaff],
    ids: &[usize],
    mask: &InkMask,
    meta: &ModelMetadata,
    forced: &[f64],
) -> Result<()> {
    if ids.is_empty()
        || ids.iter().any(|i| *i >= staves.len())
        || mask.width.checked_mul(mask.height) != Some(mask.data.len())
    {
        bail!("invalid Copisteria ink system");
    }
    let n = ids.len();
    let spacing = ids.iter().map(|i| staves[*i].spacing).sum::<f64>() / n as f64;
    if !spacing.is_finite() || spacing <= 0.0 {
        bail!("invalid Copisteria ink spacing");
    }
    let left = ids
        .iter()
        .map(|i| staves[*i].left)
        .reduce(f64::min)
        .unwrap();
    let right = ids
        .iter()
        .map(|i| staves[*i].right)
        .reduce(f64::max)
        .unwrap();
    let mut candidates = Vec::new();
    for (j, id) in ids.iter().copied().enumerate() {
        let staff = &staves[id];
        for &i in &staff.bars {
            let bar = symbols.get(i).context("invalid ink measure index")?;
            if bar.probability >= 0.6 && !bar.synthetic {
                for x in [bar.bounds[0], bar.bounds[2]] {
                    candidates.push(Candidate {
                        x,
                        staff: j as isize,
                        kind: "edge",
                        probability: bar.probability,
                    });
                }
            }
        }
        for symbol in symbols.iter() {
            if family(symbol, meta)? == "barLine"
                && symbol.probability >= 0.3
                && staff.top - spacing <= cy(symbol)
                && cy(symbol) <= staff.bottom + spacing
            {
                candidates.push(Candidate {
                    x: cx(symbol),
                    staff: j as isize,
                    kind: "line",
                    probability: symbol.probability,
                });
            }
        }
    }
    if n >= 2 {
        let xa = (left + 2.0 * spacing).trunc() as isize;
        let xb = (right - 1.5 * spacing).trunc() as isize;
        if xb > xa {
            let mut run = None;
            for x in xa..xb {
                let mut cover = f64::INFINITY;
                for id in ids {
                    let s = &staves[*id];
                    let value = column_ink(
                        mask,
                        x,
                        s.top.trunc() as isize + 1,
                        s.bottom.trunc() as isize,
                    );
                    cover = if value.is_nan() {
                        f64::NAN
                    } else {
                        cover.min(value)
                    };
                }
                if n == 2 {
                    let value = column_ink(
                        mask,
                        x,
                        staves[ids[0]].bottom.trunc() as isize + 1,
                        staves[ids[1]].top.trunc() as isize,
                    );
                    cover = if value.is_nan() {
                        f64::NAN
                    } else {
                        cover.min(value)
                    };
                }
                let covered = cover >= 0.97;
                if covered && run.is_none() {
                    run = Some(x);
                }
                if (!covered || x == xb - 1) && run.is_some() {
                    let start = run.take().unwrap();
                    candidates.push(Candidate {
                        x: (start + x - 1) as f64 / 2.0,
                        staff: -1,
                        kind: "ink",
                        probability: 1.0,
                    });
                }
            }
        }
    }
    candidates.retain(|c| left + 2.0 * spacing < c.x && c.x < right - 1.5 * spacing);
    candidates.sort_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then(a.staff.cmp(&b.staff))
            .then(a.kind.cmp(b.kind))
            .then(a.probability.total_cmp(&b.probability))
    });
    let mut clusters: Vec<Vec<Candidate>> = Vec::new();
    for candidate in candidates {
        if let Some(last) = clusters.last_mut() {
            if candidate.x - last.last().unwrap().x <= spacing {
                last.push(candidate);
                continue;
            }
        }
        clusters.push(vec![candidate]);
    }
    let mut xs = vec![left];
    for cluster in clusters {
        let lines: Vec<_> = cluster.iter().filter(|c| c.kind == "line").collect();
        let pool: Vec<_> = if lines.is_empty() {
            cluster.iter().collect()
        } else {
            lines.clone()
        };
        let x = upper(pool.iter().map(|c| c.x).collect());
        let from =
            (pool.iter().map(|c| c.x).reduce(f64::min).unwrap() - 0.5 * spacing).trunc() as isize;
        let to =
            (pool.iter().map(|c| c.x).reduce(f64::max).unwrap() + 0.5 * spacing).trunc() as isize;
        let ink: Vec<_> = ids
            .iter()
            .map(|id| {
                let staff = &staves[*id];
                let mut best = f64::NEG_INFINITY;
                let mut x = from;
                while x <= to {
                    best = best.max(ink_run(
                        mask,
                        x as f64,
                        staff.top + 1.0,
                        staff.bottom - 1.0,
                        2,
                    ));
                    x += 2;
                }
                best >= 0.9
            })
            .collect();
        let with_line: HashSet<_> = lines.iter().map(|c| c.staff).collect();
        let firm = lines
            .iter()
            .map(|c| c.probability)
            .reduce(f64::max)
            .unwrap_or(0.0);
        let ok = if n >= 2 {
            let count = ink.iter().filter(|v| **v).count() as f64;
            (with_line.len() as f64 >= 1.0f64.max(n as f64 / 2.0) && count >= 0.75 * n as f64)
                || with_line.len() as f64 >= 0.75 * n as f64
                || cluster.iter().any(|c| c.kind == "ink")
        } else {
            (ink[0] && (firm >= 0.5 || cluster.iter().filter(|c| c.kind == "edge").count() >= 2))
                || firm >= 0.85
        };
        if ok {
            xs.push(x);
        }
    }
    if forced
        .iter()
        .any(|x| !x.is_finite() || *x <= left || *x >= right)
    {
        bail!("invalid forced Copisteria measure boundary");
    }
    xs.extend_from_slice(forced);
    xs[1..].sort_by(f64::total_cmp);
    xs.push(right);
    while xs.len() > 2 {
        let k = (0..xs.len() - 1)
            .min_by(|a, b| {
                (xs[*a + 1] - xs[*a])
                    .total_cmp(&(xs[*b + 1] - xs[*b]))
                    .then(a.cmp(b))
            })
            .unwrap();
        if xs[k + 1] - xs[k] >= 2.0 * spacing {
            break;
        }
        xs.remove(if k == 0 { k + 1 } else { k });
    }
    let music: Vec<_> = symbols
        .iter()
        .filter(|s| {
            s.probability >= 0.4
                && family(s, meta).is_ok_and(|f| {
                    ["note", "rest", "mRest", "multiRest", "mRpt", "multiRpt"].contains(&f)
                })
                && staves[ids[0]].top - 4.0 * spacing <= cy(s)
                && cy(s) <= staves[*ids.last().unwrap()].bottom + 4.0 * spacing
        })
        .map(cx)
        .collect();
    let empty = |a: f64, b: f64| !music.iter().any(|x| a <= *x && *x <= b);
    while xs.len() > 2 && empty(xs[xs.len() - 2], xs[xs.len() - 1]) {
        xs.remove(xs.len() - 2);
    }
    while xs.len() > 2 && empty(xs[0], xs[1]) {
        xs.remove(1);
    }
    let mut k = 1;
    while k < xs.len().saturating_sub(2) {
        let (a, b) = (xs[k], xs[k + 1]);
        if b - a < 4.0 * spacing && empty(a, b) {
            xs.splice(k..k + 2, [(a + b) / 2.0]);
        } else {
            k += 1;
        }
    }
    let measure = meta
        .class_id("measure")
        .context("missing Copisteria measure class")?;
    for &id in ids {
        let old = staves[id].bars.clone();
        let mut fresh = Vec::new();
        for pair in xs.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let matched = old
                .iter()
                .copied()
                .filter(|i| {
                    !symbols[*i].synthetic
                        && (symbols[*i].bounds[0] - a).abs() < 1.5 * spacing
                        && (symbols[*i].bounds[2] - b).abs() < 1.5 * spacing
                })
                .max_by(|i, j| {
                    symbols[*i]
                        .probability
                        .total_cmp(&symbols[*j].probability)
                        .then_with(|| j.cmp(i))
                });
            if let Some(i) = matched {
                symbols[i].bounds[0] = a;
                symbols[i].bounds[2] = b;
                fresh.push(i);
            } else {
                let i = symbols.len();
                symbols.push(Symbol {
                    class_id: measure,
                    posterior: vec![(measure, 1.0)],
                    probability: 0.0,
                    count: 0,
                    bounds: [a, staves[id].top, b, staves[id].bottom],
                    attributes: BTreeMap::new(),
                    attribute_probability: BTreeMap::new(),
                    attribute_distribution: BTreeMap::new(),
                    staff: None,
                    bar: None,
                    synthetic: true,
                });
                fresh.push(i);
            }
        }
        staves[id].bars = fresh;
        staves[id].left = left;
        staves[id].right = right;
    }
    Ok(())
}
