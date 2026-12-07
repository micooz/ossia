//! Repair and align measure boxes using nearby note and bar-line detections.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{assign_staff, BoxStaff, ModelMetadata, Symbol};
use anyhow::{Context, Result};
use std::collections::BTreeMap;

fn family<'a>(s: &Symbol, meta: &'a ModelMetadata) -> Result<&'a str> {
    let name = meta.class(s.class_id).context("unknown Copista class")?;
    Ok(name.split('_').next().unwrap_or(name))
}
fn cx(s: &Symbol) -> f64 {
    (s.bounds[0] + s.bounds[2]) / 2.0
}
fn cy(s: &Symbol) -> f64 {
    (s.bounds[1] + s.bounds[3]) / 2.0
}

fn band(symbols: &[Symbol], staff: &BoxStaff, x: f64) -> (f64, f64) {
    let id = *staff
        .bars
        .iter()
        .min_by(|a, b| {
            let distance = |i: usize| {
                let b = symbols[i].bounds;
                if b[0] <= x && x <= b[2] {
                    0.0
                } else {
                    (x - b[0]).abs().min((x - b[2]).abs())
                }
            };
            distance(**a).total_cmp(&distance(**b))
        })
        .unwrap();
    let symbol = &symbols[id];
    if symbol.synthetic {
        (staff.top, staff.bottom)
    } else {
        (symbol.bounds[1], symbol.bounds[3])
    }
}

/// Insert synthetic measures where notes occur outside detected measure boxes.
pub fn fill_box_gaps(
    symbols: &mut Vec<Symbol>,
    staves: &mut [BoxStaff],
    meta: &ModelMetadata,
) -> Result<()> {
    assign_staff(symbols, staves, meta)?;
    let measure = meta.class_id("measure").context("missing measure class")?;
    for (k, staff) in staves.iter_mut().enumerate() {
        if staff.bars.is_empty() {
            continue;
        }
        let boxes: Vec<[f64; 4]> = staff.bars.iter().map(|i| symbols[*i].bounds).collect();
        let loose: Vec<usize> = symbols
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.staff == Some(k)
                    && family(s, meta).is_ok_and(|f| f == "note" || f == "rest")
                    && s.probability >= 0.25
                    && !boxes.iter().any(|b| {
                        b[0] - 0.5 * staff.spacing <= cx(s) && cx(s) <= b[2] + 0.5 * staff.spacing
                    })
            })
            .map(|(i, _)| i)
            .collect();
        if loose.is_empty() {
            continue;
        }
        let mut edges = vec![(f64::NEG_INFINITY, boxes[0][0])];
        for w in boxes.windows(2) {
            edges.push((w[0][2], w[1][0]));
        }
        edges.push((boxes.last().unwrap()[2], f64::INFINITY));
        let mut spans = Vec::new();
        for (mut left, mut right) in edges {
            let inside: Vec<usize> = loose
                .iter()
                .copied()
                .filter(|i| left <= cx(&symbols[*i]) && cx(&symbols[*i]) <= right)
                .collect();
            if inside.is_empty() {
                continue;
            }
            if left == f64::NEG_INFINITY {
                left = inside
                    .iter()
                    .map(|i| symbols[*i].bounds[0])
                    .reduce(f64::min)
                    .unwrap()
                    - 1.5 * staff.spacing;
            }
            if right == f64::INFINITY {
                right = inside
                    .iter()
                    .map(|i| symbols[*i].bounds[2])
                    .reduce(f64::max)
                    .unwrap()
                    + 1.5 * staff.spacing;
            }
            if right - left < 1.5 * staff.spacing {
                continue;
            }
            let mut cuts: Vec<f64> = symbols
                .iter()
                .filter(|s| {
                    s.staff == Some(k)
                        && family(s, meta).is_ok_and(|f| f == "barLine")
                        && s.probability >= 0.5
                        && left + staff.spacing < cx(s)
                        && cx(s) < right - staff.spacing
                })
                .map(cx)
                .collect();
            cuts.sort_by(f64::total_cmp);
            let mut positions = vec![left];
            positions.extend(cuts);
            positions.push(right);
            for pair in positions.windows(2) {
                if inside
                    .iter()
                    .any(|i| pair[0] <= cx(&symbols[*i]) && cx(&symbols[*i]) <= pair[1])
                {
                    spans.push((pair[0], pair[1]));
                }
            }
        }
        let mut added = Vec::new();
        for (left, right) in spans {
            let (top, bottom) = band(symbols, staff, (left + right) / 2.0);
            let id = symbols.len();
            symbols.push(Symbol {
                class_id: measure,
                posterior: vec![(measure, 1.0)],
                probability: 0.0,
                count: 0,
                bounds: [left, top, right, bottom],
                attributes: BTreeMap::new(),
                attribute_probability: BTreeMap::new(),
                attribute_distribution: BTreeMap::new(),
                staff: None,
                bar: None,
                synthetic: true,
            });
            added.push(id);
        }
        staff.bars.extend(added);
        staff
            .bars
            .sort_by(|a, b| cx(&symbols[*a]).total_cmp(&cx(&symbols[*b])));
        staff.left = staff.left.min(symbols[staff.bars[0]].bounds[0]);
        staff.right = staff
            .right
            .max(symbols[*staff.bars.last().unwrap()].bounds[2]);
    }
    for s in symbols {
        s.staff = None;
        s.bar = None;
    }
    Ok(())
}

/// Align neighbouring measure edges to detected bar lines.
pub fn snap_box_bars(
    symbols: &mut [Symbol],
    staves: &mut [BoxStaff],
    meta: &ModelMetadata,
) -> Result<()> {
    let lines: Vec<usize> = symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| family(s, meta).is_ok_and(|f| f == "barLine") && s.probability >= 0.4)
        .map(|(i, _)| i)
        .collect();
    for staff in staves {
        for j in 1..staff.bars.len() {
            let ai = staff.bars[j - 1];
            let bi = staff.bars[j];
            let a = symbols[ai].bounds;
            let b = symbols[bi].bounds;
            let low = a[2].min(b[0]) - 4.0 * staff.spacing;
            let high = a[2].max(b[0]) + 4.0 * staff.spacing;
            let midpoint = (a[2] + b[0]) / 2.0;
            let candidate = lines
                .iter()
                .copied()
                .filter(|i| {
                    let s = &symbols[*i];
                    low <= cx(s)
                        && cx(s) <= high
                        && staff.top - staff.spacing <= cy(s)
                        && cy(s) <= staff.bottom + staff.spacing
                })
                .min_by(|i, j| {
                    (cx(&symbols[*i]) - midpoint)
                        .abs()
                        .total_cmp(&(cx(&symbols[*j]) - midpoint).abs())
                });
            let x = if let Some(i) = candidate {
                cx(&symbols[i])
            } else if a[2] > b[0] {
                midpoint
            } else {
                continue;
            };
            if a[0] < x && x < b[2] {
                symbols[ai].bounds[2] = x;
                symbols[bi].bounds[0] = x;
            }
        }
        let mut kept = Vec::new();
        for (j, &index) in staff.bars.iter().enumerate() {
            if symbols[index].synthetic
                && symbols[index].bounds[2] - symbols[index].bounds[0] < 1.5 * staff.spacing
                && j + 1 < staff.bars.len()
            {
                symbols[staff.bars[j + 1]].bounds[0] = symbols[index].bounds[0];
            } else {
                kept.push(index);
            }
        }
        staff.bars = kept;
    }
    Ok(())
}
