//! Symbol decoding follows Copisteria's detector and MusicOCR's ONNX port.
//! Copisteria: Copyright 2026 KobiMusic, Apache-2.0; MusicOCR: MIT.
use super::{find_staves, objectness_peaks, prepare_gray, Detector};
use anyhow::{bail, Result};
use std::path::Path;

/// A predicted symbol, with image-space box and raw attribute logits.
#[derive(Debug)]
pub struct Detection {
    pub class_id: usize,
    pub score: f32,
    pub bounds: [f64; 4],
    pub attribute_logits: Vec<f32>,
}

/// Converts a preprocessed page into symbol detections.
pub struct SymbolDetector {
    detector: Detector,
}

impl SymbolDetector {
    /// Load the 28M detector graphs.
    pub fn load(directory: &Path) -> Result<Self> {
        Ok(Self {
            detector: Detector::load(directory)?,
        })
    }

    /// Run the adaptive two-pass detector over an original grayscale page.
    pub fn detect_page(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
    ) -> Result<(Vec<Detection>, usize)> {
        let ink_spacing = profile!("staff-spacing", find_staves(gray, width, height))?.spacing;
        #[cfg(feature = "copisteria-profile")]
        let first_edge = std::env::var("COPISTERIA_PROFILE_FIRST_EDGE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|v| (640..=4096).contains(v))
            .unwrap_or(2048);
        #[cfg(not(feature = "copisteria-profile"))]
        let first_edge = 2048;
        let first_page = profile!(
            "prepare-first",
            prepare_gray(gray, width, height, first_edge)
        )?;
        let first = profile!(
            "detect-first",
            self.detect(
                &first_page.pixels,
                first_page.width,
                first_page.height,
                first_page.scale,
            )
        )?;
        let mut spaces: Vec<f64> = first
            .iter()
            .filter(|item| item.class_id == 132 && (item.score * 1000.0).round() >= 500.0)
            .map(|item| ((item.bounds[3] * 10.0).round() - (item.bounds[1] * 10.0).round()) / 40.0)
            .collect();
        spaces.sort_by(f64::total_cmp);
        let box_spacing = if spaces.is_empty() {
            0.0
        } else {
            spaces[spaces.len() / 2]
        };
        let spacing = if ink_spacing <= 0.0
            || (box_spacing > 0.0 && (ink_spacing / box_spacing - 1.0).abs() > 0.25)
        {
            box_spacing
        } else {
            ink_spacing
        };
        let long_edge = if spacing <= 0.0 {
            2048
        } else {
            (((width.max(height) as f64 * 10.6 / spacing / 32.0).round_ties_even() * 32.0) as usize)
                .clamp(640, 4096)
        };
        if long_edge == first_edge {
            return Ok((first, long_edge));
        }
        #[cfg(feature = "copisteria-profile")]
        eprintln!("copisteria-profile\tsecond-long-edge\t{long_edge}");
        let page = profile!(
            "prepare-second",
            prepare_gray(gray, width, height, long_edge)
        )?;
        Ok((
            profile!(
                "detect-second",
                self.detect(&page.pixels, page.width, page.height, page.scale)
            )?,
            long_edge,
        ))
    }

    /// Infer from a normalized, padded page. `scale` maps original coordinates to this page.
    pub fn detect(
        &mut self,
        pixels: &[f32],
        width: usize,
        height: usize,
        scale: f64,
    ) -> Result<Vec<Detection>> {
        if !scale.is_finite() || scale <= 0.0 {
            bail!("invalid Copista page scale");
        }
        let page = self.detector.features(pixels, width, height)?;
        let peaks = objectness_peaks(&page.objectness, 4000, 0.025)?;
        if peaks.is_empty() {
            return Ok(Vec::new());
        }
        let ys: Vec<i64> = peaks.iter().map(|(y, _)| *y as i64).collect();
        let xs: Vec<i64> = peaks.iter().map(|(_, x)| *x as i64).collect();
        let output = self.detector.verify(&page, &ys, &xs)?;
        let mut rows = Vec::new();
        for (i, (y, x)) in peaks.iter().copied().enumerate() {
            let logits = &output.classes.values[i * 271..(i + 1) * 271];
            let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let sum: f32 = logits.iter().map(|v| (v - max).exp()).sum();
            let class = (0..270)
                .max_by(|a, b| logits[*a].total_cmp(&logits[*b]).then_with(|| b.cmp(a)))
                .unwrap();
            let objectness =
                1.0 / (1.0 + (-page.objectness.values[y * page.objectness.shape[3] + x]).exp());
            let score = objectness * (logits[class] - max).exp() / sum;
            if score <= 0.05 {
                continue;
            }
            let r = &output.regression.values[i * 4..i * 4 + 4];
            let d = &output.refinement.values[i * 4..i * 4 + 4];
            let box_width = (r[0] + d[2]).exp() * 4.0;
            let box_height = (r[1] + d[3]).exp() * 4.0;
            let cx = (x as f32 + r[2] + d[0]) * 4.0;
            let cy = (y as f32 + r[3] + d[1]) * 4.0;
            let bounds = [
                f64::from(cx - box_width / 2.0) / scale,
                f64::from(cy - box_height / 2.0) / scale,
                f64::from(cx + box_width / 2.0) / scale,
                f64::from(cy + box_height / 2.0) / scale,
            ];
            if bounds.iter().any(|v| !v.is_finite()) {
                bail!("invalid Copista detection box");
            }
            rows.push(Detection {
                class_id: class,
                score,
                bounds,
                attribute_logits: output.attributes.values[i * 71..i * 71 + 71].to_vec(),
            });
        }
        rows.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut kept: Vec<Detection> = Vec::new();
        for row in rows {
            if kept
                .iter()
                .any(|other| other.class_id == row.class_id && iou(other.bounds, row.bounds) > 0.7)
            {
                continue;
            }
            kept.push(row);
        }
        Ok(kept)
    }
}

fn iou(a: [f64; 4], b: [f64; 4]) -> f64 {
    let w = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let h = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let intersection = w * h;
    if intersection == 0.0 {
        return 0.0;
    }
    intersection / ((a[2] - a[0]) * (a[3] - a[1]) + (b[2] - b[0]) * (b[3] - b[1]) - intersection)
}
