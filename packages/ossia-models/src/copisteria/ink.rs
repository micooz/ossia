//! Page-relative ink and scan-frame processing, adapted from Copisteria.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use anyhow::{bail, Result};

/// Binary page ink with the source page dimensions.
pub struct InkMask {
    pub data: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

pub(super) fn validate(gray: &[u8], width: usize, height: usize) -> Result<()> {
    if width == 0
        || height == 0
        || width > 20_000
        || height > 20_000
        || width.checked_mul(height) != Some(gray.len())
        || gray.len() > 100_000_000
    {
        bail!("invalid Copisteria ink image");
    }
    Ok(())
}
pub(super) fn percentile(gray: &[u8], q: f64) -> f64 {
    let mut histogram = [0usize; 256];
    for &v in gray {
        histogram[v as usize] += 1;
    }
    let rank = (gray.len() - 1) as f64 * q / 100.0;
    let lo = rank.floor() as usize;
    let hi = (lo + 1).min(gray.len() - 1);
    let lookup = |index: usize| -> f64 {
        let mut n = 0;
        for (v, count) in histogram.iter().enumerate() {
            n += count;
            if n > index {
                return v as f64;
            }
        }
        255.0
    };
    let a = lookup(lo);
    let b = lookup(hi);
    let fraction = rank - lo as f64;
    if fraction >= 0.5 {
        b - (b - a) * (1.0 - fraction)
    } else {
        a + (b - a) * fraction
    }
}
fn dark(gray: &[u8]) -> Vec<u8> {
    let paper = percentile(gray, 50.0);
    let ink = percentile(gray, 1.0);
    let cutoff = paper - 0.35 * (paper - ink).max(1.0);
    gray.iter()
        .map(|v| u8::from(f64::from(*v) < cutoff))
        .collect()
}
fn median(values: &[f64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n.is_multiple_of(2) {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    } else {
        v[n / 2]
    }
}
fn sheet_edges(paper: &[f64]) -> (usize, usize) {
    let n = paper.len();
    let middle = &paper[n / 4..3 * n / 4];
    if middle.is_empty() {
        return (0, n);
    }
    let edge = 0.5 * median(middle);
    let sliver = (n / 100).max(2);
    let margin = ((n as f64 * 0.005).round_ties_even() as usize).max(2);
    let inward = |v: &[f64]| {
        let mut k = 0;
        while k < sliver && k < n && v[k] >= edge {
            k += 1;
        }
        if k == n || v[k] >= edge {
            return 0;
        }
        while k < n && v[k] < edge {
            k += 1;
        }
        if k as f64 <= 0.35 * n as f64 {
            k + margin
        } else {
            0
        }
    };
    let a = inward(paper);
    let b = n - inward(&paper.iter().rev().copied().collect::<Vec<_>>());
    if b > a {
        (a, b)
    } else {
        (0, n)
    }
}

pub(super) fn frame_bounds(
    mask: &[u8],
    width: usize,
    height: usize,
) -> (usize, usize, usize, usize) {
    let (mut x0, mut y0, mut x1, mut y1) = (0, 0, width, height);
    for _ in 0..2 {
        let mut cols = vec![0.0; width];
        let mut rows = vec![0.0; height];
        for y in y0..y1 {
            for x in 0..width {
                cols[x] += f64::from(mask[y * width + x]);
            }
        }
        for y in 0..height {
            let sum: usize = (x0..x1).map(|x| usize::from(mask[y * width + x])).sum();
            rows[y] = 1.0 - sum as f64 / (x1 - x0).max(1) as f64;
        }
        for x in &mut cols {
            *x = 1.0 - *x / (y1 - y0).max(1) as f64;
        }
        (x0, x1) = sheet_edges(&cols);
        (y0, y1) = sheet_edges(&rows);
    }
    (x0, y0, x1, y1)
}

/// Paint scan-frame pixels with the page's median paper colour.
pub fn unframe_page(gray: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
    validate(gray, width, height)?;
    let mask = dark(gray);
    let (x0, y0, x1, y1) = frame_bounds(&mask, width, height);
    if (x0, y0, x1, y1) == (0, 0, width, height) || x1 <= x0 || y1 <= y0 {
        return Ok(gray.to_vec());
    }
    let mut histogram = [0usize; 256];
    for y in y0..y1 {
        for x in x0..x1 {
            histogram[gray[y * width + x] as usize] += 1;
        }
    }
    let count = (x1 - x0) * (y1 - y0);
    let lookup = |at: usize| {
        let mut sum = 0;
        for (value, n) in histogram.iter().enumerate() {
            sum += n;
            if sum > at {
                return value;
            }
        }
        255
    };
    let fill = if count.is_multiple_of(2) {
        (lookup(count / 2 - 1) + lookup(count / 2)) / 2
    } else {
        lookup(count / 2)
    } as u8;
    let mut result = vec![fill; gray.len()];
    for y in y0..y1 {
        result[y * width + x0..y * width + x1]
            .copy_from_slice(&gray[y * width + x0..y * width + x1]);
    }
    Ok(result)
}

/// Create the binary, frame-excluded ink mask used by page layout.
pub fn ink_mask(gray: &[u8], width: usize, height: usize) -> Result<InkMask> {
    let page = unframe_page(gray, width, height)?;
    Ok(InkMask {
        data: dark(&page),
        width,
        height,
    })
}

/// Fraction of rows containing ink within `reach` pixels of a column.
pub fn ink_run(mask: &InkMask, x: f64, y0: f64, y1: f64, reach: usize) -> f64 {
    let start = (y0.round_ties_even() as isize).clamp(0, mask.height as isize) as usize;
    let end = (y1.round_ties_even() as isize).clamp(0, mask.height as isize) as usize;
    let center = x.round_ties_even() as isize;
    let left = (center - reach as isize).clamp(0, mask.width as isize) as usize;
    let right = (center + reach as isize + 1).clamp(0, mask.width as isize) as usize;
    if end.saturating_sub(start) < 2 {
        return 1.0;
    }
    if right <= left {
        return 0.0;
    }
    let hits = (start..end)
        .filter(|y| {
            mask.data[*y * mask.width + left..*y * mask.width + right]
                .iter()
                .any(|v| *v != 0)
        })
        .count();
    hits as f64 / (end - start) as f64
}
