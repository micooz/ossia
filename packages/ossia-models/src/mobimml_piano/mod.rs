mod decode;
mod midi;

use anyhow::{anyhow, bail, Result};
use ort::{session::Session, value::Tensor};
use std::path::PathBuf;

const WINDOW: usize = 160_000;
const HOP: usize = 80_000;
const FRAMES: usize = 1001;
const NAMES: [&str; 7] = [
    "reg_onset_output",
    "reg_offset_output",
    "frame_output",
    "velocity_output",
    "reg_pedal_onset_output",
    "reg_pedal_offset_output",
    "pedal_frame_output",
];

/// Run the piano transcription worker on a WAV input.
pub fn run(args: &[std::ffi::OsString]) -> Result<()> {
    if args.len() != 3 {
        bail!("usage: audio worker piano MODEL.onnx INPUT.wav OUTPUT.mid");
    }
    let samples = crate::audio::read_wav(&PathBuf::from(&args[1]))?;
    let duration = samples.len() as f64 / 16_000.;
    let env = ort::init()
        .with_execution_providers([ort::ep::CPU::default().build()])
        .build()?;
    let mut model = Session::builder(&env)?
        .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(4)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(PathBuf::from(&args[0]))?;
    let padded = samples.len().div_ceil(WINDOW) * WINDOW;
    let count = (padded - WINDOW) / HOP + 1;
    crate::audio_progress::report(0, count)?;
    let mut outputs: Vec<Vec<f32>> = (0..7).map(|_| Vec::new()).collect();
    for chunk in 0..count {
        let start = chunk * HOP;
        let mut wave = vec![0f32; WINDOW];
        if start < samples.len() {
            let end = (start + WINDOW).min(samples.len());
            wave[..end - start].copy_from_slice(&samples[start..end]);
        }
        let input = Tensor::from_array(([1usize, WINDOW], wave))?;
        let result = model.run(ort::inputs!["waveform" => input])?;
        for (index, name) in NAMES.iter().enumerate() {
            let width = if index < 4 { 88 } else { 1 };
            let (shape, values) = result
                .get(*name)
                .ok_or_else(|| anyhow!("missing piano model output: {name}"))?
                .try_extract_tensor::<f32>()?;
            if shape.as_ref() != [1, FRAMES as i64, width as i64]
                || values.iter().any(|x| !x.is_finite())
            {
                bail!("invalid piano model output: {name}");
            }
            let (first, last) = if count == 1 {
                (0, FRAMES)
            } else if chunk == 0 {
                (0, 750)
            } else if chunk + 1 == count {
                (250, 1000)
            } else {
                (250, 750)
            };
            outputs[index].extend_from_slice(&values[first * width..last * width]);
        }
        crate::audio_progress::report(chunk + 1, count)?;
    }
    let events = decode::decode(&outputs, duration)?;
    if events.notes.is_empty() {
        bail!("Piano transcription found no notes in this audio");
    }
    std::fs::write(PathBuf::from(&args[2]), midi::encode(&events))?;
    Ok(())
}
