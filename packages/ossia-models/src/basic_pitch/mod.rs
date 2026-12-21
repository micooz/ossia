//! Local CPU ONNX inference for Spotify Basic Pitch general-purpose audio-to-MIDI transcription.
//! See LICENSE.upstream and NOTICE for upstream attribution.
mod decode;
mod midi;

use anyhow::{anyhow, bail, ensure, Context, Result};
use ort::{session::Session, value::Tensor};
use std::path::Path;

pub const SAMPLE_RATE: u32 = 22_050;
const FFT_HOP: usize = 256;
const ANNOTATIONS_FPS: usize = SAMPLE_RATE as usize / FFT_HOP; // 86
const AUDIO_WINDOW_LENGTH: usize = 2;
const ANNOT_N_FRAMES: usize = ANNOTATIONS_FPS * AUDIO_WINDOW_LENGTH; // 172
const AUDIO_N_SAMPLES: usize = SAMPLE_RATE as usize * AUDIO_WINDOW_LENGTH - FFT_HOP; // 43_844
const OVERLAPPING_FRAMES: usize = 30;
const OVERLAP_LEN: usize = OVERLAPPING_FRAMES * FFT_HOP; // 7_680
const HOP_SIZE: usize = AUDIO_N_SAMPLES - OVERLAP_LEN; // 36_164
const HALF_OVERLAP_FRAMES: usize = OVERLAPPING_FRAMES / 2; // 15
const FRAMES_PER_WINDOW: usize = ANNOT_N_FRAMES - OVERLAPPING_FRAMES; // 142
const N_PITCHES: usize = 88;

/// Run the Basic Pitch audio transcription worker with model directory, input WAV and output MIDI.
pub fn run(args: &[std::ffi::OsString]) -> Result<()> {
    let [model_dir, input_wav, output_midi] = args else {
        bail!("usage: audio worker basic-pitch MODEL_DIRECTORY INPUT.wav OUTPUT.mid");
    };
    let dir = Path::new(model_dir);
    let model_path = if dir.is_file() {
        dir.to_path_buf()
    } else {
        dir.join("nmp.onnx")
    };
    crate::audio_progress::report(0, 100)?;
    let samples = crate::audio::read_wav_at_rate(Path::new(input_wav), SAMPLE_RATE)?;
    ensure!(
        samples.iter().any(|&s| s != 0.0),
        "Basic Pitch found no notes in this audio"
    );
    let orig_len = samples.len();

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
        .commit_from_file(&model_path)
        .with_context(|| format!("cannot load Basic Pitch model: {}", model_path.display()))?;

    let lead_pad = OVERLAP_LEN / 2;
    let mut padded = vec![0.0f32; lead_pad + orig_len];
    padded[lead_pad..].copy_from_slice(&samples);

    let total_chunks = padded.len().div_ceil(HOP_SIZE);
    crate::audio_progress::report(0, total_chunks)?;

    let mut all_frames = Vec::with_capacity(total_chunks * FRAMES_PER_WINDOW * N_PITCHES);
    let mut all_onsets = Vec::with_capacity(total_chunks * FRAMES_PER_WINDOW * N_PITCHES);

    for (chunk_idx, start) in (0..padded.len()).step_by(HOP_SIZE).enumerate() {
        let mut window = vec![0.0f32; AUDIO_N_SAMPLES];
        let copy_len = (padded.len() - start).min(AUDIO_N_SAMPLES);
        window[..copy_len].copy_from_slice(&padded[start..start + copy_len]);

        let input = Tensor::from_array(([1usize, AUDIO_N_SAMPLES, 1usize], window))?;
        let outputs = session.run(ort::inputs!["serving_default_input_2:0" => input])?;

        let (note_shape, note_vals) = outputs
            .get("StatefulPartitionedCall:1")
            .context("missing Basic Pitch note output")?
            .try_extract_tensor::<f32>()?;
        ensure!(
            note_shape.as_ref() == [1, ANNOT_N_FRAMES as i64, N_PITCHES as i64]
                && note_vals.iter().all(|v| v.is_finite()),
            "invalid Basic Pitch note output shape: {note_shape:?}"
        );
        let (onset_shape, onset_vals) = outputs
            .get("StatefulPartitionedCall:2")
            .context("missing Basic Pitch onset output")?
            .try_extract_tensor::<f32>()?;
        ensure!(
            onset_shape.as_ref() == [1, ANNOT_N_FRAMES as i64, N_PITCHES as i64]
                && onset_vals.iter().all(|v| v.is_finite()),
            "invalid Basic Pitch onset output shape: {onset_shape:?}"
        );

        let keep_start = HALF_OVERLAP_FRAMES * N_PITCHES;
        let keep_end = (ANNOT_N_FRAMES - HALF_OVERLAP_FRAMES) * N_PITCHES;
        all_frames.extend_from_slice(&note_vals[keep_start..keep_end]);
        all_onsets.extend_from_slice(&onset_vals[keep_start..keep_end]);

        crate::audio_progress::report(chunk_idx + 1, total_chunks)?;
    }

    let expected_frames = ((orig_len as f64 / HOP_SIZE as f64) * FRAMES_PER_WINDOW as f64) as usize;
    let total_frames = (all_frames.len() / N_PITCHES).min(expected_frames);
    all_frames.truncate(total_frames * N_PITCHES);
    all_onsets.truncate(total_frames * N_PITCHES);

    let notes = decode::decode(&all_frames, &all_onsets, total_frames);
    ensure!(
        !notes.is_empty(),
        "Basic Pitch found no notes in this audio"
    );
    std::fs::write(Path::new(output_midi), midi::encode(&notes))
        .context("cannot write Basic Pitch MIDI")?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/basic_pitch/mod.rs"]
mod tests;
