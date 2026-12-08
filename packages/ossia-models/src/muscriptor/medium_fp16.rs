//! Inference for the happytunesai medium FP16 ONNX export.
use super::{audio, midi, tokenizer};
use anyhow::{anyhow, Result};
use half::f16;
use ort::{
    memory::{AllocationDevice, Allocator, AllocatorType, MemoryInfo, MemoryType},
    session::Session,
    value::Tensor,
};
use std::{ffi::OsString, path::PathBuf, time::Instant};

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let started = Instant::now();
    if !(3..=4).contains(&args.len()) {
        return Err(anyhow!(
            "usage: audio worker muscriptor MODEL_DIRECTORY INPUT.wav OUTPUT.mid"
        ));
    }
    let condition = super::instrument::InstrumentCondition::parse(args.get(3))?;
    let mut cond_rows = vec![1];
    cond_rows.extend(
        condition
            .as_ref()
            .map_or_else(|| vec![6], |c| c.groups.iter().map(|id| id + 7).collect()),
    );
    let model = PathBuf::from(&args[0]);
    let output_path = PathBuf::from(&args[2]);
    let samples = audio::read_wav(&PathBuf::from(&args[1]))?;
    let env = ort::init()
        .with_execution_providers([ort::ep::CPU::default().build()])
        .build()?;
    let mut conditioner = Session::builder(&env)?
        .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(4)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(model.join("frontend.onnx"))?;
    let mut decoder = Session::builder(&env)?
        .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(4)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(model.join("decoder.onnx"))?;
    let alloc = Allocator::default();
    let cpu = MemoryInfo::new(
        AllocationDevice::CPU,
        0,
        AllocatorType::Device,
        MemoryType::CPUOutput,
    )?;
    let mut events = Vec::new();
    let mut td = tokenizer::TokenDecoder::new(100).with_default_program(
        condition
            .as_ref()
            .and_then(super::instrument::InstrumentCondition::single_program),
    );
    let chunks = samples.len().div_ceil(80000);
    crate::audio_progress::report(0, chunks)?;
    println!(
        "samples={} chunks={} init_sec={:.2}",
        samples.len(),
        chunks,
        started.elapsed().as_secs_f32()
    );
    for chunk in 0..chunks {
        let t = Instant::now();
        let mut s = vec![0f32; 80000];
        let part = &samples[chunk * 80000..((chunk + 1) * 80000).min(samples.len())];
        s[..part.len()].copy_from_slice(part);
        let audio = Tensor::from_array(([1usize, 80000], s))?;
        let rows = Tensor::from_array(([1usize, cond_rows.len()], cond_rows.clone()))?;
        let out = conditioner.run(ort::inputs!["audio" => audio, "cond_rows" => rows])?;
        let (shape, prefix) = out["prefix"].try_extract_tensor::<f32>()?;
        let prefix_len = shape[1] as usize;
        let cond = prefix.to_vec();
        drop(out);
        let cache_len = 2504usize;
        let mut binding = decoder.create_binding()?;
        for layer in 0..24 {
            for kind in ["key", "value"] {
                let mut cache = Tensor::<f16>::new(&alloc, [1usize, 16, cache_len, 64])?;
                cache.try_extract_tensor_mut::<f16>()?.1.fill(f16::ZERO);
                binding.bind_input(format!("past_{kind}_{layer}"), &cache)?;
                binding.bind_output(format!("present_{kind}_{layer}"), &mut cache)?;
            }
        }
        binding.bind_output_to_device("logits", &cpu)?;
        td.start_chunk(
            chunk as f64 * 5.,
            if chunk + 1 < chunks {
                Some((chunk + 1) as f64 * 5.)
            } else {
                None
            },
            &mut events,
        );
        let prelude = if chunk > 0 {
            td.tie_prelude()
        } else {
            Vec::new()
        };
        let mut token = 1395i64;
        let mut generated = 0;
        let mut finished = false;
        for step in 0..2000usize {
            let (prefix, past) = if step == 0 {
                (cond.clone(), 0)
            } else {
                (vec![], prefix_len + step)
            };
            let plen = if step == 0 { prefix_len } else { 0 };
            let total = past + plen + 1;
            if total > cache_len {
                return Err(anyhow!("cache full"));
            }
            let input = Tensor::from_array(([1usize, 1], vec![token]))?;
            let embeddings = Tensor::from_array(([1usize, plen, 1024], prefix))?;
            let seqlens = Tensor::from_array(([1usize], vec![(total - 1) as i32]))?;
            let total_tensor = Tensor::from_array((Vec::<usize>::new(), vec![total as i32]))?;
            binding.bind_input("input_ids", &input)?;
            binding.bind_input("prefix", &embeddings)?;
            binding.bind_input("seqlens_k", &seqlens)?;
            binding.bind_input("total_sequence_length", &total_tensor)?;
            let outputs = decoder.run_binding(&binding)?;
            let (_, logits) = outputs["logits"].try_extract_tensor::<f32>()?;
            let width = 1393usize;
            let last = &logits[logits.len() - width..];
            token = prelude
                .get(step)
                .copied()
                .unwrap_or_else(|| super::instrument::select_token(last, condition.as_ref()));
            generated += 1;
            if token == i64::from(tokenizer::EOS_ID) {
                finished = true;
                break;
            }
            td.push(token as u32, &mut events);
        }
        if !finished {
            return Err(anyhow!("model exceeded token limit in chunk {}", chunk + 1));
        }
        crate::audio_progress::report(chunk + 1, chunks)?;
        println!(
            "chunk={} tokens={} elapsed={:.2}s",
            chunk + 1,
            generated,
            t.elapsed().as_secs_f32()
        );
    }
    td.finish(&mut events);
    td.resolve_instruments(&mut events)?;
    let duration = samples.len() as f64 / 16_000.0;
    let mut notes = tokenizer::events_to_notes(&events);
    notes.retain(|note| note.onset < duration);
    for note in &mut notes {
        note.offset = note.offset.min(duration);
    }
    notes.retain(|note| note.offset > note.onset);
    if notes.is_empty() {
        return Err(anyhow!("MuScriptor found no notes in this audio"));
    }
    std::fs::write(output_path, midi::notes_to_midi_bytes(&notes))?;
    println!(
        "notes={} total_sec={:.2}",
        notes.len(),
        started.elapsed().as_secs_f32()
    );
    Ok(())
}
