//! Flatten uneven page shading before detecting staff lines.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::ink::{frame_bounds, validate};
use anyhow::Result;

fn percentile(values: &[f32], q: f64) -> f64 {
    let mut sorted = values.to_vec();
    let rank = (values.len() - 1) as f64 * q / 100.0;
    let low = rank.floor() as usize;
    let high = (low + 1).min(values.len() - 1);
    sorted.select_nth_unstable_by(low, f32::total_cmp);
    let a = f64::from(sorted[low]);
    sorted.select_nth_unstable_by(high, f32::total_cmp);
    let b = f64::from(sorted[high]);
    let part = rank - low as f64;
    if part >= 0.5 {
        b - (b - a) * (1.0 - part)
    } else {
        a + (b - a) * part
    }
}
fn dark(values: &[f32]) -> Vec<u8> {
    let paper = percentile(values, 50.0);
    let ink = percentile(values, 1.0);
    let cutoff = paper - 0.35 * (paper - ink).max(1.0);
    values
        .iter()
        .map(|v| u8::from(f64::from(*v) < cutoff))
        .collect()
}
fn reflect(mut value: isize, length: usize) -> usize {
    let n = length as isize;
    while value < 0 || value >= n {
        value = if value < 0 {
            -value - 1
        } else {
            2 * n - value - 1
        };
    }
    value as usize
}
#[derive(Clone, Copy)]
enum Filter {
    Min,
    Max,
    Mean,
}
fn filter(
    src: &[f32],
    width: usize,
    height: usize,
    vertical: bool,
    size: usize,
    origin: isize,
    op: Filter,
) -> Vec<f32> {
    let (length, lines) = if vertical {
        (height, width)
    } else {
        (width, height)
    };
    let before = size as isize / 2 + origin;
    let mut output = vec![0.0; src.len()];
    let mut buffer = vec![0.0f64; length + size];
    for line in 0..lines {
        let index = |i: usize| {
            if vertical {
                i * width + line
            } else {
                line * width + i
            }
        };
        for (i, value) in buffer.iter_mut().enumerate() {
            *value = f64::from(src[index(reflect(i as isize - before, length))]);
        }
        for i in 0..length {
            let mut value = if matches!(op, Filter::Mean) {
                0.0
            } else {
                buffer[i]
            };
            for &sample in &buffer[i..i + size] {
                match op {
                    Filter::Min => value = value.min(sample),
                    Filter::Max => value = value.max(sample),
                    Filter::Mean => value += sample,
                }
            }
            if matches!(op, Filter::Mean) {
                value /= size as f64;
            }
            output[index(i)] = value as f32;
        }
    }
    output
}

/// Produce a binary black-on-white page with broad shading removed.
pub fn clean_page(gray: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
    validate(gray, width, height)?;
    let kernel = (width.min(height) / 30).max(15) | 1;
    let sw = width.div_ceil(4);
    let sh = height.div_ceil(4);
    let mut small = vec![0.0f32; sw * sh];
    for y in 0..sh {
        for x in 0..sw {
            small[y * sw + x] = f32::from(gray[y * 4 * width + x * 4]);
        }
    }
    let size = (kernel / 4).max(3);
    let dilation_origin = if size.is_multiple_of(2) { -1 } else { 0 };
    for vertical in [true, false] {
        small = filter(&small, sw, sh, vertical, size, dilation_origin, Filter::Max);
    }
    for vertical in [true, false] {
        small = filter(&small, sw, sh, vertical, size, 0, Filter::Min);
    }
    for vertical in [true, false] {
        small = filter(&small, sw, sh, vertical, size, 0, Filter::Mean);
    }
    let mut flat = vec![0.0f32; width * height];
    for y in 0..height {
        for x in 0..width {
            let background = small[(y / 4) * sw + x / 4].max(1.0);
            flat[y * width + x] =
                (f32::from(gray[y * width + x]) / background * 255.0).clamp(0.0, 255.0);
        }
    }
    let initial = dark(&flat);
    let (x0, y0, x1, y1) = frame_bounds(&initial, width, height);
    if (x0, y0, x1, y1) != (0, 0, width, height) && x1 > x0 && y1 > y0 {
        let mut inside = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            inside.extend_from_slice(&flat[y * width + x0..y * width + x1]);
        }
        let fill = percentile(&inside, 50.0) as f32;
        for y in 0..height {
            for x in 0..width {
                if x < x0 || x >= x1 || y < y0 || y >= y1 {
                    flat[y * width + x] = fill;
                }
            }
        }
    }
    Ok(dark(&flat)
        .into_iter()
        .map(|value| if value == 1 { 0 } else { 255 })
        .collect())
}
