//! Local CPU ONNX inference for SCNet 4-stem music source separation.
//! See LICENSE.upstream and NOTICE for upstream attribution.
use crate::stft::{reflect_index, StftPlan};
use anyhow::{anyhow, bail, ensure, Context, Result};
use ort::{session::Session, value::Tensor};
use std::path::Path;

pub const SAMPLE_RATE: u32 = 44_100;
const N_FFT: usize = 4096;
const HOP: usize = 1024;
const BINS: usize = N_FFT / 2 + 1;
const FRAMES: usize = 476;
const SEGMENT: usize = 485_100;
const STEP: usize = 121_275; // floor(SEGMENT * 0.25)
const FADE: usize = 48_510; // floor(SEGMENT * 0.1)
const RAW_SOURCES: usize = 4; // drums, bass, other, vocals

/// Output stems supported by the SCNet separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stem {
    Vocals,
    Accompaniment,
    Drums,
    Bass,
    Other,
}

impl Stem {
    /// Parse a stem identifier as passed by the backend worker protocol.
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "vocals" => Ok(Self::Vocals),
            "accompaniment" => Ok(Self::Accompaniment),
            "drums" => Ok(Self::Drums),
            "bass" => Ok(Self::Bass),
            "other" => Ok(Self::Other),
            _ => bail!("unknown separation stem: {name}"),
        }
    }

    /// Canonical filename stem without extension.
    pub fn id(self) -> &'static str {
        match self {
            Self::Vocals => "vocals",
            Self::Accompaniment => "accompaniment",
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Other => "other",
        }
    }

    /// Raw SCNet output indices contributing to this stem (`drums=0, bass=1, other=2, vocals=3`).
    fn source_indices(self) -> &'static [usize] {
        match self {
            Self::Drums => &[0],
            Self::Bass => &[1],
            Self::Other => &[2],
            Self::Vocals => &[3],
            Self::Accompaniment => &[0, 1, 2],
        }
    }
}

fn parse_stems(raw: &str) -> Result<Vec<Stem>> {
    let names: Vec<String> = serde_json::from_str(raw).context("invalid stems JSON")?;
    ensure!(!names.is_empty(), "at least one stem must be requested");
    let mut stems = Vec::with_capacity(names.len());
    for name in names {
        let stem = Stem::parse(&name)?;
        ensure!(!stems.contains(&stem), "duplicate stem requested: {name}");
        stems.push(stem);
    }
    Ok(stems)
}

/// Normalize stereo audio by the mean and sample standard deviation of its mono mix.
fn normalize(channels: &[Vec<f32>; 2]) -> ([Vec<f32>; 2], f64) {
    let n = channels[0].len();
    debug_assert_eq!(n, channels[1].len());
    let mut mono = vec![0.0f64; n];
    let mut sum = 0.0f64;
    for i in 0..n {
        let m = 0.5 * (f64::from(channels[0][i]) + f64::from(channels[1][i]));
        mono[i] = m;
        sum += m;
    }
    let mean = sum / n as f64;
    let mut sq = 0.0f64;
    for &m in &mono {
        let d = m - mean;
        sq += d * d;
    }
    let std = (sq / n.saturating_sub(1).max(1) as f64).sqrt() + 1e-8;
    let norm_l = channels[0]
        .iter()
        .map(|&v| ((f64::from(v) - mean) / std) as f32)
        .collect();
    let norm_r = channels[1]
        .iter()
        .map(|&v| ((f64::from(v) - mean) / std) as f32)
        .collect();
    ([norm_l, norm_r], std)
}

/// Pack a stereo segment into SCNet's `[1, 4, 2049, 476]` complex spectrogram input.
fn encode_segment(plan: &StftPlan, seg: &[Vec<f32>; 2]) -> Vec<f32> {
    let padded_len = SEGMENT.max((FRAMES - 1) * HOP);
    let scale = 1.0 / (N_FFT as f64).sqrt();
    let mut spec = vec![0.0f32; 4 * BINS * FRAMES];
    let mut padded = vec![0.0f64; padded_len];
    for (c, ch) in seg.iter().enumerate() {
        padded.fill(0.0);
        for (dst, &src) in padded.iter_mut().zip(ch.iter()) {
            *dst = f64::from(src);
        }
        let (re, im, frames) = plan.stft_centered(&padded);
        debug_assert_eq!(frames, FRAMES);
        let plane = BINS * FRAMES;
        let base_re = (2 * c) * plane;
        let base_im = (2 * c + 1) * plane;
        for f in 0..BINS {
            for t in 0..FRAMES {
                let src = t * BINS + f;
                let dst = f * FRAMES + t;
                spec[base_re + dst] = (re[src] * scale) as f32;
                spec[base_im + dst] = (im[src] * scale) as f32;
            }
        }
    }
    spec
}

/// Reconstruct requested stems from SCNet's `[1, 16, 2049, 476]` output tensor.
fn decode_segment(
    plan: &StftPlan,
    envelope: &[f64],
    output: &[f32],
    stems: &[Stem],
) -> Vec<[Vec<f32>; 2]> {
    let unscale = (N_FFT as f64).sqrt();
    let plane = BINS * FRAMES;
    let mut re = vec![0.0f64; FRAMES * BINS];
    let mut im = vec![0.0f64; FRAMES * BINS];
    let mut decoded = Vec::with_capacity(stems.len());
    for &stem in stems {
        let sources = stem.source_indices();
        let mut channels = [Vec::new(), Vec::new()];
        for (c, out_ch) in channels.iter_mut().enumerate() {
            re.fill(0.0);
            im.fill(0.0);
            for &s in sources {
                let base_re = 2 * (s * 2 + c) * plane;
                let base_im = base_re + plane;
                for f in 0..BINS {
                    for t in 0..FRAMES {
                        let src = f * FRAMES + t;
                        let dst = t * BINS + f;
                        re[dst] += f64::from(output[base_re + src]) * unscale;
                        im[dst] += f64::from(output[base_im + src]) * unscale;
                    }
                }
            }
            *out_ch = plan.istft_centered(&re, &im, FRAMES, envelope, SEGMENT);
        }
        decoded.push(channels);
    }
    decoded
}

fn segment_starts(total_len: usize) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut s = 0usize;
    loop {
        starts.push(s);
        if s + SEGMENT >= total_len {
            break;
        }
        s += STEP;
    }
    starts
}

/// Run the full SCNet chunking, reflection, overlap-add and rescaling pipeline.
fn separate_with<F>(
    channels: &[Vec<f32>; 2],
    stems: &[Stem],
    mut run_segment: F,
    mut on_progress: impl FnMut(usize, usize) -> Result<()>,
) -> Result<Vec<[Vec<f32>; 2]>>
where
    F: FnMut(&[f32]) -> Result<Vec<f32>>,
{
    let n = channels[0].len();
    ensure!(n > 0 && n == channels[1].len(), "invalid stereo input");
    let plan = StftPlan::rectangular(N_FFT, HOP);
    debug_assert_eq!(plan.bins(), BINS);
    let envelope = plan.envelope(FRAMES);
    let (norm, std) = normalize(channels);

    let border = SEGMENT - STEP;
    let wide = n > 2 * border;
    let padded: [Vec<f32>; 2] = if wide {
        let m = n + 2 * border;
        let pad_channel = |ch: &[f32]| -> Vec<f32> {
            (0..m)
                .map(|i| ch[reflect_index(i as isize - border as isize, n)])
                .collect()
        };
        [pad_channel(&norm[0]), pad_channel(&norm[1])]
    } else {
        norm
    };

    let m = padded[0].len();
    let starts = segment_starts(m);
    on_progress(0, starts.len())?;

    let mut acc: Vec<[Vec<f64>; 2]> = (0..stems.len())
        .map(|_| [vec![0.0; m], vec![0.0; m]])
        .collect();
    let mut wsum = vec![0.0f64; m];
    let mut seg = [vec![0.0f32; SEGMENT], vec![0.0f32; SEGMENT]];

    for (k, &start) in starts.iter().enumerate() {
        let len = SEGMENT.min(m - start);
        let reflect = len > SEGMENT / 2;
        for c in 0..2 {
            for i in 0..SEGMENT {
                seg[c][i] = if i < len {
                    padded[c][start + i]
                } else if reflect {
                    padded[c][start + reflect_index(i as isize, len)]
                } else {
                    0.0
                };
            }
        }
        let input = encode_segment(&plan, &seg);
        let output = run_segment(&input)?;
        ensure!(
            output.len() == RAW_SOURCES * 4 * BINS * FRAMES && output.iter().all(|v| v.is_finite()),
            "invalid SCNet output tensor"
        );
        let chunk_stems = decode_segment(&plan, &envelope, &output, stems);

        for i in 0..len {
            let mut w = 1.0f64;
            if k > 0 && i < FADE {
                w = i as f64 / (FADE - 1) as f64;
            }
            if k + 1 < starts.len() && i >= SEGMENT - FADE {
                w = w.min((SEGMENT - 1 - i) as f64 / (FADE - 1) as f64);
            }
            wsum[start + i] += w;
            for (j, stem_audio) in chunk_stems.iter().enumerate() {
                acc[j][0][start + i] += f64::from(stem_audio[0][i]) * w;
                acc[j][1][start + i] += f64::from(stem_audio[1][i]) * w;
            }
        }
        on_progress(k + 1, starts.len())?;
    }

    let offset = if wide { border } else { 0 };
    let mut results = Vec::with_capacity(stems.len());
    for stem_acc in acc {
        let mut out_l = vec![0.0f32; n];
        let mut out_r = vec![0.0f32; n];
        for i in 0..n {
            let w = wsum[offset + i];
            if w > 0.0 {
                out_l[i] = ((stem_acc[0][offset + i] / w) * std) as f32;
                out_r[i] = ((stem_acc[1][offset + i] / w) * std) as f32;
            }
        }
        results.push([out_l, out_r]);
    }
    Ok(results)
}

/// Run the local audio separation worker with model path, input WAV, output directory and stems JSON.
pub fn run(args: &[std::ffi::OsString]) -> Result<()> {
    let [model_path, input_wav, output_dir, stems_arg] = args else {
        bail!("usage: audio worker scnet MODEL.onnx INPUT.wav OUTPUT_DIR STEMS_JSON");
    };
    let stems = parse_stems(&stems_arg.to_string_lossy())?;
    let channels = crate::audio::read_stereo_at_rate(Path::new(input_wav), SAMPLE_RATE)?;
    let env = ort::init()
        .with_execution_providers([ort::ep::CPU::default().build()])
        .build()?;
    let mut session = Session::builder(&env)?
        .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(4)
        .map_err(|e| anyhow!("{e}"))?
        .with_memory_pattern(false)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(Path::new(model_path))?;

    let separated = separate_with(
        &channels,
        &stems,
        |input| {
            let tensor = Tensor::from_array(([1usize, 4, BINS, FRAMES], input.to_vec()))?;
            let out = session.run(ort::inputs!["mix_spec" => tensor])?;
            let (shape, values) = out
                .get("stems_spec")
                .context("missing SCNet output stems_spec")?
                .try_extract_tensor::<f32>()?;
            ensure!(
                shape.as_ref() == [1, 16, BINS as i64, FRAMES as i64],
                "unexpected SCNet output shape: {shape:?}"
            );
            Ok(values.to_vec())
        },
        crate::audio_progress::report,
    )?;

    let out_dir = Path::new(output_dir);
    std::fs::create_dir_all(out_dir).context("cannot create SCNet output directory")?;
    for (&stem, [left, right]) in stems.iter().zip(separated.iter()) {
        let dest = out_dir.join(format!("{}.wav", stem.id()));
        crate::audio::write_stereo_wav(&dest, SAMPLE_RATE, left, right)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/scnet/mod.rs"]
mod tests;
