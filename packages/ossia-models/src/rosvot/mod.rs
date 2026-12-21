//! Local CPU ONNX inference for ROSVOT (RMVPE + RWBD + ROSVOT) singing voice transcription.
//! See LICENSE.upstream and NOTICE for upstream attribution.
mod decode;
mod features;
mod midi;

use anyhow::{anyhow, bail, ensure, Context, Result};
use decode::Note;
use features::{
    RosvotFrontend, RMVPE_HOP, RMVPE_MELS, RMVPE_RATE, ROSVOT_HOP, ROSVOT_MELS, ROSVOT_RATE,
};
use ort::{session::Session, value::Tensor};
use std::path::Path;

const WORD_BD_THRESHOLD: f32 = 0.5;
const NOTE_BD_THRESHOLD: f32 = 0.85;
const MIN_GAP_FRAMES: usize = 17; // round(90 ms * 24000 / 1000 / 128)
const REF_MIN_GAP_FRAMES: usize = 8; // round(40 ms * 24000 / 1000 / 128)
const HIDDEN_SIZE: usize = 256;
const ATTN_HEADS: usize = 4;

// Long recordings are processed in overlapping 30 s windows to bound Conformer memory and PE length.
const CHUNK_SECONDS: f64 = 30.0;
const STEP_SECONDS: f64 = 24.0;

/// Run the ROSVOT vocal melody transcription worker with model directory, input WAV and output MIDI.
pub fn run(args: &[std::ffi::OsString]) -> Result<()> {
    let [model_dir, input_wav, output_midi] = args else {
        bail!("usage: audio worker rosvot MODEL_DIRECTORY INPUT.wav OUTPUT.mid");
    };
    let dir = Path::new(model_dir);
    crate::audio_progress::report(0, 100)?;

    let wav_24k = crate::audio::read_wav_at_rate(Path::new(input_wav), ROSVOT_RATE)?;
    ensure!(
        wav_24k.iter().any(|&s| s != 0.0),
        "ROSVOT found no singing notes in this audio"
    );
    let wav_16k = crate::audio::read_wav_at_rate(Path::new(input_wav), RMVPE_RATE)?;
    let frontend = RosvotFrontend::load(dir)?;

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

    let mut rmvpe_sess = build_session("rmvpe.onnx")?;
    let mut rwbd_sess = build_session("rwbd.onnx")?;
    let mut enc_sess = build_session("rosvot-encoder.onnx")?;
    let mut pitch_sess = build_session("rosvot-pitch.onnx")?;

    let duration = wav_24k.len() as f64 / f64::from(ROSVOT_RATE);
    let chunk_24k = (CHUNK_SECONDS * f64::from(ROSVOT_RATE)).round() as usize;
    let step_24k = (STEP_SECONDS * f64::from(ROSVOT_RATE)).round() as usize;

    let starts_24k: Vec<usize> = if wav_24k.len() <= chunk_24k {
        vec![0]
    } else {
        let mut s = Vec::new();
        let mut pos = 0usize;
        while pos < wav_24k.len() {
            s.push(pos);
            if pos + chunk_24k >= wav_24k.len() {
                break;
            }
            pos += step_24k;
        }
        s
    };

    let total_chunks = starts_24k.len();
    crate::audio_progress::report(0, total_chunks)?;

    let mut all_notes: Vec<Note> = Vec::new();
    let half_overlap = (CHUNK_SECONDS - STEP_SECONDS) * 0.5;

    for (chunk_idx, &start_24k) in starts_24k.iter().enumerate() {
        let end_24k = (start_24k + chunk_24k).min(wav_24k.len());
        let slice_24k = &wav_24k[start_24k..end_24k];

        let start_16k =
            (start_24k as u64 * u64::from(RMVPE_RATE) / u64::from(ROSVOT_RATE)) as usize;
        let end_16k = ((end_24k as u64 * u64::from(RMVPE_RATE) / u64::from(ROSVOT_RATE)) as usize)
            .min(wav_16k.len());
        let slice_16k = if start_16k < end_16k {
            &wav_16k[start_16k..end_16k]
        } else {
            &wav_16k[..1]
        };

        let chunk_notes = run_chunk(
            &frontend,
            &mut rmvpe_sess,
            &mut rwbd_sess,
            &mut enc_sess,
            &mut pitch_sess,
            slice_16k,
            slice_24k,
        )?;

        let offset_sec = start_24k as f64 / f64::from(ROSVOT_RATE);
        let keep_lo = if chunk_idx == 0 {
            0.0
        } else {
            offset_sec + half_overlap
        };
        let keep_hi = if chunk_idx + 1 == total_chunks {
            duration + 1.0
        } else {
            offset_sec + CHUNK_SECONDS - half_overlap
        };

        for mut note in chunk_notes {
            note.start = (note.start + offset_sec).clamp(0.0, duration);
            note.end = (note.end + offset_sec).clamp(note.start, duration);
            let mid = 0.5 * (note.start + note.end);
            if mid >= keep_lo && mid < keep_hi && note.end > note.start {
                all_notes.push(note);
            }
        }
        crate::audio_progress::report(chunk_idx + 1, total_chunks)?;
    }

    decode::resolve_overlaps(&mut all_notes);
    ensure!(
        !all_notes.is_empty(),
        "ROSVOT found no singing notes in this audio"
    );
    std::fs::write(Path::new(output_midi), midi::encode(&all_notes))
        .context("cannot write ROSVOT MIDI")?;
    Ok(())
}

fn run_chunk(
    frontend: &RosvotFrontend,
    rmvpe_sess: &mut Session,
    rwbd_sess: &mut Session,
    enc_sess: &mut Session,
    pitch_sess: &mut Session,
    wav_16k: &[f32],
    wav_24k: &[f32],
) -> Result<Vec<Note>> {
    // 1. RMVPE pitch extraction at 16 kHz (100 fps).
    let (rmvpe_mel, rmvpe_valid, rmvpe_padded) = frontend.extract_rmvpe_mel(wav_16k);
    let rmvpe_tensor = Tensor::from_array(([1usize, RMVPE_MELS, rmvpe_padded], rmvpe_mel))?;
    let rmvpe_out = rmvpe_sess.run(ort::inputs!["mel" => rmvpe_tensor])?;
    let (h_shape, hidden) = rmvpe_out
        .get("hidden")
        .context("missing RMVPE output hidden")?
        .try_extract_tensor::<f32>()?;
    ensure!(
        h_shape.as_ref() == [1, rmvpe_padded as i64, 360] && hidden.iter().all(|v| v.is_finite()),
        "invalid RMVPE hidden output shape: {h_shape:?}"
    );
    let f0_100hz = decode::rmvpe_hidden_to_f0(hidden, rmvpe_valid);

    // 2. ROSVOT 24 kHz mel (187.5 fps) + aligned coarse pitch & UV.
    let (mel_24k, real_len, padded_len) = frontend.extract_rosvot_mel(wav_24k);
    let (pitch_coarse, uv) = decode::align_f0_to_rosvot(&f0_100hz, real_len, padded_len);

    // 3. RWBD word boundary prediction.
    let mel_t1 = Tensor::from_array(([1usize, padded_len, ROSVOT_MELS], mel_24k.clone()))?;
    let pitch_t1 = Tensor::from_array(([1usize, padded_len], pitch_coarse.clone()))?;
    let uv_t1 = Tensor::from_array(([1usize, padded_len], uv.clone()))?;
    let rwbd_out =
        rwbd_sess.run(ort::inputs!["mel" => mel_t1, "pitch" => pitch_t1, "uv" => uv_t1])?;
    let (w_shape, word_bd_logits) = rwbd_out
        .get("word_bd_logits")
        .context("missing RWBD word_bd_logits")?
        .try_extract_tensor::<f32>()?;
    ensure!(
        w_shape.as_ref() == [1, padded_len as i64] && word_bd_logits.iter().all(|v| v.is_finite()),
        "invalid RWBD word_bd_logits shape: {w_shape:?}"
    );
    let word_bd = decode::regulate_boundary(
        word_bd_logits,
        WORD_BD_THRESHOLD,
        MIN_GAP_FRAMES,
        None,
        0,
        real_len,
    );

    // 4. ROSVOT encoder: note boundary logits + frame features + attention weights.
    let mel_t2 = Tensor::from_array(([1usize, padded_len, ROSVOT_MELS], mel_24k))?;
    let wbd_t = Tensor::from_array(([1usize, padded_len], word_bd.clone()))?;
    let pitch_t2 = Tensor::from_array(([1usize, padded_len], pitch_coarse))?;
    let uv_t2 = Tensor::from_array(([1usize, padded_len], uv))?;
    let enc_out = enc_sess.run(ort::inputs![
        "mel" => mel_t2,
        "word_bd" => wbd_t,
        "pitch" => pitch_t2,
        "uv" => uv_t2
    ])?;

    let (f_shape, feat) = enc_out
        .get("feat")
        .context("missing ROSVOT feat output")?
        .try_extract_tensor::<f32>()?;
    ensure!(
        f_shape.as_ref() == [1, padded_len as i64, HIDDEN_SIZE as i64]
            && feat.iter().all(|v| v.is_finite()),
        "invalid ROSVOT feat shape: {f_shape:?}"
    );
    let (b_shape, note_bd_logits) = enc_out
        .get("note_bd_logits")
        .context("missing ROSVOT note_bd_logits output")?
        .try_extract_tensor::<f32>()?;
    ensure!(
        b_shape.as_ref() == [1, padded_len as i64] && note_bd_logits.iter().all(|v| v.is_finite()),
        "invalid ROSVOT note_bd_logits shape: {b_shape:?}"
    );
    let (a_shape, attn) = enc_out
        .get("attn")
        .context("missing ROSVOT attn output")?
        .try_extract_tensor::<f32>()?;
    ensure!(
        a_shape.as_ref() == [1, padded_len as i64, ATTN_HEADS as i64]
            && attn.iter().all(|v| v.is_finite()),
        "invalid ROSVOT attn shape: {a_shape:?}"
    );

    let note_bd = decode::regulate_boundary(
        note_bd_logits,
        NOTE_BD_THRESHOLD,
        MIN_GAP_FRAMES,
        Some(&word_bd),
        REF_MIN_GAP_FRAMES,
        real_len,
    );

    // 5. Attention-weighted segment aggregation + ROSVOT pitch head.
    let (note_agg, n_notes) =
        decode::aggregate_note_features(feat, attn, &note_bd, padded_len, HIDDEN_SIZE, ATTN_HEADS);
    if n_notes == 0 {
        return Ok(Vec::new());
    }
    let agg_t = Tensor::from_array(([1usize, n_notes, HIDDEN_SIZE], note_agg))?;
    let pitch_out = pitch_sess.run(ort::inputs!["note_aggregate" => agg_t])?;
    let (p_shape, note_logits) = pitch_out
        .get("note_logits")
        .context("missing ROSVOT note_logits output")?
        .try_extract_tensor::<f32>()?;
    let n_classes = *p_shape.get(2).unwrap_or(&0) as usize;
    ensure!(
        p_shape.len() == 3
            && p_shape[0] == 1
            && p_shape[1] == n_notes as i64
            && n_classes >= 86
            && note_logits.iter().all(|v| v.is_finite()),
        "invalid ROSVOT note_logits shape: {p_shape:?}"
    );

    let _ = RMVPE_HOP; // document hop alignment
    Ok(decode::assemble_notes(
        &note_bd[..real_len],
        note_logits,
        n_notes,
        n_classes,
        ROSVOT_HOP,
        ROSVOT_RATE,
    ))
}

#[cfg(test)]
#[path = "../../tests/rosvot/mod.rs"]
mod tests;
