//! Multi-window log-mel front end matching Transkun's `MelSpectrum`.
use crate::audio::fft_inplace;
use anyhow::{bail, ensure, Context, Result};
use std::path::Path;

pub(super) const SAMPLE_RATE: u32 = 44_100;
pub(super) const WINDOW_SIZE: usize = 4096;
pub(super) const HOP_SIZE: usize = 1024;
pub(super) const RFFT_BINS: usize = WINDOW_SIZE / 2 + 1;
pub(super) const N_MELS: usize = 229;
pub(super) const N_WINDOWS: usize = 6;
pub(super) const N_SYMBOLS: usize = 90;
const EPS: f64 = 1e-5;

/// Frozen front-end tables and precomputed FFT twiddle factors for Transkun.
pub(super) struct MelFrontend {
    windows: Vec<[f64; WINDOW_SIZE]>,
    mel_sparse: Vec<Vec<(usize, f64)>>,
    twiddle_re: Vec<f64>,
    twiddle_im: Vec<f64>,
    ln_eps: f64,
    inv_neg_ln_eps: f64,
}

impl MelFrontend {
    /// Load `windows.f32` `[6, 4096]` and `freq2mels.f32` `[2049, 229]` from `dir`.
    pub(super) fn load(dir: &Path) -> Result<Self> {
        let raw_wins = read_f32_le(&dir.join("windows.f32"), N_WINDOWS * WINDOW_SIZE)?;
        let raw_mels = read_f32_le(&dir.join("freq2mels.f32"), RFFT_BINS * N_MELS)?;
        Self::from_slices(&raw_wins, &raw_mels)
    }

    pub(super) fn from_slices(raw_wins: &[f32], raw_mels: &[f32]) -> Result<Self> {
        ensure!(
            raw_wins.len() == N_WINDOWS * WINDOW_SIZE && raw_wins.iter().all(|v| v.is_finite()),
            "invalid Transkun windows.f32"
        );
        ensure!(
            raw_mels.len() == RFFT_BINS * N_MELS && raw_mels.iter().all(|v| v.is_finite()),
            "invalid Transkun freq2mels.f32"
        );
        let mut windows = Vec::with_capacity(N_WINDOWS);
        for w in 0..N_WINDOWS {
            let mut buf = [0.0f64; WINDOW_SIZE];
            for i in 0..WINDOW_SIZE {
                buf[i] = f64::from(raw_wins[w * WINDOW_SIZE + i]);
            }
            windows.push(buf);
        }
        // Filterbank is triangular and >95% zeros; store only non-zero bins per mel band.
        let mut mel_sparse = vec![Vec::new(); N_MELS];
        for f in 0..RFFT_BINS {
            let row = f * N_MELS;
            for m in 0..N_MELS {
                let weight = f64::from(raw_mels[row + m]);
                if weight != 0.0 {
                    mel_sparse[m].push((f, weight));
                }
            }
        }
        let half = WINDOW_SIZE / 2;
        let mut twiddle_re = Vec::with_capacity(half);
        let mut twiddle_im = Vec::with_capacity(half);
        for k in 0..half {
            let angle = -2.0 * std::f64::consts::PI * k as f64 / WINDOW_SIZE as f64;
            twiddle_re.push(angle.cos());
            twiddle_im.push(angle.sin());
        }
        let ln_eps = EPS.ln();
        Ok(Self {
            windows,
            mel_sparse,
            twiddle_re,
            twiddle_im,
            ln_eps,
            inv_neg_ln_eps: 1.0 / (-ln_eps),
        })
    }

    /// Frame, gain-normalize, and extract `[T, 229, 6]` log-mel features for one audio slice.
    pub(super) fn extract(&self, slice: &[f32]) -> (Vec<f32>, usize) {
        let n_frames = slice.len().div_ceil(HOP_SIZE) + 1;
        let l_pad = WINDOW_SIZE / 2;
        let padded_len = (n_frames - 1) * HOP_SIZE + WINDOW_SIZE;
        let mut padded = vec![0.0f64; padded_len];
        for (i, &s) in slice.iter().enumerate() {
            padded[l_pad + i] = f64::from(s);
        }

        // Gain normalization matches `torch.mean` / `torch.std` (unbiased) over `[n_frames, 4096]`.
        let total = (n_frames * WINDOW_SIZE) as f64;
        let mut sum = 0.0f64;
        for t in 0..n_frames {
            let start = t * HOP_SIZE;
            for &v in &padded[start..start + WINDOW_SIZE] {
                sum += v;
            }
        }
        let mean = sum / total;
        let mut sq = 0.0f64;
        for t in 0..n_frames {
            let start = t * HOP_SIZE;
            for &v in &padded[start..start + WINDOW_SIZE] {
                let d = v - mean;
                sq += d * d;
            }
        }
        let denom = (sq / (total - 1.0).max(1.0)).sqrt() + 1e-8;
        let inv_denom = 1.0 / denom;

        let inv_n = 1.0 / WINDOW_SIZE as f64;
        let mut features = vec![0.0f32; n_frames * N_MELS * N_WINDOWS];
        let mut re = vec![0.0f64; WINDOW_SIZE];
        let mut im = vec![0.0f64; WINDOW_SIZE];
        let mut power = vec![0.0f64; RFFT_BINS];

        for t in 0..n_frames {
            let start = t * HOP_SIZE;
            let frame_slice = &padded[start..start + WINDOW_SIZE];
            let frame_base = t * N_MELS * N_WINDOWS;
            for (w, win) in self.windows.iter().enumerate() {
                for i in 0..WINDOW_SIZE {
                    re[i] = (frame_slice[i] - mean) * inv_denom * win[i];
                }
                im.fill(0.0);
                fft_inplace(&mut re, &mut im, &self.twiddle_re, &self.twiddle_im);
                for f in 0..RFFT_BINS {
                    power[f] = (re[f] * re[f] + im[f] * im[f]) * inv_n;
                }
                for (m, taps) in self.mel_sparse.iter().enumerate() {
                    let mut mel = 0.0f64;
                    for &(f, weight) in taps {
                        mel += power[f] * weight;
                    }
                    let log_mel = ((mel + EPS).ln() - self.ln_eps) * self.inv_neg_ln_eps;
                    features[frame_base + m * N_WINDOWS + w] = log_mel as f32;
                }
            }
        }
        (features, n_frames)
    }
}

/// Load the 90-entry little-endian `symbols.i32` map (`[-64, -67, 21..108]`).
pub(super) fn load_symbols(dir: &Path) -> Result<Vec<i32>> {
    let path = dir.join("symbols.i32");
    let bytes = std::fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    ensure!(
        bytes.len() == N_SYMBOLS * 4,
        "unexpected symbols.i32 length: {}",
        bytes.len()
    );
    let symbols: Vec<i32> = bytes
        .chunks_exact(4)
        .map(|chunk| i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();
    if symbols.len() != N_SYMBOLS {
        bail!("invalid Transkun symbol map");
    }
    Ok(symbols)
}

fn read_f32_le(path: &Path, expected_len: usize) -> Result<Vec<f32>> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    ensure!(
        bytes.len() == expected_len * 4,
        "unexpected {} length: {} (expected {})",
        path.display(),
        bytes.len(),
        expected_len * 4
    );
    Ok(bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect())
}
