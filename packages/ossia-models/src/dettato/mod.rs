//! Offline Dettato inference. See LICENSE.upstream and NOTICE for attribution.
mod cluster;
mod drums;
mod groups;
mod maps;
mod output;
mod repair;
mod tuning;
use anyhow::{anyhow, ensure, Context, Result};
use ort::{session::Session, value::Tensor};
use serde::Deserialize;
use std::path::Path;

fn fp(x: f32) -> f32 {
    half::f16::from_f32(x).to_f32()
}
fn round4(x: f32) -> f32 {
    (x * 10000.).round_ties_even() / 10000.
}
#[derive(Clone, Copy, Debug)]
struct Note {
    on: f32,
    off: f32,
    key: i32,
    slot: usize,
    conf: f32,
}

fn values<'a>(
    out: &'a ort::session::SessionOutputs<'_>,
    name: &str,
    dims: &[usize],
) -> Result<&'a [f32]> {
    let (shape, x) = out
        .get(name)
        .with_context(|| format!("missing Dettato output {name}"))?
        .try_extract_tensor::<f32>()?;
    ensure!(
        shape.iter().copied().eq(dims.iter().map(|&n| n as i64)) && x.iter().all(|v| v.is_finite()),
        "invalid Dettato output {name}"
    );
    Ok(x)
}

/// Run the local audio worker using a verified model directory and WAV input.
pub fn run(args: &[std::ffi::OsString]) -> Result<()> {
    let [dir, wav, midi] = args else {
        anyhow::bail!("usage: dettato MODEL_DIRECTORY INPUT.wav OUTPUT.mid")
    };
    let dir = Path::new(dir);
    crate::audio_progress::report(0, 100)?;
    let (rate, audio) = crate::audio::read_mono(Path::new(wav))?;
    ensure!(
        audio.iter().any(|s| *s != 0.),
        "Dettato found no notes in this audio"
    );
    let x = tuning::resample(&audio, rate as f64 / 16000.);
    ensure!(
        !x.is_empty() && x.iter().all(|v| v.is_finite()),
        "invalid Dettato input audio"
    );
    let (_, ratio) = tuning::tune(&x);
    let env = ort::init()
        .with_execution_providers([ort::ep::CPU::default().build()])
        .build()?;
    let session = |name: &str| -> Result<Session> {
        Ok(Session::builder(&env)?
            .with_auto_device(ort::session::builder::AutoDevicePolicy::PreferCPU)
            .map_err(|e| anyhow!("{e}"))?
            .with_intra_threads(4)
            .map_err(|e| anyhow!("{e}"))?
            .with_memory_pattern(false)
            .map_err(|e| anyhow!("{e}"))?
            .commit_from_file(dir.join(format!("{name}.onnx")))?)
    };
    let head = output::load(dir)?;
    let y = tuning::resample(&x, ratio);
    ensure!(y.iter().all(|v| v.is_finite()), "invalid retuned audio");
    let (mut notes, features) = maps::run(
        &y,
        &mut session("transcriber-taps")?,
        &mut session("evidence")?,
    )?;
    crate::audio_progress::report(80, 100)?;
    let wins = features.run(&y, &notes, &mut session("grouper")?)?;
    drop(y);
    crate::audio_progress::report(90, 100)?;
    let hits = if rate >= 40000 && audio.len() >= rate as usize / 10 {
        let wav = tuning::resample(&audio, rate as f64 / 44100.);
        drums::run(&mut session("drums")?, &wav, &x)?
    } else {
        drums::Hits::default()
    };
    for n in &mut notes {
        n.off = n.off.min(x.len() as f32 / 16000. / ratio as f32);
    }
    head.write(Path::new(midi), &notes, &hits, ratio, &wins)?;
    crate::audio_progress::report(100, 100)
}
