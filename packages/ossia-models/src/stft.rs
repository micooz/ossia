//! Centered radix-2 complex STFT and WOLA iSTFT matching PyTorch conventions.
use crate::audio::{fft_inplace, ifft_inplace};

/// PyTorch/NumPy `'reflect'` padding index: mirrors without repeating the edge sample.
pub(crate) fn reflect_index(index: isize, len: usize) -> usize {
    debug_assert!(len > 0);
    if len <= 1 {
        return 0;
    }
    let period = (2 * (len - 1)) as isize;
    let wrapped = index.rem_euclid(period) as usize;
    if wrapped < len {
        wrapped
    } else {
        (period as usize) - wrapped
    }
}

/// Reusable radix-2 STFT/iSTFT plan with precomputed twiddle factors and window.
pub(crate) struct StftPlan {
    n_fft: usize,
    hop_length: usize,
    bins: usize,
    window: Vec<f64>,
    twiddle_re: Vec<f64>,
    twiddle_im: Vec<f64>,
}

impl StftPlan {
    /// Build a plan with a custom window of length `n_fft` (must be a power of two).
    pub(crate) fn new(n_fft: usize, hop_length: usize, window: Vec<f64>) -> Self {
        assert!(n_fft.is_power_of_two() && n_fft >= 2);
        assert!(hop_length > 0 && window.len() == n_fft);
        let half = n_fft / 2;
        let mut twiddle_re = Vec::with_capacity(half);
        let mut twiddle_im = Vec::with_capacity(half);
        for k in 0..half {
            let angle = -2.0 * std::f64::consts::PI * k as f64 / n_fft as f64;
            twiddle_re.push(angle.cos());
            twiddle_im.push(angle.sin());
        }
        Self {
            n_fft,
            hop_length,
            bins: half + 1,
            window,
            twiddle_re,
            twiddle_im,
        }
    }

    /// Rectangular (all-ones) window matching `torch.stft(..., window=None)`.
    pub(crate) fn rectangular(n_fft: usize, hop_length: usize) -> Self {
        Self::new(n_fft, hop_length, vec![1.0; n_fft])
    }

    /// Periodic Hann window matching `torch.hann_window(n_fft, periodic=True)`.
    #[allow(dead_code)]
    pub(crate) fn hann_periodic(n_fft: usize, hop_length: usize) -> Self {
        let window = (0..n_fft)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n_fft as f64).cos())
            .collect();
        Self::new(n_fft, hop_length, window)
    }

    pub(crate) fn bins(&self) -> usize {
        self.bins
    }

    /// Centered STFT with reflect padding (`center=True, pad_mode='reflect'`).
    /// Returns flat frame-major `(re, im, frames)` where frame `t` sits at `[t*bins..(t+1)*bins]`.
    pub(crate) fn stft_centered(&self, signal: &[f64]) -> (Vec<f64>, Vec<f64>, usize) {
        let len = signal.len();
        let pad = (self.n_fft / 2) as isize;
        let frames = 1 + len / self.hop_length;
        let mut out_re = vec![0.0; frames * self.bins];
        let mut out_im = vec![0.0; frames * self.bins];
        let mut re = vec![0.0; self.n_fft];
        let mut im = vec![0.0; self.n_fft];
        for frame in 0..frames {
            let start = (frame * self.hop_length) as isize - pad;
            if start >= 0 && (start as usize) + self.n_fft <= len {
                let offset = start as usize;
                for i in 0..self.n_fft {
                    re[i] = signal[offset + i] * self.window[i];
                }
            } else {
                for i in 0..self.n_fft {
                    re[i] = signal[reflect_index(start + i as isize, len)] * self.window[i];
                }
            }
            im.fill(0.0);
            fft_inplace(&mut re, &mut im, &self.twiddle_re, &self.twiddle_im);
            let dst = frame * self.bins;
            out_re[dst..dst + self.bins].copy_from_slice(&re[..self.bins]);
            out_im[dst..dst + self.bins].copy_from_slice(&im[..self.bins]);
        }
        (out_re, out_im, frames)
    }

    /// Precompute the squared-window overlap-add denominator for `frames` frames.
    pub(crate) fn envelope(&self, frames: usize) -> Vec<f64> {
        let total = if frames > 0 {
            (frames - 1) * self.hop_length + self.n_fft
        } else {
            0
        };
        let mut env = vec![0.0; total];
        for frame in 0..frames {
            let offset = frame * self.hop_length;
            for i in 0..self.n_fft {
                env[offset + i] += self.window[i] * self.window[i];
            }
        }
        env
    }

    /// Centered inverse STFT by weighted overlap-add (`torch.istft(..., center=True)`).
    pub(crate) fn istft_centered(
        &self,
        spec_re: &[f64],
        spec_im: &[f64],
        frames: usize,
        envelope: &[f64],
        length: usize,
    ) -> Vec<f32> {
        let total = if frames > 0 {
            (frames - 1) * self.hop_length + self.n_fft
        } else {
            0
        };
        assert_eq!(spec_re.len(), frames * self.bins);
        assert_eq!(spec_im.len(), frames * self.bins);
        assert_eq!(envelope.len(), total);
        let mut acc = vec![0.0; total];
        let mut re = vec![0.0; self.n_fft];
        let mut im = vec![0.0; self.n_fft];
        for frame in 0..frames {
            let src = frame * self.bins;
            re[..self.bins].copy_from_slice(&spec_re[src..src + self.bins]);
            im[..self.bins].copy_from_slice(&spec_im[src..src + self.bins]);
            // Hermitian mirror for negative frequencies so inverse FFT yields real samples.
            for k in 1..self.bins - 1 {
                re[self.n_fft - k] = spec_re[src + k];
                im[self.n_fft - k] = -spec_im[src + k];
            }
            ifft_inplace(&mut re, &mut im, &self.twiddle_re, &self.twiddle_im);
            let offset = frame * self.hop_length;
            for i in 0..self.n_fft {
                acc[offset + i] += re[i] * self.window[i];
            }
        }
        let pad = self.n_fft / 2;
        let mut result = vec![0.0f32; length];
        for (i, slot) in result.iter_mut().enumerate() {
            let j = pad + i;
            if j < total && envelope[j] > 1e-8 {
                *slot = (acc[j] / envelope[j]) as f32;
            }
        }
        result
    }
}

#[cfg(test)]
#[path = "../tests/stft.rs"]
mod tests;
