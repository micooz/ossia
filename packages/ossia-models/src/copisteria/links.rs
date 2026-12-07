//! Infer whether adjacent staves share a system using Copisteria's link model.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{ink::percentile, ink_run, BoxStaff, InkMask, ModelMetadata, Symbol};
use anyhow::{bail, Result};

fn upper(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}
fn edges(symbols: &[Symbol], staff: &BoxStaff, low: f64, high: f64) -> Vec<f64> {
    staff
        .bars
        .iter()
        .take(staff.bars.len().saturating_sub(1))
        .map(|i| &symbols[*i])
        .filter(|s| !s.synthetic && low <= s.bounds[2] && s.bounds[2] <= high)
        .map(|s| s.bounds[2])
        .collect()
}
fn nearest(values: &[f64], target: f64) -> f64 {
    *values
        .iter()
        .min_by(|a, b| (*a - target).abs().total_cmp(&(*b - target).abs()))
        .unwrap()
}
fn braced(symbols: &[Symbol], a: &BoxStaff, b: &BoxStaff, meta: &ModelMetadata) -> bool {
    symbols.iter().any(|s| {
        meta.class(s.class_id)
            .is_some_and(|c| c.split('_').next() == Some("grpSym"))
            && s.probability >= 0.3
            && s.bounds[1] <= (a.top + a.bottom) / 2.0 + a.spacing
            && s.bounds[3] >= (b.top + b.bottom) / 2.0 - b.spacing
            && s.bounds[2] >= a.left.min(b.left) - 6.0 * a.spacing
            && s.bounds[0] <= a.left.min(b.left) + 3.0 * a.spacing
    })
}
fn aligned(symbols: &[Symbol], a: &BoxStaff, b: &BoxStaff) -> bool {
    let sp = (a.spacing + b.spacing) / 2.0;
    let low = a.left.max(b.left) - sp;
    let high = a.right.min(b.right) + sp;
    let ea = edges(symbols, a, low, high);
    let eb = edges(symbols, b, low, high);
    if ea.is_empty() || eb.is_empty() {
        return false;
    }
    let diffs: Vec<f64> = ea
        .iter()
        .map(|x| nearest(&eb, *x) - x)
        .filter(|v| v.abs() <= 2.0 * sp)
        .collect();
    let hits = eb
        .iter()
        .filter(|y| ea.iter().any(|x| (*x - **y).abs() <= 2.0 * sp))
        .count();
    if (diffs.len() as f64) < 0.7 * ea.len() as f64 || (hits as f64) < 0.7 * eb.len() as f64 {
        return false;
    }
    if diffs.len() == 1 {
        return diffs[0].abs() <= 0.5 * sp;
    }
    let middle = upper(diffs.clone());
    diffs.iter().map(|d| (d - middle).abs()).fold(0.0, f64::max) <= 0.6 * sp
}
fn features(
    symbols: &[Symbol],
    a: &BoxStaff,
    b: &BoxStaff,
    gaps: f64,
    count: usize,
    meta: &ModelMetadata,
) -> [f64; 18] {
    let sp = (a.spacing + b.spacing) / 2.0;
    let low = a.left.max(b.left) - sp;
    let high = a.right.min(b.right) + sp;
    let ea = edges(symbols, a, low, high);
    let eb = edges(symbols, b, low, high);
    let (mut hit_ab, mut hit_ba, mut spread, mut offset) = (0.0, 0.0, 3.0, 3.0);
    if !ea.is_empty() && !eb.is_empty() {
        let good: Vec<f64> = ea
            .iter()
            .map(|x| nearest(&eb, *x) - x)
            .filter(|d| d.abs() <= 2.0 * sp)
            .collect();
        hit_ab = good.len() as f64 / ea.len() as f64;
        hit_ba = eb
            .iter()
            .filter(|y| ea.iter().any(|x| (*x - **y).abs() <= 2.0 * sp))
            .count() as f64
            / eb.len() as f64;
        if !good.is_empty() {
            let med = upper(good.clone());
            offset = (med.abs() / sp).min(3.0);
            spread = if good.len() > 1 {
                (good.iter().map(|x| (x - med).abs()).fold(0.0, f64::max) / sp).min(3.0)
            } else {
                1.5
            };
        }
    }
    let gap = (b.top - a.bottom) / sp;
    [
        f64::from(braced(symbols, a, b, meta)),
        (ea.len() as f64).ln_1p(),
        (eb.len() as f64).ln_1p(),
        hit_ab,
        hit_ba,
        spread,
        offset,
        gap.min(30.0) / 10.0,
        (gap / gaps.max(1e-3)).min(5.0),
        ((a.left - b.left).abs() / sp).min(10.0) / 5.0,
        ((a.right - b.right).abs() / sp).min(10.0) / 5.0,
        f64::from(a.bars.len() == b.bars.len()),
        f64::from(a.bars.len() <= 2 || b.bars.len() <= 2),
        (count as f64).ln(),
        f64::from(aligned(symbols, a, b)),
        f64::from(spread <= 0.6),
        hit_ab.min(hit_ba),
        1.0,
    ]
}

/// Calculate learned link probabilities for adjacent staff rows.
pub fn system_link_probabilities(
    symbols: &[Symbol],
    staves: &[BoxStaff],
    meta: &ModelMetadata,
) -> Result<Vec<f64>> {
    if staves.iter().any(|s| {
        s.spacing <= 0.0 || !s.spacing.is_finite() || s.bars.iter().any(|i| *i >= symbols.len())
    }) {
        bail!("invalid staff for Copisteria system linking");
    }
    if staves.len() < 2 {
        return Ok(Vec::new());
    }
    let gaps = upper(
        staves
            .windows(2)
            .map(|w| (w[1].top - w[0].bottom) / w[0].spacing)
            .collect(),
    );
    Ok(staves
        .windows(2)
        .map(|w| {
            let f = features(symbols, &w[0], &w[1], gaps, staves.len(), meta);
            let z: f64 = f.iter().zip(meta.link_weights()).map(|(a, b)| a * b).sum();
            1.0 / (1.0 + (-z).exp())
        })
        .collect())
}

/// Decode adjacent links while favouring a consistent number of staves per system.
pub fn decode_system_links(probabilities: &[f64]) -> Result<Vec<bool>> {
    if probabilities
        .iter()
        .any(|p| !p.is_finite() || !(0.0..=1.0).contains(p))
    {
        bail!("invalid system-link probability");
    }
    let free: Vec<bool> = probabilities.iter().map(|p| *p >= 0.5).collect();
    let log_prob = |links: &[bool]| -> f64 {
        probabilities
            .iter()
            .zip(links)
            .map(|(p, link)| (if *link { *p } else { 1.0 - p }).max(1e-9).ln())
            .sum()
    };
    let free_score = log_prob(&free);
    let mut best = free.clone();
    let mut uniform = false;
    let n = probabilities.len() + 1;
    for k in 1..=n {
        if !n.is_multiple_of(k) {
            continue;
        }
        let candidate: Vec<bool> = (0..n - 1).map(|i| !(i + 1).is_multiple_of(k)).collect();
        let score = log_prob(&candidate);
        if score >= free_score - 3.0 && (!uniform || score > log_prob(&best)) {
            best = candidate;
            uniform = true;
        }
    }
    Ok(best)
}

/// Correct learned links using ink between adjacent measure-box staff rows.
pub fn correct_system_links(
    links: &mut [bool],
    symbols: &[Symbol],
    staves: &[BoxStaff],
    mask: &InkMask,
    page: &[u8],
    meta: &ModelMetadata,
) -> Result<()> {
    if links.len() != staves.len().saturating_sub(1)
        || mask.width.checked_mul(mask.height) != Some(mask.data.len())
        || page.len() != mask.data.len()
    {
        bail!("invalid Copisteria system-link ink inputs");
    }
    if staves.len() < 2 {
        return Ok(());
    }
    let page_left = staves.iter().map(|s| s.left).reduce(f64::min).unwrap();
    let paper = percentile(page, 50.0);
    let dark = percentile(page, 1.0);
    for k in 1..staves.len() {
        let a = &staves[k - 1];
        let b = &staves[k];
        let sp = (a.spacing + b.spacing) / 2.0;
        let y0 = a.bottom + 1.0;
        let y1 = b.top - 1.0;
        let low = (page_left.min(a.left).min(b.left) - 3.0 * sp).trunc() as isize;
        let high = (a.left.min(b.left) + sp).trunc() as isize;
        let line_start =
            |staff: &BoxStaff| staff.line_left.map_or(staff.left, |x| staff.left.max(x));
        let line_high = (line_start(a).min(line_start(b)) + sp).trunc() as isize;
        let mut left: f64 = 0.0;
        let mut x = low.max(0);
        while x <= high {
            left = left.max(ink_run(mask, x as f64, y0, y1, 2));
            x += 2;
        }
        let barlines: Vec<&Symbol> = symbols
            .iter()
            .filter(|s| {
                meta.class(s.class_id)
                    .is_some_and(|c| c.split('_').next() == Some("barLine"))
                    && s.probability >= 0.5
                    && s.staff.is_none()
                    && a.top - sp <= (s.bounds[1] + s.bounds[3]) / 2.0
                    && (s.bounds[1] + s.bounds[3]) / 2.0 <= a.bottom + sp
                    && a.left.max(b.left) <= (s.bounds[0] + s.bounds[2]) / 2.0
                    && (s.bounds[0] + s.bounds[2]) / 2.0 <= a.right.min(b.right)
            })
            .collect();
        let bars = if barlines.is_empty() {
            0.0
        } else {
            barlines
                .iter()
                .filter(|s| ink_run(mask, (s.bounds[0] + s.bounds[2]) / 2.0, y0, y1, 2) >= 0.85)
                .count() as f64
                / barlines.len() as f64
        };
        let mut line: f64 = 0.0;
        if left < 0.85 && bars < 0.5 {
            let mut x = high + 1;
            while x <= line_high {
                line = line.max(ink_run(mask, x as f64, y0, y1, 2));
                x += 2;
            }
            if line < 0.85 {
                line = line.max(pale_line(
                    page,
                    mask.width,
                    mask.height,
                    a,
                    b,
                    page_left,
                    paper,
                    dark,
                ));
            }
        }
        if left >= 0.85 || line >= 0.85 || bars >= 0.5 {
            links[k - 1] = true;
        } else if left < 0.4 && bars < 0.1 {
            links[k - 1] = false;
        } else if braced(symbols, a, b, meta) {
            links[k - 1] = true;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn pale_line(
    page: &[u8],
    width: usize,
    height: usize,
    a: &BoxStaff,
    b: &BoxStaff,
    page_left: f64,
    paper: f64,
    dark: f64,
) -> f64 {
    let ya = ((a.bottom + 1.0).round_ties_even() as isize).clamp(0, height as isize) as usize;
    let yb = ((b.top - 1.0).round_ties_even() as isize).clamp(0, height as isize) as usize;
    if yb.saturating_sub(ya) < 2 {
        return 0.0;
    }
    let sp = (a.spacing + b.spacing) / 2.0;
    let lo = (page_left.min(a.left).min(b.left) - 3.0 * sp).trunc() as isize;
    let line_start = |staff: &BoxStaff| staff.line_left.map_or(staff.left, |x| staff.left.max(x));
    let hi = (line_start(a).min(line_start(b)) + sp).trunc() as isize;
    let threshold = paper - 0.12 * (paper - dark).max(1.0);
    let run = |x0: isize, x1: isize| -> f64 {
        let x0 = x0.clamp(0, width as isize) as usize;
        let x1 = x1.clamp(0, width as isize) as usize;
        if x1 <= x0 {
            return 0.0;
        }
        (ya..yb)
            .filter(|y| {
                page[*y * width + x0..*y * width + x1]
                    .iter()
                    .any(|v| f64::from(*v) < threshold)
            })
            .count() as f64
            / (yb - ya) as f64
    };
    let away = (sp.round_ties_even() as isize).max(3);
    let start = (away + 1).max(lo);
    let end = (width as isize - away - 1).min(hi);
    let mut best: f64 = 0.0;
    for x in start..=end {
        let value = run(x - 1, x + 2);
        if value > best
            && run(x - away - 1, x - away + 1) < 0.5
            && run(x + away - 1, x + away + 1) < 0.5
        {
            best = value;
        }
    }
    best
}
