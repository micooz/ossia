//! Select staff rows from page ink and detected measure boxes.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{
    box_staves::rows, clean_page, find_staves, staves::find_staves_with_paper_tol, BoxStaff,
    ModelMetadata, Symbol,
};
use anyhow::{Context, Result};
use std::collections::HashSet;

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
fn wide(s: &Symbol) -> bool {
    s.bounds[2] - s.bounds[0] >= (s.bounds[3] - s.bounds[1]) / 2.0
}

/// Build candidate ink staves for a page that has already been unframed.
pub fn ink_staves_from(
    gray: &[u8],
    width: usize,
    height: usize,
    symbols: &[Symbol],
    meta: &ModelMetadata,
) -> Result<Option<Vec<BoxStaff>>> {
    let found = find_staves(gray, width, height)?;
    if found.staves.is_empty() || found.spacing <= 0.0 {
        return Ok(None);
    }
    let mut heights: Vec<_> = symbols
        .iter()
        .filter(|s| family(s, meta).is_ok_and(|f| f == "measure") && s.probability >= 0.5)
        .map(|s| s.bounds[3] - s.bounds[1])
        .collect();
    heights.sort_by(f64::total_cmp);
    let box_spacing = (!heights.is_empty()).then(|| heights[heights.len() / 2] / 4.0);
    let found: Vec<_> = found
        .staves
        .into_iter()
        .filter(|s| box_spacing.is_none_or(|sp| 0.6 * sp <= s.spacing && s.spacing <= 1.6 * sp))
        .collect();
    if found.is_empty() {
        return Ok(None);
    }
    let strong: Vec<_> = symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| family(s, meta).is_ok_and(|f| f == "measure") && s.probability >= 0.25)
        .map(|(i, _)| i)
        .collect();
    if !heights.is_empty() && (found.len() as f64) < 0.8 * rows(symbols, &strong).len() as f64 {
        return Ok(None);
    }
    let mut staves: Vec<_> = found
        .into_iter()
        .map(|s| BoxStaff {
            bars: Vec::new(),
            spacing: s.spacing.max(1.0),
            top: s.top,
            bottom: s.bottom,
            left: s.x0 as f64,
            right: s.x1 as f64,
            line_left: None,
            system: None,
            position: None,
        })
        .collect();
    let mut claimed = HashSet::new();
    for (i, symbol) in symbols.iter().enumerate() {
        if family(symbol, meta)? != "measure" || symbol.probability < 0.08 {
            continue;
        }
        let height = symbol.bounds[3] - symbol.bounds[1];
        let overlap =
            |staff: &BoxStaff| symbol.bounds[3].min(staff.bottom) - symbol.bounds[1].max(staff.top);
        let k = (0..staves.len())
            .max_by(|a, b| {
                overlap(&staves[*a])
                    .total_cmp(&overlap(&staves[*b]))
                    .then_with(|| b.cmp(a))
            })
            .unwrap();
        if overlap(&staves[k]) >= 0.5 * height.min(staves[k].bottom - staves[k].top) {
            staves[k].bars.push(i);
            claimed.insert(i);
        }
    }
    let rest: Vec<_> = symbols
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            family(s, meta).is_ok_and(|f| f == "measure")
                && s.probability >= 0.5
                && !claimed.contains(i)
                && wide(s)
        })
        .map(|(i, _)| i)
        .collect();
    for candidate in rows(symbols, &rest) {
        let mid = (candidate.top + candidate.bottom) / 2.0;
        if !staves
            .iter()
            .any(|s| (mid - (s.top + s.bottom) / 2.0).abs() < 6.0 * s.spacing)
        {
            staves.push(candidate);
        }
    }
    staves.retain(|staff| {
        !staff.bars.is_empty()
            || symbols
                .iter()
                .filter(|s| {
                    family(s, meta).is_ok_and(|f| f == "note" || f == "rest")
                        && s.probability >= 0.5
                        && staff.top - staff.spacing <= cy(s)
                        && cy(s) <= staff.bottom + staff.spacing
                        && staff.left <= cx(s)
                        && cx(s) <= staff.right
                })
                .take(2)
                .count()
                >= 2
    });
    if staves.is_empty() {
        return Ok(None);
    }
    for staff in &mut staves {
        staff
            .bars
            .sort_by(|a, b| cx(&symbols[*a]).total_cmp(&cx(&symbols[*b])));
    }
    staves.sort_by(|a, b| (a.top + a.bottom).total_cmp(&(b.top + b.bottom)));
    Ok(Some(staves))
}

fn staff_score(staves: &[BoxStaff], symbols: &[Symbol], meta: &ModelMetadata) -> usize {
    symbols
        .iter()
        .filter(|s| {
            s.probability >= 0.5
                && family(s, meta).is_ok_and(|f| ["measure", "note", "rest"].contains(&f))
                && staves.iter().any(|st| {
                    st.top - 0.5 * st.spacing <= cy(s)
                        && cy(s) <= st.bottom + 0.5 * st.spacing
                        && st.left - st.spacing <= cx(s)
                        && cx(s) <= st.right + st.spacing
                })
        })
        .count()
}

/// Choose raw or shading-corrected ink staves and locate the line starts.
pub fn ink_staves(
    gray: &[u8],
    width: usize,
    height: usize,
    symbols: &[Symbol],
    meta: &ModelMetadata,
) -> Result<Option<Vec<BoxStaff>>> {
    let mut selected = ink_staves_from(gray, width, height, symbols, meta)?;
    let clean = clean_page(gray, width, height)?;
    let alternative = ink_staves_from(&clean, width, height, symbols, meta)?;
    if let Some(other) = alternative {
        if selected.as_ref().is_none_or(|current| {
            staff_score(&other, symbols, meta) as f64
                > 1.02 * staff_score(current, symbols, meta) as f64
        }) {
            selected = Some(other);
        }
    }
    if let Some(staves) = &mut selected {
        let lines = find_staves_with_paper_tol(gray, width, height, 0.04)?;
        for staff in staves {
            if let Some(found) = lines.staves.iter().find(|s| {
                ((s.top + s.bottom) / 2.0 - (staff.top + staff.bottom) / 2.0).abs() < staff.spacing
            }) {
                staff.line_left = Some(found.x0 as f64);
            }
        }
    }
    Ok(selected)
}
