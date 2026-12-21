//! RMVPE (16 kHz) and ROSVOT (24 kHz) log-mel spectrogram feature extractors.
use crate::audio::fft_inplace;
use crate::stft::reflect_index;
use anyhow::{bail, Context, Result};
use std::f64::consts::PI;
use std::path::Path;

pub(super) const RMVPE_RATE: u32 = 16_000;
pub(super) const RMVPE_N_FFT: usize = 1024;
pub(super) const RMVPE_HOP: usize = 160;
pub(super) const RMVPE_BINS: usize = RMVPE_N_FFT / 2 + 1; // 513
pub(super) const RMVPE_MELS: usize = 128;

pub(super) const ROSVOT_RATE: u32 = 24_000;
pub(super) const ROSVOT_N_FFT: usize = 512;
pub(super) const ROSVOT_HOP: usize = 128;
pub(super) const ROSVOT_BINS: usize = ROSVOT_N_FFT / 2 + 1; // 257
pub(super) const ROSVOT_MELS: usize = 40;

pub(super) struct RosvotFrontend {
    rmvpe_mel: Vec<f32>,  // [128, 513]
    rosvot_mel: Vec<f32>, // [40, 257]
    rmvpe_win: Vec<f64>,  // [1024]
    rosvot_win: Vec<f64>, // [512]
    rmvpe_tw_re: Vec<f64>,
    rmvpe_tw_im: Vec<f64>,
    rosvot_tw_re: Vec<f64>,
    rosvot_tw_im: Vec<f64>,
}

fn read_f32_table(path: &Path, expected_len: usize) -> Result<Vec<f32>> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    if bytes.len() != expected_len * 4 {
        bail!(
            "unexpected size for {}: got {} bytes, expected {}",
            path.display(),
            bytes.len(),
            expected_len * 4
        );
    }
    Ok(bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

fn periodic_hann(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f64 / n as f64).cos()))
        .collect()
}

fn twiddles(n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut re = Vec::with_capacity(n / 2);
    let mut im = Vec::with_capacity(n / 2);
    for k in 0..n / 2 {
        let angle = -2.0 * PI * k as f64 / n as f64;
        re.push(angle.cos());
        im.push(angle.sin());
    }
    (re, im)
}

impl RosvotFrontend {
    pub(super) fn load(dir: &Path) -> Result<Self> {
        let rmvpe_mel = read_f32_table(&dir.join("rmvpe-mel.f32"), RMVPE_MELS * RMVPE_BINS)?;
        let rosvot_mel = read_f32_table(&dir.join("rosvot-mel.f32"), ROSVOT_MELS * ROSVOT_BINS)?;
        let (rmvpe_tw_re, rmvpe_tw_im) = twiddles(RMVPE_N_FFT);
        let (rosvot_tw_re, rosvot_tw_im) = twiddles(ROSVOT_N_FFT);
        Ok(Self {
            rmvpe_mel,
            rosvot_mel,
            rmvpe_win: periodic_hann(RMVPE_N_FFT),
            rosvot_win: periodic_hann(ROSVOT_N_FFT),
            rmvpe_tw_re,
            rmvpe_tw_im,
            rosvot_tw_re,
            rosvot_tw_im,
        })
    }

    /// Compute RMVPE log-mel `[128, padded_frames]` (natural log, zero-padded to multiple of 32).
    pub(super) fn extract_rmvpe_mel(&self, wav_16k: &[f32]) -> (Vec<f32>, usize, usize) {
        let pad_left = RMVPE_N_FFT / 2;
        let pad_right = RMVPE_N_FFT.div_ceil(2);
        let mut padded = vec![0.0f32; pad_left + wav_16k.len() + pad_right];
        padded[pad_left..pad_left + wav_16k.len()].copy_from_slice(wav_16k);

        let n_frames = (padded.len() - RMVPE_N_FFT) / RMVPE_HOP + 1;
        let padded_frames = n_frames.div_ceil(32) * 32;
        let mut out = vec![0.0f32; RMVPE_MELS * padded_frames];

        let mut re = vec![0.0f64; RMVPE_N_FFT];
        let mut im = vec![0.0f64; RMVPE_N_FFT];
        let mut mag = vec![0.0f32; RMVPE_BINS];

        for t in 0..n_frames {
            let start = t * RMVPE_HOP;
            for i in 0..RMVPE_N_FFT {
                re[i] = f64::from(padded[start + i]) * self.rmvpe_win[i];
                im[i] = 0.0;
            }
            fft_inplace(&mut re, &mut im, &self.rmvpe_tw_re, &self.rmvpe_tw_im);
            for b in 0..RMVPE_BINS {
                mag[b] = (re[b] * re[b] + im[b] * im[b]).sqrt() as f32;
            }
            for m in 0..RMVPE_MELS {
                let row = &self.rmvpe_mel[m * RMVPE_BINS..(m + 1) * RMVPE_BINS];
                let mut sum = 0.0f32;
                for b in 0..RMVPE_BINS {
                    sum += row[b] * mag[b];
                }
                out[m * padded_frames + t] = sum.max(1e-5).ln();
            }
        }
        (out, n_frames, padded_frames)
    }

    /// Compute ROSVOT log10-mel `[padded_frames, 40]` (padded to multiple of 16, zero past `real_len`).
    pub(super) fn extract_rosvot_mel(&self, wav_24k: &[f32]) -> (Vec<f32>, usize, usize) {
        let n = wav_24k.len();
        let real_len = n.div_ceil(ROSVOT_HOP);
        let padded_len = real_len.div_ceil(16) * 16;

        let tail_pad = real_len * ROSVOT_HOP - n;
        let pad_left = (ROSVOT_N_FFT - ROSVOT_HOP) / 2; // 192
        let pad_right = pad_left + tail_pad;
        let total_len = pad_left + n + pad_right;

        let mut padded = Vec::with_capacity(total_len);
        for i in 0..total_len {
            let idx = reflect_index(i as isize - pad_left as isize, n);
            padded.push(wav_24k[idx].clamp(-1.0, 1.0));
        }

        let stft_frames = (total_len - ROSVOT_N_FFT) / ROSVOT_HOP + 1;
        let valid_frames = stft_frames.min(real_len);
        let mut out = vec![0.0f32; padded_len * ROSVOT_MELS];

        let mut re = vec![0.0f64; ROSVOT_N_FFT];
        let mut im = vec![0.0f64; ROSVOT_N_FFT];
        let mut mag = vec![0.0f32; ROSVOT_BINS];

        for t in 0..valid_frames {
            let start = t * ROSVOT_HOP;
            for i in 0..ROSVOT_N_FFT {
                re[i] = f64::from(padded[start + i]) * self.rosvot_win[i];
                im[i] = 0.0;
            }
            fft_inplace(&mut re, &mut im, &self.rosvot_tw_re, &self.rosvot_tw_im);
            for b in 0..ROSVOT_BINS {
                mag[b] = (re[b] * re[b] + im[b] * im[b] + 1e-9).sqrt() as f32;
            }
            for m in 0..ROSVOT_MELS {
                let row = &self.rosvot_mel[m * ROSVOT_BINS..(m + 1) * ROSVOT_BINS];
                let mut sum = 0.0f32;
                for b in 0..ROSVOT_BINS {
                    sum += row[b] * mag[b];
                }
                out[t * ROSVOT_MELS + m] = sum.max(1e-5).log10();
            }
        }
        (out, real_len, padded_len)
    }
}
