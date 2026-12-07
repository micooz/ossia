//! Measure-box staff grouping adapted from Copisteria's geometric front end.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{ModelMetadata, Symbol};
use anyhow::{Context, Result};

/// One detected staff row and its ordered measure-symbol indices.
#[derive(Debug)]
pub struct BoxStaff {
    pub bars: Vec<usize>,
    pub spacing: f64,
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
    /// Detected left edge of the staff lines, when using ink layout.
    pub line_left: Option<f64>,
    pub system: Option<usize>,
    pub position: Option<usize>,
}

fn family<'a>(symbol: &Symbol, metadata: &'a ModelMetadata) -> Result<&'a str> {
    let name = metadata
        .class(symbol.class_id)
        .context("unknown Copista class")?;
    Ok(name.split('_').next().unwrap_or(name))
}
fn cx(symbol: &Symbol) -> f64 {
    (symbol.bounds[0] + symbol.bounds[2]) / 2.0
}
fn cy(symbol: &Symbol) -> f64 {
    (symbol.bounds[1] + symbol.bounds[3]) / 2.0
}
fn wide(symbol: &Symbol) -> bool {
    symbol.bounds[2] - symbol.bounds[0] >= (symbol.bounds[3] - symbol.bounds[1]) / 2.0
}
fn root(parent: &[usize], mut index: usize) -> usize {
    while parent[index] != index {
        index = parent[index];
    }
    index
}
fn upper(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

pub(super) fn rows(symbols: &[Symbol], bars: &[usize]) -> Vec<BoxStaff> {
    let mut parents: Vec<usize> = (0..bars.len()).collect();
    for a in 0..bars.len() {
        let first = symbols[bars[a]].bounds;
        for b in a + 1..bars.len() {
            let second = symbols[bars[b]].bounds;
            let overlap = first[3].min(second[3]) - first[1].max(second[1]);
            if overlap < 0.5 * (first[3] - first[1]).min(second[3] - second[1]) {
                continue;
            }
            let horizontal = first[2].min(second[2]) - first[0].max(second[0]);
            if horizontal < 0.5 * (first[2] - first[0]).min(second[2] - second[0]) {
                let ra = root(&parents, a);
                let rb = root(&parents, b);
                parents[ra] = rb;
            }
        }
    }
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for (index, bar) in bars.iter().copied().enumerate() {
        let r = root(&parents, index);
        if let Some((_, list)) = groups.iter_mut().find(|(key, _)| *key == r) {
            list.push(bar);
        } else {
            groups.push((r, vec![bar]));
        }
    }
    let mut staves = Vec::new();
    for (_, mut members) in groups {
        members.sort_by(|a, b| cx(&symbols[*a]).total_cmp(&cx(&symbols[*b])));
        let mut kept: Vec<usize> = Vec::new();
        for i in members {
            if let Some(last) = kept.last_mut() {
                let previous = &symbols[*last];
                let current = &symbols[i];
                let overlap = previous.bounds[2].min(current.bounds[2])
                    - previous.bounds[0].max(current.bounds[0]);
                if overlap
                    > 0.5
                        * (previous.bounds[2] - previous.bounds[0])
                            .min(current.bounds[2] - current.bounds[0])
                {
                    if current.probability > previous.probability {
                        *last = i;
                    }
                    continue;
                }
            }
            kept.push(i);
        }
        let top = upper(kept.iter().map(|i| symbols[*i].bounds[1]).collect());
        let bottom = upper(kept.iter().map(|i| symbols[*i].bounds[3]).collect());
        let left = symbols[kept[0]].bounds[0];
        let right = symbols[*kept.last().unwrap()].bounds[2];
        staves.push(BoxStaff {
            bars: kept,
            spacing: ((bottom - top) / 4.0).max(1.0),
            top,
            bottom,
            left,
            right,
            line_left: None,
            system: None,
            position: None,
        });
    }
    staves.sort_by(|a, b| (a.top + a.bottom).total_cmp(&(b.top + b.bottom)));
    staves
}

/// Group confident measure boxes into staves, including corroborated weak rows.
pub fn box_staves(symbols: &[Symbol], metadata: &ModelMetadata) -> Result<Vec<BoxStaff>> {
    let families: Vec<&str> = symbols
        .iter()
        .map(|s| family(s, metadata))
        .collect::<Result<_>>()?;
    let strong: Vec<usize> = symbols
        .iter()
        .enumerate()
        .filter(|(i, s)| families[*i] == "measure" && s.probability >= 0.25 && wide(s))
        .map(|(i, _)| i)
        .collect();
    let mut staves = rows(symbols, &strong);
    let weak: Vec<usize> = symbols
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            families[*i] == "measure"
                && s.probability >= 0.08
                && s.probability < 0.25
                && wide(s)
                && !staves
                    .iter()
                    .any(|st| (cy(s) - (st.top + st.bottom) / 2.0).abs() < 5.0 * st.spacing)
        })
        .map(|(i, _)| i)
        .collect();
    for staff in rows(symbols, &weak) {
        let held = symbols
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                ["note", "rest", "clef"].contains(&families[*i])
                    && s.probability >= 0.3
                    && staff.left <= cx(s)
                    && cx(s) <= staff.right
                    && staff.top - 0.5 * staff.spacing <= cy(s)
                    && cy(s) <= staff.bottom + 0.5 * staff.spacing
            })
            .count();
        if held >= 3 {
            staves.push(staff);
        }
    }
    staves.sort_by(|a, b| (a.top + a.bottom).total_cmp(&(b.top + b.bottom)));
    Ok(staves)
}

/// Assign each symbol to its nearest staff and measure, using predicted staff positions.
pub fn assign_staff(
    symbols: &mut [Symbol],
    staves: &[BoxStaff],
    metadata: &ModelMetadata,
) -> Result<()> {
    let left = staves
        .iter()
        .map(|s| s.left)
        .reduce(f64::min)
        .unwrap_or(0.0);
    let right = staves
        .iter()
        .map(|s| s.right)
        .reduce(f64::max)
        .unwrap_or(0.0);
    for (k, staff) in staves.iter().enumerate() {
        for (j, &i) in staff.bars.iter().enumerate() {
            let symbol = symbols.get_mut(i).context("invalid staff measure index")?;
            symbol.staff = Some(k);
            symbol.bar = Some(j);
        }
    }
    for i in 0..symbols.len() {
        if symbols[i].staff.is_some() {
            continue;
        }
        let name = metadata
            .class(symbols[i].class_id)
            .context("unknown Copista class")?;
        let fam = name.split('_').next().unwrap_or(name);
        if fam == "measure" {
            continue;
        }
        let x = if name == "barLine_repeat_start" {
            symbols[i].bounds[2]
        } else {
            cx(&symbols[i])
        };
        let y = cy(&symbols[i]);
        let pos = if (fam == "note" || fam == "rest")
            && symbols[i]
                .attribute_probability
                .get("staff_position")
                .copied()
                .unwrap_or(1.0)
                >= 0.5
        {
            symbols[i]
                .attributes
                .get("staff_position")
                .and_then(|x| x.parse::<i32>().ok())
                .filter(|p| p.abs() < 20)
        } else {
            None
        };
        let mut best = None;
        let mut cost = f64::INFINITY;
        for (k, staff) in staves.iter().enumerate() {
            if x < left - 4.0 * staff.spacing || x > right + 4.0 * staff.spacing {
                continue;
            }
            let mut bar = None;
            let mut distance = f64::INFINITY;
            for (j, &index) in staff.bars.iter().enumerate() {
                let b = symbols
                    .get(index)
                    .context("invalid staff measure index")?
                    .bounds;
                let d = if b[0] <= x && x <= b[2] {
                    0.0
                } else {
                    (x - b[0]).abs().min((x - b[2]).abs())
                };
                if d < distance {
                    distance = d;
                    bar = Some(j);
                }
            }
            let Some(j) = bar else { continue };
            let measure = &symbols[staff.bars[j]];
            let (y0, y1, sp) = if measure.synthetic {
                (staff.top, staff.bottom, staff.spacing)
            } else {
                (
                    measure.bounds[1],
                    measure.bounds[3],
                    ((measure.bounds[3] - measure.bounds[1]) / 4.0).max(1.0),
                )
            };
            let mut d = 0.0f64.max(y0 - y).max(y - y1) / sp;
            if let Some(pos) = pos.filter(|_| fam == "note") {
                let implied = ((y0 + y1) / 2.0 - y) / (sp / 2.0);
                let position_cost = (implied - f64::from(pos)).abs() / 2.0;
                d = if d > 0.0 {
                    (d + 1.0).min(position_cost)
                } else {
                    position_cost
                };
            }
            if d < cost {
                cost = d;
                best = Some((k, j));
            }
        }
        if cost <= 10.0 {
            if let Some((staff, bar)) = best {
                symbols[i].staff = Some(staff);
                symbols[i].bar = Some(bar);
            }
        }
    }
    Ok(())
}
