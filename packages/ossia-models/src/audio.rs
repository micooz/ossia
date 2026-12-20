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
    let (sample_rate, channels, samples) = read_raw_wav(path)?;
    let mono: Vec<f32> = samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect();
    if mono.iter().any(|v| !v.is_finite()) {
        bail!("WAV downmix is not finite");
    }
    Ok((sample_rate, mono))
}

/// Read a WAV while preserving stereo imaging (mono is duplicated to both channels).
pub(crate) fn read_stereo(path: &Path) -> Result<(u32, [Vec<f32>; 2])> {
    let (sample_rate, channels, samples) = read_raw_wav(path)?;
    let frames = samples.len() / channels;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    match channels {
        1 => {
            left.extend_from_slice(&samples);
            right.extend_from_slice(&samples);
        }
        2 => {
            for frame in samples.chunks_exact(2) {
                left.push(frame[0]);
                right.push(frame[1]);
            }
        }
        _ => {
            let left_count = channels.div_ceil(2) as f32;
            let right_count = (channels / 2) as f32;
            for frame in samples.chunks_exact(channels) {
                let mut l = 0.0f32;
                let mut r = 0.0f32;
                for (index, &sample) in frame.iter().enumerate() {
                    if index % 2 == 0 {
                        l += sample;
                    } else {
                        r += sample;
                    }
                }
                left.push(l / left_count);
                right.push(r / right_count);
            }
        }
    }
    if left.iter().any(|v| !v.is_finite()) || right.iter().any(|v| !v.is_finite()) {
        bail!("WAV stereo downmix is not finite");
    }
    Ok((sample_rate, [left, right]))
}

/// Read a WAV as stereo and resample both channels to the requested model rate.
pub(crate) fn read_stereo_at_rate(path: &Path, target_rate: u32) -> Result<[Vec<f32>; 2]> {
    let (rate, [left, right]) = read_stereo(path)?;
    let out_left = resample_to(&left, rate, target_rate);
    let out_right = resample_to(&right, rate, target_rate);
    if out_left.is_empty() || out_right.is_empty() {
        bail!("WAV is too short to separate");
    }
    Ok([out_left, out_right])
}

/// Write a stereo 16-bit PCM WAV file, clamping samples to [-1.0, 1.0].
pub(crate) fn write_stereo_wav(
    path: &Path,
    sample_rate: u32,
    left: &[f32],
    right: &[f32],
) -> Result<()> {
    if left.len() != right.len() {
        bail!("stereo WAV channels have mismatched lengths");
    }
    if left.iter().any(|v| !v.is_finite()) || right.iter().any(|v| !v.is_finite()) {
        bail!("stereo WAV contains non-finite samples");
    }
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).context("cannot create WAV")?;
    for (&l, &r) in left.iter().zip(right.iter()) {
        writer.write_sample((l.clamp(-1.0, 1.0) * 32767.0).round() as i16)?;
        writer.write_sample((r.clamp(-1.0, 1.0) * 32767.0).round() as i16)?;
    }
    writer.finalize().context("cannot finalize WAV")?;
    Ok(())
}

fn read_raw_wav(path: &Path) -> Result<(u32, usize, Vec<f32>)> {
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
    let channels = usize::from(spec.channels);
    if samples.is_empty()
        || !samples.len().is_multiple_of(channels)
        || samples.iter().any(|v| !v.is_finite())
    {
        bail!("WAV has invalid or empty sample data");
    }
    Ok((spec.sample_rate, channels, samples))
}

/// In-place iterative radix-2 Cooley-Tukey inverse FFT.
pub(crate) fn ifft_inplace(re: &mut [f64], im: &mut [f64], twiddle_re: &[f64], twiddle_im: &[f64]) {
    for v in im.iter_mut() {
        *v = -*v;
    }
    fft_inplace(re, im, twiddle_re, twiddle_im);
    let inv_n = 1.0 / re.len() as f64;
    for (r, i) in re.iter_mut().zip(im.iter_mut()) {
        *r *= inv_n;
        *i = -*i * inv_n;
    }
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
