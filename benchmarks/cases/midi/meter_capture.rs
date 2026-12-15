//! Capture the same model input as MIDI import without rendering a score.
use anyhow::{ensure, Result};
use ossia_engine::{render_beat_input, RunContext};
use ossia_midi_notation::read_performance_midi;
use std::{env, fs, path::PathBuf, time::Duration};

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [input, samples, model, output] = args.as_slice() else {
        anyhow::bail!("usage: meter_capture INPUT.mid AUDIO_ROOT MODEL_DIR OUTPUT.json");
    };
    ensure!(!output.exists(), "output already exists");
    let bytes = fs::read(input)?;
    let performance = read_performance_midi(&bytes)?;
    let context = RunContext::new(Duration::from_secs(300));
    let wav = render_beat_input(&performance, &bytes, Some(samples), &context)?;
    let dir = tempfile::tempdir_in(output.parent().unwrap())?;
    let recording = dir.path().join("input.wav");
    let peaks = dir.path().join("beats.json");
    fs::write(&recording, wav)?;
    ossia_models::beat_this::run(&[
        model.join(ossia_types::BEAT_THIS_LOGMEL_FILE).into(),
        model.join(ossia_types::BEAT_THIS_MODEL_FILE).into(),
        recording.into(),
        peaks.clone().into(),
    ])?;
    fs::hard_link(peaks, output)?;
    Ok(())
}
