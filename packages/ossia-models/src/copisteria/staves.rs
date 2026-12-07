//! Staff-line detection adapted from Copisteria and MusicOCR.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use anyhow::{bail, Result};
use std::collections::HashSet;

/// A horizontal ink line found in an input page.
#[derive(Clone, Debug)]
pub struct StaffLine {
    pub y: f64,
    pub x0: usize,
    pub x1: usize,
    pub thickness: usize,
    pub score: f64,
}

/// Five lines grouped into one staff.
#[derive(Clone, Debug)]
pub struct Staff {
    pub lines: Vec<StaffLine>,
    pub top: f64,
    pub bottom: f64,
    pub spacing: f64,
    pub x0: usize,
    pub x1: usize,
}

/// Detected ink lines, staff groups and the page's median staff spacing.
pub struct StaffLines {
    pub lines: Vec<StaffLine>,
    pub staves: Vec<Staff>,
    pub spacing: f64,
}

fn median(values: &[f64]) -> f64 {
    let mut values = values.to_vec();
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n == 0 {
        f64::NAN
    } else if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    }
}

fn threshold(gray: &[u8]) -> u8 {
    let mut hist = [0f64; 256];
    for &v in gray {
        hist[v as usize] += 1.0;
    }
    let mut weights = [0f64; 256];
    let mut sums = [0f64; 256];
    let (mut w, mut s) = (0.0, 0.0);
    for i in 0..256 {
        w += hist[i];
        s += hist[i] * i as f64;
        weights[i] = w;
        sums[i] = s;
    }
    let mut suffix = [0f64; 257];
    for i in (0..256).rev() {
        suffix[i] = suffix[i + 1] + hist[i] * i as f64;
    }
    let mut best = 0;
    let mut best_score = f64::NEG_INFINITY;
    let total = gray.len() as f64;
    for t in 0..255 {
        let m0 = sums[t] / weights[t].max(1.0);
        let m1 = suffix[t + 1] / (total - weights[t + 1]).max(1.0);
        let score = weights[t] * (total - weights[t]) * (m0 - m1).powi(2);
        if score > best_score {
            best_score = score;
            best = t;
        }
    }
    best as u8
}

/// Detect staff lines from an 8-bit grayscale page using Copisteria defaults.
pub fn find_staves(gray: &[u8], width: usize, height: usize) -> Result<StaffLines> {
    find_staves_with_paper_tol(gray, width, height, 0.0)
}

pub(super) fn find_staves_with_paper_tol(
    gray: &[u8],
    width: usize,
    height: usize,
    paper_tol: f64,
) -> Result<StaffLines> {
    if width == 0
        || height == 0
        || width > 20_000
        || height > 20_000
        || width.checked_mul(height) != Some(gray.len())
        || gray.len() > 100_000_000
    {
        bail!("invalid Copisteria staff image dimensions");
    }
    let mut threshold = threshold(gray);
    if paper_tol > 0.0 {
        let paper = super::ink::percentile(gray, 50.0);
        let ink = super::ink::percentile(gray, 1.0);
        threshold = threshold.min((paper - paper_tol * (paper - ink).max(1.0)).ceil() as u8);
    }
    let ink: Vec<bool> = gray.iter().map(|v| *v < threshold).collect();
    let mut coverage = vec![0.0; height];
    let mut x0 = vec![width; height];
    let mut x1 = vec![0usize; height];
    let min_run = ((width as f64 * 0.05) as usize).max(8);
    let mut closed = vec![false; width];
    for y in 0..height {
        let row = &ink[y * width..(y + 1) * width];
        for x in 0..width {
            closed[x] = row[x]
                || ((1..=2).any(|s| x >= s && row[x - s])
                    && (1..=2).any(|s| x + s < width && row[x + s]));
        }
        let mut x = 0;
        let mut count = 0;
        while x < width {
            if !closed[x] {
                x += 1;
                continue;
            }
            let start = x;
            while x < width && closed[x] {
                x += 1;
            }
            if x - start >= min_run {
                count += x - start;
                x0[y] = x0[y].min(start);
                x1[y] = x1[y].max(x);
            }
        }
        coverage[y] = count as f64 / width as f64;
    }
    let mut sorted = coverage.clone();
    sorted.sort_by(f64::total_cmp);
    let rank = (height - 1) as f64 * 0.95;
    let lo = rank.floor() as usize;
    let frac = rank - lo as f64;
    let a = sorted[lo];
    let b = sorted[(lo + 1).min(height - 1)];
    let percentile = if frac >= 0.5 {
        b - (b - a) * (1.0 - frac)
    } else {
        a + (b - a) * frac
    };
    let min_cover = (0.7 * percentile).max(0.05);
    let mut lines: Vec<StaffLine> = Vec::new();
    let mut y = 0;
    while y < height {
        if coverage[y] < min_cover {
            y += 1;
            continue;
        }
        let start = y;
        while y < height && coverage[y] >= min_cover {
            y += 1;
        }
        let mut sum = 0.0;
        let mut weighted = 0.0;
        let mut left = width;
        let mut right = 0;
        let mut score: f64 = 0.0;
        for i in start..y {
            sum += coverage[i];
            weighted += i as f64 * coverage[i];
            left = left.min(x0[i]);
            right = right.max(x1[i]);
            score = score.max(coverage[i]);
        }
        lines.push(StaffLine {
            y: weighted / sum,
            x0: left,
            x1: right,
            thickness: y - start,
            score,
        });
    }
    if lines.len() > 1 {
        let typical = median(
            &lines
                .windows(2)
                .map(|w| w[1].y - w[0].y)
                .collect::<Vec<_>>(),
        );
        let mut merged = vec![lines[0].clone()];
        for line in lines.into_iter().skip(1) {
            let previous = merged.last_mut().unwrap();
            if line.y - previous.y >= 0.3 * typical {
                merged.push(line);
                continue;
            }
            let a = previous.score * previous.thickness as f64;
            let b = line.score * line.thickness as f64;
            previous.y = (previous.y * a + line.y * b) / (a + b);
            previous.x0 = previous.x0.min(line.x0);
            previous.x1 = previous.x1.max(line.x1);
            previous.thickness += line.thickness;
            previous.score = previous.score.max(line.score);
        }
        lines = merged;
    }
    let staves = group(&lines);
    let mut spaces: Vec<f64> = staves.iter().map(|s| s.spacing).collect();
    spaces.sort_by(f64::total_cmp);
    let spacing = if spaces.is_empty() {
        0.0
    } else {
        spaces[spaces.len() / 2]
    };
    Ok(StaffLines {
        lines,
        staves,
        spacing,
    })
}

fn group(lines: &[StaffLine]) -> Vec<Staff> {
    if lines.len() < 5 {
        return Vec::new();
    }
    let typical = median(
        &lines
            .windows(2)
            .map(|w| w[1].y - w[0].y)
            .collect::<Vec<_>>(),
    );
    let mut found: Vec<(f64, [usize; 5])> = Vec::new();
    let mut seen = HashSet::new();
    for i in 0..lines.len() {
        for j in i + 1..(i + 9).min(lines.len()) {
            for k in 1..5 {
                let spacing = (lines[j].y - lines[i].y) / k as f64;
                if spacing < 0.6 * typical || spacing > 1.5 * typical {
                    continue;
                }
                let mut members = [i; 5];
                let mut valid = true;
                for (n, member) in members.iter_mut().enumerate().skip(1) {
                    let target = lines[i].y + n as f64 * spacing;
                    let best = (i + 1..lines.len()).min_by(|a, b| {
                        (lines[*a].y - target)
                            .abs()
                            .total_cmp(&(lines[*b].y - target).abs())
                    });
                    match best {
                        Some(v) if (lines[v].y - target).abs() <= 0.25 * spacing => *member = v,
                        _ => {
                            valid = false;
                            break;
                        }
                    }
                }
                if !valid
                    || members.iter().copied().collect::<HashSet<_>>().len() != 5
                    || !seen.insert(members)
                {
                    continue;
                }
                let left = members.iter().map(|i| lines[*i].x0).max().unwrap();
                let right = members.iter().map(|i| lines[*i].x1).min().unwrap();
                if right <= left {
                    continue;
                }
                let score = members.iter().map(|i| lines[*i].score).sum();
                found.push((score, members));
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut used = HashSet::new();
    let mut result = Vec::new();
    for (_, members) in found {
        if members.iter().any(|v| used.contains(v)) {
            continue;
        }
        used.extend(members);
        let lines: Vec<_> = members.iter().map(|v| lines[*v].clone()).collect();
        let top = lines[0].y;
        let bottom = lines[4].y;
        let x0 = lines.iter().map(|v| v.x0).min().unwrap();
        let x1 = lines.iter().map(|v| v.x1).max().unwrap();
        result.push(Staff {
            lines,
            top,
            bottom,
            spacing: (bottom - top) / 4.0,
            x0,
            x1,
        });
    }
    result.sort_by(|a, b| a.top.total_cmp(&b.top));
    result
}
