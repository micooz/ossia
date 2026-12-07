//! Page preparation using Pillow-compatible 8-bit Lanczos resampling.
//! Based on the Copisteria port in MusicOCR (Apache-2.0, KobiMusic).
use anyhow::{bail, Result};

/// A grayscale page resized and padded for the detector.
pub struct PreparedPage {
    pub pixels: Vec<f32>,
    pub width: usize,
    pub height: usize,
    pub scale: f64,
}

struct Axis {
    bounds: Vec<(usize, usize)>,
    weights: Vec<Vec<i64>>,
}

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        let y = x * std::f64::consts::PI;
        y.sin() / y
    }
}

fn axis(input: usize, output: usize) -> Axis {
    let scale = input as f64 / output as f64;
    let filter = scale.max(1.0);
    let support = 3.0 * filter;
    let mut bounds = Vec::with_capacity(output);
    let mut weights = Vec::with_capacity(output);
    for i in 0..output {
        let center = (i as f64 + 0.5) * scale;
        let start = ((center - support + 0.5) as isize).max(0) as usize;
        let end = ((center + support + 0.5) as usize).min(input);
        let raw: Vec<f64> = (start..end)
            .map(|x| {
                let p = (x as f64 - center + 0.5) / filter;
                if (-3.0..3.0).contains(&p) {
                    sinc(p) * sinc(p / 3.0)
                } else {
                    0.0
                }
            })
            .collect();
        let sum: f64 = raw.iter().sum();
        let coefficients = raw
            .iter()
            .map(|x| {
                let weight = if sum == 0.0 { *x } else { *x / sum };
                (weight * (1u64 << 22) as f64).round() as i64
            })
            .collect();
        bounds.push((start, end));
        weights.push(coefficients);
    }
    Axis { bounds, weights }
}

fn clip(value: i64) -> u8 {
    (value >> 22).clamp(0, 255) as u8
}

/// Resize a grayscale page to the requested long edge and pad it with white.
pub fn prepare_gray(
    gray: &[u8],
    width: usize,
    height: usize,
    long_edge: usize,
) -> Result<PreparedPage> {
    if width == 0
        || height == 0
        || width > 20_000
        || height > 20_000
        || width.checked_mul(height) != Some(gray.len())
        || gray.len() > 100_000_000
        || !(32..=4096).contains(&long_edge)
    {
        bail!("invalid Copisteria page dimensions");
    }
    let scale = long_edge as f64 / width.max(height) as f64;
    let out_w = ((width as f64 * scale).round_ties_even() as usize).max(32);
    let out_h = ((height as f64 * scale).round_ties_even() as usize).max(32);
    let padded_w = out_w.next_multiple_of(32);
    let padded_h = out_h.next_multiple_of(32);
    let horizontal = axis(width, out_w);
    let vertical = axis(height, out_h);
    let mut tmp = vec![0u8; out_w * height];
    for y in 0..height {
        for x in 0..out_w {
            let (start, end) = horizontal.bounds[x];
            let mut sum = 1 << 21;
            for source in start..end {
                sum += i64::from(gray[y * width + source]) * horizontal.weights[x][source - start];
            }
            tmp[y * out_w + x] = clip(sum);
        }
    }
    let mut pixels = vec![1.0; padded_w * padded_h];
    for y in 0..out_h {
        let (start, end) = vertical.bounds[y];
        for x in 0..out_w {
            let mut sum = 1 << 21;
            for source in start..end {
                sum += i64::from(tmp[source * out_w + x]) * vertical.weights[y][source - start];
            }
            pixels[y * padded_w + x] = f32::from(clip(sum)) / 255.0;
        }
    }
    Ok(PreparedPage {
        pixels,
        width: padded_w,
        height: padded_h,
        scale,
    })
}
