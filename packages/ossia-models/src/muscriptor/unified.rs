//! Inference for the unified explicit-cache MuScriptor ONNX exports.
use super::{
    audio,
    instrument::{select_token, InstrumentCondition},
    midi, tokenizer,
};
use anyhow::{anyhow, Result};
use ort::{session::Session, value::Tensor};
use std::{ffi::OsString, path::PathBuf};

pub(super) fn run(args: &[OsString], variant: &str) -> Result<()> {
    let medium = variant != "unified-small-fp32";
    let (layers, heads, dim, initial_token) = if medium {
        (24usize, 16usize, 1024usize, 1395i64)
    } else {
        (14usize, 12usize, 768usize, 1393i64)
    };
    if !(3..=4).contains(&args.len()) {
        return Err(anyhow!("usage: MODEL_DIRECTORY INPUT.wav OUTPUT.mid"));
    }
    let model = PathBuf::from(&args[0]);
    let condition = InstrumentCondition::parse(args.get(3))?;
    let instrument_ids = condition
        .as_ref()
        .map_or_else(|| vec![-1], |c| c.groups.clone());
    let samples = audio::read_wav(&PathBuf::from(&args[1]))?;
    let env = ort::init()
        .with_execution_providers([ort::ep::CPU::default().build()])
        .build()?;
    let mut conditioner = Session::builder(&env)?
        .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(4)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(model.join(if medium {
            "medium-conditioner.onnx"
        } else {
            "small-conditioner.onnx"
        }))?;
    let mut decoder = Session::builder(&env)?
        .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(4)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(model.join(match variant {
            "unified-small-fp32" => "small-decoder-fp32.onnx",
            "unified-medium-fp16" => "medium-decoder-fp16.onnx",
            "unified-medium-fp8" => "medium-decoder-fp8.onnx",
            _ => return Err(anyhow!("unknown unified MuScriptor variant")),
        }))?;
    let mut events = Vec::new();
    let mut tokens = tokenizer::TokenDecoder::new(100).with_default_program(
        condition
            .as_ref()
            .and_then(InstrumentCondition::single_program),
    );
    let chunks = samples.len().div_ceil(80000);
    crate::audio_progress::report(0, chunks)?;
    for chunk in 0..chunks {
        let mut input = vec![0f32; 80000];
        let part = &samples[chunk * 80000..((chunk + 1) * 80000).min(samples.len())];
        input[..part.len()].copy_from_slice(part);
        let outputs = conditioner.run(ort::inputs![
            "audio" => Tensor::from_array(([1usize, 80000], input))?,
            "instrument_ids" => Tensor::from_array(([1usize, instrument_ids.len()], instrument_ids.clone()))?,
            "dataset_ids" => Tensor::from_array(([1usize, 1], vec![-1i64]))?
        ])?;
        let (shape, prefix) = outputs["prefix"].try_extract_tensor::<f32>()?;
        let prefix_len = shape[1] as usize;
        let embeddings = prefix.to_vec();
        drop(outputs);
        tokens.start_chunk(
            chunk as f64 * 5.0,
            (chunk + 1 < chunks).then_some((chunk + 1) as f64 * 5.0),
            &mut events,
        );
        let prelude = if chunk > 0 {
            tokens.tie_prelude()
        } else {
            Vec::new()
        };
        let mut token = initial_token;
        let mut past_len = 0usize;
        let mut past_k = Vec::new();
        let mut past_v = Vec::new();
        let mut finished = false;
        for step in 0..2000 {
            let plen = if step == 0 { prefix_len } else { 0 };
            let prefix = if step == 0 {
                embeddings.clone()
            } else {
                Vec::new()
            };
            let outputs = decoder.run(ort::inputs![
                "tokens" => Tensor::from_array(([1usize, 1], vec![token]))?,
                "prefix" => Tensor::from_array(([1usize, plen, dim], prefix))?,
                "past_k" => Tensor::from_array(([layers, 1, heads, past_len, 64], past_k))?,
                "past_v" => Tensor::from_array(([layers, 1, heads, past_len, 64], past_v))?
            ])?;
            let (_, logits) = outputs["logits"].try_extract_tensor::<f32>()?;
            token = prelude
                .get(step)
                .copied()
                .unwrap_or_else(|| select_token(logits, condition.as_ref()));
            let (shape, keys) = outputs["present_k"].try_extract_tensor::<f32>()?;
            past_len = shape[3] as usize;
            past_k = keys.to_vec();
            past_v = outputs["present_v"].try_extract_tensor::<f32>()?.1.to_vec();
            if token == i64::from(tokenizer::EOS_ID) {
                finished = true;
                break;
            }
            tokens.push(token as u32, &mut events);
        }
        if !finished {
            return Err(anyhow!("model exceeded token limit in chunk {}", chunk + 1));
        }
        crate::audio_progress::report(chunk + 1, chunks)?;
    }
    tokens.finish(&mut events);
    tokens.resolve_instruments(&mut events)?;
    let duration = samples.len() as f64 / 16000.0;
    let mut notes = tokenizer::events_to_notes(&events);
    notes.retain(|note| note.onset < duration);
    for note in &mut notes {
        note.offset = note.offset.min(duration);
    }
    notes.retain(|note| note.offset > note.onset);
    if notes.is_empty() {
        return Err(anyhow!("MuScriptor found no notes in this audio"));
    }
    std::fs::write(PathBuf::from(&args[2]), midi::notes_to_midi_bytes(&notes))?;
    Ok(())
}
