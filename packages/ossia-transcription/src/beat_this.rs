//! Beat This! frame activations used by the automatic notation pipeline.

use anyhow::{anyhow, bail, Result};
use ort::{session::Session, value::Tensor};
use std::path::Path;

const BINS: usize = 128;
const CHUNK: usize = 1500;
const BORDER: usize = 6;
use ossia_types::{
    BeatThisActivations as Activations, BeatThisOutput, BEAT_THIS_FPS, BEAT_THIS_NORMAL_VIEW,
    BEAT_THIS_SCALES,
};

/// Run local beat detection using a WAV and two installed ONNX model files.
pub fn run(args: &[std::ffi::OsString]) -> Result<()> {
    if args.len() != 4 {
        bail!("usage: beat-this MEL.onnx MODEL.onnx INPUT.wav OUTPUT.json");
    }
    let audio = crate::audio::read_wav_at_rate(Path::new(&args[2]), 22_050)?;
    let mut model = BeatThis::load(Path::new(&args[0]), Path::new(&args[1]))?;
    let activations = model.infer(&audio)?;
    let peaks = peaks(&activations)?;
    let output = std::fs::File::create(Path::new(&args[3]))?;
    serde_json::to_writer(
        std::io::BufWriter::new(output),
        &BeatThisOutput {
            activations,
            beats: peaks.beats,
            downbeats: peaks.downbeats,
        },
    )?;
    Ok(())
}

/// Beat and downbeat times obtained from the normal-speed activation view.
pub struct Peaks {
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
}

/// Apply the upstream peak selection and align downbeats to nearby beats.
pub fn peaks(activations: &Activations) -> Result<Peaks> {
    let normal = activations
        .views
        .get(BEAT_THIS_NORMAL_VIEW)
        .filter(|view| view.len() == activations.frames)
        .ok_or_else(|| anyhow!("invalid normal-speed beat activations"))?;
    if normal.iter().flatten().any(|value| !value.is_finite()) {
        bail!("beat activations contain non-finite values");
    }
    let peaks = |channel: usize| -> Vec<f64> {
        let mut groups: Vec<(f64, usize)> = Vec::new();
        for (index, row) in normal.iter().enumerate() {
            let value = row[channel];
            let start = index.saturating_sub(3);
            let end = (index + 4).min(normal.len());
            if value <= 0.0
                || normal[start..end]
                    .iter()
                    .any(|other| other[channel] > value)
            {
                continue;
            }
            if let Some((mean, count)) = groups.last_mut() {
                if index as f64 - *mean <= 1.0 {
                    *count += 1;
                    *mean += (index as f64 - *mean) / *count as f64;
                    continue;
                }
            }
            groups.push((index as f64, 1));
        }
        groups
            .into_iter()
            .map(|(frame, _)| frame / BEAT_THIS_FPS)
            .collect()
    };
    let beats = peaks(0);
    let mut downbeats = peaks(1);
    if !beats.is_empty() {
        for downbeat in &mut downbeats {
            let next = beats.partition_point(|beat| beat < downbeat);
            let left = next.saturating_sub(1);
            let right = next.min(beats.len() - 1);
            *downbeat = if (*downbeat - beats[left]).abs() <= (*downbeat - beats[right]).abs() {
                beats[left]
            } else {
                beats[right]
            };
        }
    }
    downbeats.sort_by(f64::total_cmp);
    downbeats.dedup();
    Ok(Peaks { beats, downbeats })
}

/// Load the feature and beat models using the same CPU runtime as audio transcription.
pub struct BeatThis {
    mel: Session,
    beat: Session,
}

impl BeatThis {
    /// Load ONNX models from local files.
    pub fn load(mel_path: &Path, beat_path: &Path) -> Result<Self> {
        let env = ort::init()
            .with_execution_providers([ort::ep::CPU::default().build()])
            .build()?;
        let load = |path: &Path| -> Result<Session> {
            Ok(Session::builder(&env)?
                .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
                .map_err(|error| anyhow!("{error}"))?
                .with_intra_threads(4)
                .map_err(|error| anyhow!("{error}"))?
                .commit_from_file(path)?)
        };
        Ok(Self {
            mel: load(mel_path)?,
            beat: load(beat_path)?,
        })
    }

    /// Infer logits from finite, mono, 22050 Hz PCM samples.
    pub fn infer(&mut self, audio: &[f32]) -> Result<Activations> {
        if audio.len() < 22_050
            || audio.len() > 20 * 60 * 22_050
            || audio.iter().any(|sample| !sample.is_finite())
        {
            bail!("beat detection requires one second to 20 minutes of finite mono audio");
        }
        let input = Tensor::from_array(([1, audio.len()], audio.to_vec()))?;
        let output = self.mel.run(ort::inputs!["audio" => input])?;
        let (shape, data) = output
            .get("mel")
            .ok_or_else(|| anyhow!("missing Beat This! mel output"))?
            .try_extract_tensor::<f32>()?;
        if shape.len() != 2
            || shape[1] != BINS as i64
            || shape[0] < 2
            || data.iter().any(|value| !value.is_finite())
        {
            bail!("invalid Beat This! mel output");
        }
        let frames = shape[0] as usize;
        let mel = data.to_vec();
        drop(output);
        let mut views = Vec::with_capacity(BEAT_THIS_SCALES.len());
        for scale in BEAT_THIS_SCALES {
            let warped_frames = (((frames - 1) as f64 * scale).round_ties_even() as usize) + 1;
            let warped = resize(&mel, BINS, warped_frames);
            let logits = self.predict(&warped)?;
            let flattened: Vec<f32> = logits.iter().flat_map(|row| *row).collect();
            views.push(
                resize(&flattened, 2, frames)
                    .chunks_exact(2)
                    .map(|pair| [pair[0], pair[1]])
                    .collect(),
            );
        }
        Ok(Activations { frames, views })
    }

    fn predict(&mut self, mel: &[f32]) -> Result<Vec<[f32; 2]>> {
        let frames = mel.len() / BINS;
        let step = CHUNK - 2 * BORDER;
        let mut starts: Vec<isize> = (-((BORDER) as isize)..(frames as isize - BORDER as isize))
            .step_by(step)
            .collect();
        if frames > step {
            *starts.last_mut().unwrap() = frames as isize - (CHUNK - BORDER) as isize;
        }
        let mut result = vec![[f32::NAN; 2]; frames];
        for start in starts.into_iter().rev() {
            let end = (start + CHUNK as isize).min(frames as isize);
            let begin = start.max(0);
            let left = (-start).max(0) as usize;
            let right =
                (start + CHUNK as isize - frames as isize).clamp(0, BORDER as isize) as usize;
            let chunk_frames = left + (end - begin) as usize + right;
            let mut chunk = vec![0.0; chunk_frames * BINS];
            chunk[left * BINS..(chunk_frames - right) * BINS]
                .copy_from_slice(&mel[begin as usize * BINS..end as usize * BINS]);
            let input = Tensor::from_array(([1, chunk_frames, BINS], chunk))?;
            let output = self.beat.run(ort::inputs!["mel" => input])?;
            let (beat_shape, beat) = output
                .get("beat_logits")
                .ok_or_else(|| anyhow!("missing Beat This! beat output"))?
                .try_extract_tensor::<f32>()?;
            let (down_shape, down) = output
                .get("downbeat_logits")
                .ok_or_else(|| anyhow!("missing Beat This! downbeat output"))?
                .try_extract_tensor::<f32>()?;
            if beat_shape.as_ref() != [1, chunk_frames as i64]
                || down_shape.as_ref() != [1, chunk_frames as i64]
                || beat.iter().chain(down).any(|value| !value.is_finite())
            {
                bail!("invalid Beat This! frame output");
            }
            for index in BORDER..chunk_frames - BORDER {
                let target = (start + index as isize) as usize;
                result[target] = [beat[index], down[index]];
            }
        }
        if result.iter().flatten().any(|value| !value.is_finite()) {
            bail!("incomplete Beat This! frame output");
        }
        Ok(result)
    }
}

fn resize(input: &[f32], width: usize, frames: usize) -> Vec<f32> {
    let original = input.len() / width;
    if original == frames {
        return input.to_vec();
    }
    let mut output = Vec::with_capacity(frames * width);
    for index in 0..frames {
        let position = index as f64 * (original - 1) as f64 / (frames - 1) as f64;
        let left = position.floor() as usize;
        let right = (left + 1).min(original - 1);
        let fraction = (position - left as f64) as f32;
        for bin in 0..width {
            let first = input[left * width + bin];
            let second = input[right * width + bin];
            output.push(first + fraction * (second - first));
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{peaks, resize, Activations};

    #[test]
    fn interpolation_preserves_endpoints_and_channels() {
        let source = [0.0, 10.0, 2.0, 20.0, 4.0, 30.0];
        assert_eq!(
            resize(&source, 2, 5),
            [0.0, 10.0, 1.0, 15.0, 2.0, 20.0, 3.0, 25.0, 4.0, 30.0]
        );
        assert_eq!(resize(&source, 2, 2), [0.0, 10.0, 4.0, 30.0]);
    }

    #[test]
    fn peak_detection_aligns_and_deduplicates_downbeats() {
        let mut normal = vec![[-1.0, -1.0]; 30];
        normal[4][0] = 1.0;
        normal[12][0] = 2.0;
        normal[20][0] = 1.0;
        normal[11][1] = 2.0;
        normal[15][1] = 1.0;
        let activations = Activations {
            frames: normal.len(),
            views: vec![normal.clone(), normal.clone(), normal.clone(), normal],
        };
        let result = peaks(&activations).unwrap();
        assert_eq!(result.beats, [0.08, 0.24, 0.4]);
        assert_eq!(result.downbeats, [0.24]);
    }

    #[test]
    fn peak_detection_rejects_missing_or_nonfinite_normal_view() {
        let empty = Activations {
            frames: 10,
            views: vec![],
        };
        assert!(peaks(&empty).is_err());
        let mut view = vec![[0.0, 0.0]; 10];
        view[3][1] = f32::NAN;
        let invalid = Activations {
            frames: 10,
            views: vec![view; 4],
        };
        assert!(peaks(&invalid).is_err());
    }
}
