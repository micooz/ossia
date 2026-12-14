use anyhow::{bail, Context, Result};
use std::path::Path;

const TARGET_RATE: u32 = 16_000;
const MAX_SECONDS: u64 = 30 * 60;

/// Read PCM or float WAV, mix to mono, and resample with a low-pass filter.
pub(crate) fn read_wav(path: &Path) -> Result<Vec<f32>> {
    read_wav_at_rate(path, TARGET_RATE)
}

/// Read a WAV and resample it to the requested model input rate.
pub(crate) fn read_wav_at_rate(path: &Path, target_rate: u32) -> Result<Vec<f32>> {
    let (rate, mono) = read_mono(path)?;
    let output = resample_to(&mono, rate, target_rate);
    if output.is_empty() {
        bail!("WAV is too short to transcribe");
    }
    Ok(output)
}

/// Read the original rate before deciding which frequency bands are usable.
pub(crate) fn read_mono(path: &Path) -> Result<(u32, Vec<f32>)> {
    if std::fs::metadata(path).context("cannot stat WAV")?.len() > 128 * 1024 * 1024 {
        bail!("WAV exceeds the 128 MiB input limit");
    }
    let mut reader = hound::WavReader::open(path).context("cannot open WAV")?;
    let spec = reader.spec();
    if spec.channels == 0 || spec.channels > 8 || !(8_000..=192_000).contains(&spec.sample_rate) {
        bail!("unsupported WAV channels or sample rate");
    }
    if reader.duration() as u64 > MAX_SECONDS * u64::from(spec.sample_rate) {
        bail!("WAV exceeds the 30 minute duration limit");
    }
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float if spec.bits_per_sample == 32 => reader
            .samples::<f32>()
            .collect::<std::result::Result<_, _>>(
        )?,
        hound::SampleFormat::Int if (1..=32).contains(&spec.bits_per_sample) => {
            let scale = (2_f64.powi(i32::from(spec.bits_per_sample) - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|sample| sample.map(|v| v as f32 / scale))
                .collect::<std::result::Result<_, _>>()?
        }
        _ => bail!("unsupported WAV sample format"),
    };
    if samples.is_empty()
        || !samples.len().is_multiple_of(usize::from(spec.channels))
        || samples.iter().any(|v| !v.is_finite())
    {
        bail!("WAV has invalid or empty sample data");
    }
    let mono: Vec<f32> = samples
        .chunks_exact(usize::from(spec.channels))
        .map(|frame| frame.iter().sum::<f32>() / f32::from(spec.channels))
        .collect();
    if mono.iter().any(|v| !v.is_finite()) {
        bail!("WAV downmix is not finite");
    }
    Ok((spec.sample_rate, mono))
}

/// In-place iterative radix-2 Cooley-Tukey FFT.
pub(crate) fn fft_inplace(re: &mut [f64], im: &mut [f64], twiddle_re: &[f64], twiddle_im: &[f64]) {
    let n = re.len();
    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 0..n {
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
    }
    let mut len = 2;
    while len <= n {
        let step = n / len;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let w_re = twiddle_re[k * step];
                let w_im = twiddle_im[k * step];
                let a = start + k;
                let b = start + k + len / 2;
                let t_re = re[b] * w_re - im[b] * w_im;
                let t_im = re[b] * w_im + im[b] * w_re;
                re[b] = re[a] - t_re;
                im[b] = im[a] - t_im;
                re[a] += t_re;
                im[a] += t_im;
            }
        }
        len <<= 1;
    }
}

fn resample_to(samples: &[f32], rate: u32, target_rate: u32) -> Vec<f32> {
    if rate == target_rate {
        return samples.to_vec();
    }
    let count = (samples.len() as u64 * u64::from(target_rate) / u64::from(rate)) as usize;
    let ratio = f64::from(rate) / f64::from(target_rate);
    let cutoff = (1.0 / ratio).min(1.0);
    let radius = 32_i64;
    (0..count)
        .map(|index| {
            let center = index as f64 * ratio;
            let base = center.floor() as i64;
            let mut sum = 0.0;
            let mut weight = 0.0;
            for i in (base - radius + 1)..=(base + radius) {
                let distance = center - i as f64;
                let x = std::f64::consts::PI * distance * cutoff;
                let sinc = if x.abs() < 1e-12 { 1.0 } else { x.sin() / x };
                let window = 0.5 + 0.5 * (std::f64::consts::PI * distance / radius as f64).cos();
                let w = cutoff * sinc * window;
                let sample = samples[i.clamp(0, samples.len() as i64 - 1) as usize];
                sum += f64::from(sample) * w;
                weight += w;
            }
            (sum / weight) as f32
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/audio.rs"]
mod tests;
