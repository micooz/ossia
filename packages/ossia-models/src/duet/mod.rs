//! DuET performance feature preparation and score inference.

mod features;
mod inference;
mod midi;
mod musicxml;
mod score;

pub use features::{duet_window, DuetNote, DuetPedal, DuetPerformance, DuetWindow};
pub use inference::{DuetPredictor, DuetRecord};
pub use midi::read_performance;
pub use musicxml::write_musicxml;
pub use score::{assemble_score, DuetBar, DuetScore, DuetScoreNote};

/// Run the isolated DuET worker with model directory, MIDI, XML and report paths.
pub fn run(args: &[std::ffi::OsString]) -> anyhow::Result<()> {
    use anyhow::{bail, Context};
    use std::path::Path;
    if args.len() != 4 {
        bail!("usage: duet MODEL_DIR INPUT.mid OUTPUT.musicxml REPORT.json");
    }
    let bytes = std::fs::read(Path::new(&args[1])).context("read DuET MIDI input")?;
    let performance = read_performance(&bytes)?;
    let records = DuetPredictor::load(Path::new(&args[0]))?.infer(&performance)?;
    let mut score = assemble_score(&records)?;
    let lead_in_ms = score.align_opening(&performance.notes)?;
    std::fs::write(Path::new(&args[2]), write_musicxml(&score)?).context("write DuET MusicXML")?;
    let report = serde_json::json!({
        "leadInMs": lead_in_ms,
        "tempos": score.playback_tempos(&performance.notes)?,
        "inputNotes": performance.notes.len(),
        "scoreNotes": score.notes.len(),
        "overlappingUnisons": score.has_overlapping_unisons(),
        "sustainEvents": performance.pedal.len(),
        "conflictingBars": score.conflicting_bars,
        "inheritedBars": score.inherited_bars,
    });
    std::fs::write(Path::new(&args[3]), serde_json::to_vec(&report)?)
        .context("write DuET report")?;
    Ok(())
}
