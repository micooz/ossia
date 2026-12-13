use crate::audio;
mod instrument;
mod medium_fp16;
mod mel;
mod midi;
mod small;
mod tokenizer;
mod unified;
use anyhow::{anyhow, Result};
use ort::{
    memory::{AllocationDevice, Allocator, AllocatorType, MemoryInfo, MemoryType},
    session::Session,
    value::Tensor,
};
use std::{path::PathBuf, time::Instant};

fn decoded_notes(
    mut td: tokenizer::TokenDecoder,
    mut events: Vec<tokenizer::NoteEvent>,
    duration: f64,
) -> Result<(Vec<tokenizer::Note>, usize)> {
    td.finish(&mut events);
    let omitted = td.resolve_instruments(&mut events)?;
    let mut notes = tokenizer::events_to_notes(&events);
    notes.retain(|note| note.onset < duration);
    for note in &mut notes {
        note.offset = note.offset.min(duration);
    }
    notes.retain(|note| note.offset > note.onset);
    if notes.is_empty() {
        return Err(anyhow!("MuScriptor found no notes in this audio"));
    }
    Ok((notes, omitted))
}

fn spectrogram(samples: &[f32]) -> Vec<f32> {
    const N: usize = 2048;
    const M: usize = 512;
    let hz_to_mel = |hz: f32| 2595.0 * (1.0 + hz / 700.0).log10();
    let mel_to_hz = |mel: f32| 700.0 * (10f32.powf(mel / 2595.0) - 1.0);
    let mx = hz_to_mel(8000.0);
    let points: Vec<f32> = (0..M + 2)
        .map(|i| mel_to_hz(mx * i as f32 / (M + 1) as f32))
        .collect();
    let mut fb = vec![0.; (N / 2 + 1) * M];
    for f in 0..=N / 2 {
        let hz = 8000.0 * f as f32 / (N / 2) as f32;
        for m in 0..M {
            let down = (hz - points[m]) / (points[m + 1] - points[m]);
            let up = (points[m + 2] - hz) / (points[m + 2] - points[m + 1]);
            fb[f * M + m] = down.min(up).max(0.0);
        }
    }
    let win = (0..N)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / N as f32).cos())
        .collect();
    let mel = mel::MelSpectrogram::new(N, 160, M, win, fb);
    let (mut v, frames) = mel.compute(samples);
    assert_eq!(frames, 501);
    for x in &mut v {
        *x = (*x + 1e-6).ln();
    }
    v
}
/// Run the CPU transcription worker with model directory, input WAV and output MIDI paths.
pub fn run(args: &[std::ffi::OsString]) -> Result<()> {
    if (args.len() == 4 || args.len() == 5) && args[0] == "unified-small-fp32" {
        return unified::run(&args[1..], "unified-small-fp32");
    }
    if (args.len() == 4 || args.len() == 5)
        && (args[0] == "unified-medium-fp16" || args[0] == "unified-medium-fp8")
    {
        return unified::run(&args[1..], &args[0].to_string_lossy());
    }
    if (args.len() == 4 || args.len() == 5) && args[0] == "small-fp32" {
        return small::run(&args[1..]);
    }
    if (args.len() == 4 || args.len() == 5) && args[0] == "medium-fp16" {
        return medium_fp16::run(&args[1..]);
    }
    let started = Instant::now();
    if !(3..=4).contains(&args.len()) {
        return Err(anyhow!(
            "usage: audio worker muscriptor MODEL_DIRECTORY INPUT.wav OUTPUT.mid"
        ));
    }
    let condition = instrument::InstrumentCondition::parse(args.get(3))?;
    let instrument_ids = condition
        .as_ref()
        .map_or_else(|| vec![-1], |c| c.groups.clone());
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
        .commit_from_file(model.join("conditioner.onnx"))?;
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
            .and_then(instrument::InstrumentCondition::single_program),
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
        let mel = Tensor::from_array(([1usize, 501, 512], spectrogram(&s)))?;
        let instrument =
            Tensor::from_array(([1usize, instrument_ids.len()], instrument_ids.clone()))?;
        let dataset = Tensor::from_array(([1usize, 1], vec![-1i64]))?;
        let out = conditioner.run(
            ort::inputs!["log_mel"=>mel,"instrument_ids"=>instrument,"dataset_ids"=>dataset],
        )?;
        let (shape, prefix) = out["condition_embeddings"].try_extract_tensor::<f32>()?;
        let prefix_len = shape[1] as usize;
        let cond = prefix.to_vec();
        drop(out);
        let cache_len = 2504usize;
        let mut binding = decoder.create_binding()?;
        for layer in 0..24 {
            for kind in ["key", "value"] {
                let mut cache = Tensor::<f32>::new(&alloc, [1usize, 16, cache_len, 64])?;
                cache.try_extract_tensor_mut::<f32>()?.1.fill(0.0);
                binding.bind_input(format!("past_{kind}.{layer}"), &cache)?;
                binding.bind_output(format!("present_{kind}.{layer}"), &mut cache)?;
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
            let positions = Tensor::from_array((
                [1usize, plen + 1],
                (past as i64..total as i64).collect::<Vec<_>>(),
            ))?;
            let seqlens = Tensor::from_array(([1usize], vec![(total - 1) as i32]))?;
            let total_tensor = Tensor::from_array((Vec::<usize>::new(), vec![total as i32]))?;
            binding.bind_input("input_ids", &input)?;
            binding.bind_input("condition_embeddings", &embeddings)?;
            binding.bind_input("position_ids", &positions)?;
            binding.bind_input("seqlens_k", &seqlens)?;
            binding.bind_input("total_sequence_length", &total_tensor)?;
            let outputs = decoder.run_binding(&binding)?;
            let (_, logits) = outputs["logits"].try_extract_tensor::<f32>()?;
            let width = 1395usize;
            let last = &logits[logits.len() - width..];
            token = prelude
                .get(step)
                .copied()
                .unwrap_or_else(|| instrument::select_token(last, condition.as_ref()));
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
    let (notes, omitted) = decoded_notes(td, events, samples.len() as f64 / 16_000.0)?;
    std::fs::write(output_path, midi::notes_to_midi_bytes(&notes, omitted))?;
    println!(
        "notes={} total_sec={:.2}",
        notes.len(),
        started.elapsed().as_secs_f32()
    );
    Ok(())
}
