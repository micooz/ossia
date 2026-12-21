//! Local CPU ONNX inference for Transkun v2 Neural Semi-CRF piano transcription.
//! See LICENSE.upstream and NOTICE for upstream attribution.
mod decode;
mod features;
mod midi;

use anyhow::{anyhow, bail, ensure, Context, Result};
use features::{MelFrontend, HOP_SIZE, N_MELS, N_SYMBOLS, N_WINDOWS, SAMPLE_RATE};
use ort::{session::Session, value::Tensor};
use std::path::Path;

const SEGMENT_SECONDS: f64 = 16.0;
const STEP_SECONDS: f64 = 8.0;

/// Run the Transkun piano transcription worker with model directory, input WAV and output MIDI.
pub fn run(args: &[std::ffi::OsString]) -> Result<()> {
    let [model_dir, input_wav, output_midi] = args else {
        bail!("usage: audio worker transkun MODEL_DIRECTORY INPUT.wav OUTPUT.mid");
    };
    let dir = Path::new(model_dir);
    crate::audio_progress::report(0, 100)?;
    let samples = crate::audio::read_wav_at_rate(Path::new(input_wav), SAMPLE_RATE)?;
    ensure!(
        samples.iter().any(|&s| s != 0.0),
        "Transkun found no notes in this audio"
    );
    let duration = samples.len() as f64 / f64::from(SAMPLE_RATE);

    let frontend = MelFrontend::load(dir)?;
    let symbols = features::load_symbols(dir)?;

    let env = ort::init()
        .with_execution_providers([ort::ep::CPU::default().build()])
        .build()?;
    let build_session = |file: &str| -> Result<Session> {
        Ok(Session::builder(&env)?
            .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
            .map_err(|e| anyhow!("{e}"))?
            .with_intra_threads(4)
            .map_err(|e| anyhow!("{e}"))?
            .with_memory_pattern(false)
            .map_err(|e| anyhow!("{e}"))?
            .commit_from_file(dir.join(file))?)
    };
    let mut main_sess = build_session("transkun.onnx")?;
    let mut heads_sess = build_session("transkun-heads.onnx")?;

    let pad_seconds = SEGMENT_SECONDS - STEP_SECONDS;
    let pad_samples = (pad_seconds * f64::from(SAMPLE_RATE)).ceil() as usize;
    let mut padded = vec![0.0f32; samples.len() + 2 * pad_samples];
    padded[pad_samples..pad_samples + samples.len()].copy_from_slice(&samples);
    let n_sample = padded.len();

    let step_frames = (STEP_SECONDS * f64::from(SAMPLE_RATE) / HOP_SIZE as f64).ceil() as usize;
    let step_size = step_frames * HOP_SIZE;
    let segment_size = (SEGMENT_SECONDS * f64::from(SAMPLE_RATE)).ceil() as usize;
    let last_frame_idx = (segment_size as f64 / HOP_SIZE as f64).round() as usize;
    let start_frame_idx = (pad_seconds * f64::from(SAMPLE_RATE) / HOP_SIZE as f64).floor() as usize;
    let frame_dur = HOP_SIZE as f64 / f64::from(SAMPLE_RATE);

    let total_chunks = n_sample.div_ceil(step_size);
    crate::audio_progress::report(0, total_chunks)?;

    let mut start_pos = vec![start_frame_idx; N_SYMBOLS];
    let mut segments_notes = Vec::with_capacity(total_chunks);

    for (chunk_idx, start_sample) in (0..n_sample).step_by(step_size).enumerate() {
        let end_sample = (start_sample + segment_size).min(n_sample);
        let mut cur_slice = vec![0.0f32; segment_size];
        let copy_len = end_sample - start_sample;
        cur_slice[..copy_len].copy_from_slice(&padded[start_sample..end_sample]);

        let (feat, n_frames) = frontend.extract(&cur_slice);
        let feat_tensor = Tensor::from_array(([1usize, n_frames, N_MELS, N_WINDOWS], feat))?;
        let main_out = main_sess.run(ort::inputs!["featuresBatch" => feat_tensor])?;

        let (s_shape, s_vals) = main_out
            .get("S")
            .context("missing Transkun output S")?
            .try_extract_tensor::<f32>()?;
        ensure!(
            s_shape.as_ref() == [n_frames as i64, n_frames as i64, N_SYMBOLS as i64]
                && s_vals.iter().all(|v| v.is_finite()),
            "invalid Transkun S output shape: {s_shape:?}"
        );
        let (ctx_shape, ctx_vals) = main_out
            .get("ctx")
            .context("missing Transkun output ctx")?
            .try_extract_tensor::<f32>()?;
        ensure!(
            ctx_shape.as_ref() == [N_SYMBOLS as i64, n_frames as i64, 256]
                && ctx_vals.iter().all(|v| v.is_finite()),
            "invalid Transkun ctx output shape: {ctx_shape:?}"
        );

        let intervals = decode::viterbi_backward(s_vals, n_frames, N_SYMBOLS, Some(&start_pos));
        let n_intervals: usize = intervals.iter().map(Vec::len).sum();

        let (mut seg_notes, last_p) = if n_intervals == 0 {
            (Vec::new(), vec![0usize; N_SYMBOLS])
        } else {
            let attr = decode::gather_interval_features(ctx_vals, n_frames, &intervals);
            let attr_tensor = Tensor::from_array(([n_intervals, 768usize], attr))?;
            let head_out = heads_sess.run(ort::inputs!["attr" => attr_tensor])?;

            let (v_shape, vel_logits) = head_out
                .get("velLogits")
                .context("missing Transkun output velLogits")?
                .try_extract_tensor::<f32>()?;
            ensure!(
                v_shape.as_ref() == [n_intervals as i64, 128]
                    && vel_logits.iter().all(|v| v.is_finite()),
                "invalid Transkun velLogits output"
            );
            let (of_shape, of_raw) = head_out
                .get("ofRaw")
                .context("missing Transkun output ofRaw")?
                .try_extract_tensor::<f32>()?;
            ensure!(
                of_shape.as_ref() == [n_intervals as i64, 4]
                    && of_raw.iter().all(|v| v.is_finite()),
                "invalid Transkun ofRaw output"
            );

            decode::assemble_segment_notes(
                &intervals,
                &symbols,
                vel_logits,
                of_raw,
                frame_dur,
                last_frame_idx,
            )
        };

        start_pos = last_p
            .iter()
            .map(|&p| p.saturating_sub(step_frames))
            .collect();

        let begin_time = start_sample as f64 / f64::from(SAMPLE_RATE) - pad_seconds;
        for note in &mut seg_notes {
            note.start = (note.start + begin_time).max(0.0);
            note.end = (note.end + begin_time).max(note.start);
        }
        segments_notes.push(seg_notes);
        crate::audio_progress::report(chunk_idx + 1, total_chunks)?;
    }

    let notes = decode::stitch_and_resolve(segments_notes, duration);
    ensure!(
        notes.iter().any(|n| n.pitch >= 21),
        "Transkun found no notes in this audio"
    );
    std::fs::write(Path::new(output_midi), midi::encode(&notes))
        .context("cannot write Transkun MIDI")?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/transkun/mod.rs"]
mod tests;
