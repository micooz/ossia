//! Replay retained Beat This! activations without access to the reference annotations.
use anyhow::{ensure, Context, Result};
use ossia_midi_notation::{
    decode_pulses, infer_meter_grid, quantize_piano_performance, read_performance_midi,
    write_musicxml_with_pickup, NotationInstrument, PulseTrack,
};
use ossia_types::BeatThisOutput;
use serde_json::json;
use std::{env, fs};

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let written = args.len() == 3 && args[2] == "--musicxml";
    ensure!(
        args.len() == 2 || written,
        "usage: meter_probe INPUT.mid BEATS.json [--musicxml]"
    );
    let performance = read_performance_midi(&fs::read(&args[0])?)?;
    let notes = performance.notes;
    let raw: BeatThisOutput = serde_json::from_slice(&fs::read(&args[1])?)?;
    let views = &raw.activations.views;
    ensure!(
        views.iter().all(|v| v.len() == raw.activations.frames),
        "inconsistent activation dimensions"
    );
    let last_attack = notes.last().context("no performance notes")?.start_seconds;
    let candidates = decode_pulses(&raw.beats, &raw.downbeats, views, &notes)?;
    let meter = infer_meter_grid(&candidates, &notes, views)?;
    let pickup = (meter.pickup_quarters * 480.0).round_ties_even() as u64;
    if written {
        let first = &performance.note_sources[0];
        ensure!(
            performance
                .note_sources
                .iter()
                .all(|s| s.channel == first.channel && s.program.unwrap_or(0) == 0),
            "written score probe requires single-channel piano"
        );
        let (quantized, _) = quantize_piano_performance(
            &meter.grid,
            &notes,
            &performance.pedal,
            None,
            &meter.signatures,
            pickup,
        )?;
        let xml = write_musicxml_with_pickup(
            &quantized.notes,
            &meter.signatures,
            pickup,
            NotationInstrument::Piano,
        )?;
        print!("{xml}");
        return Ok(());
    }
    let signatures: Vec<_> = meter
        .signatures
        .iter()
        .map(|s| (s.tick, s.numerator, s.denominator))
        .collect();
    let track = |t: &PulseTrack| json!({"beats": t.beats, "downbeats": t.downbeats});
    // Locate score zero on the unrounded performance clock, even for a pickup.
    let tempos = meter.grid.tempos();
    // Move into the first tempo segment if the pickup starts before zero.
    let mut time = 0.0;
    while meter.grid.position(time)? > 0.0 {
        time = 2.0 * time - 1.0;
    }
    let start = time - meter.grid.position(time)? * 60.0 / tempos[0].1;
    println!(
        "{}",
        json!({
            "raw": {"beats": raw.beats, "downbeats": raw.downbeats},
            "adaptive": track(&candidates.adaptive),
            "meter": track(&candidates.meter),
            "guarded": track(&candidates.guarded),
            "start_seconds": start,
            "last_attack_seconds": last_attack,
            "pickup_ticks": pickup,
            "signatures": signatures,
            "tempos": tempos,
        })
    );
    Ok(())
}
