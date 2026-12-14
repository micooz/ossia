//! Supervise the isolated DuET MIDI-to-score worker.
use crate::{failure, io_error, process, AppError, ErrorCode, RunContext, Scratch};
use serde::Deserialize;
use std::{fs, io::Read};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkerReport {
    lead_in_ms: u32,
    tempos: Vec<(u64, u32)>,
    input_notes: usize,
    score_notes: usize,
    overlapping_unisons: bool,
    sustain_events: usize,
    conflicting_bars: usize,
    inherited_bars: usize,
}

pub(crate) struct Notation {
    pub lead_in_ms: u32,
    pub xml: Vec<u8>,
    pub tempos: Vec<(u64, f64)>,
    pub losses: Vec<String>,
}

fn read_output(scratch: &Scratch, name: &str, limit: u64) -> Result<Vec<u8>, AppError> {
    let path = scratch.path().join(name);
    let invalid = || failure("duet-output", "DuET produced missing or oversized output");
    let metadata = fs::symlink_metadata(&path).map_err(|_| invalid())?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > limit {
        return Err(invalid());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    fs::File::open(path)
        .map_err(io_error)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.is_empty() || bytes.len() as u64 > limit {
        return Err(invalid());
    }
    Ok(bytes)
}

pub(crate) fn convert(
    midi: &[u8],
    scratch: &Scratch,
    context: &RunContext,
) -> Result<Notation, AppError> {
    let model = context.duet_model_dir.as_ref().ok_or_else(|| {
        AppError::new(
            ErrorCode::RuntimeUnavailable,
            "DuET must be enabled and downloaded before use",
        )
    })?;
    let model = model
        .to_str()
        .ok_or_else(|| AppError::invalid("DuET model directory must be UTF-8"))?;
    fs::write(scratch.path().join("duet-input.mid"), midi).map_err(io_error)?;
    let executable = std::env::current_exe().map_err(io_error)?;
    context.report_progress("duet-notation", None);
    let output = process::run(
        &executable,
        &[],
        &[
            "__audio_worker",
            "duet",
            model,
            "duet-input.mid",
            "duet-output.musicxml",
            "duet-report.json",
        ],
        scratch,
        None,
        context,
    )?;
    if !output.success {
        let detail = output
            .log
            .lines()
            .rev()
            .find_map(|line| line.strip_prefix("Audio worker: "));
        let message = detail
            .map(|detail| {
                crate::diagnostics::redact(
                    &detail.chars().take(512).collect::<String>(),
                    scratch.path(),
                    &executable,
                )
            })
            .unwrap_or_else(|| "DuET inference failed".to_owned());
        return Err(failure("duet-inference", &message));
    }
    let report: WorkerReport =
        serde_json::from_slice(&read_output(scratch, "duet-report.json", 8 * 1024 * 1024)?)
            .map_err(|_| failure("duet-output", "DuET produced an invalid report"))?;
    if report.input_notes == 0 || report.input_notes != report.score_notes {
        return Err(failure(
            "duet-output",
            "DuET did not retain every input note",
        ));
    }
    if report.tempos.len() > report.input_notes
        || report.tempos.first().is_some_and(|t| t.0 != 0)
        || report.tempos.windows(2).any(|pair| pair[0].0 >= pair[1].0)
        || report
            .tempos
            .iter()
            .any(|&(_, bpm)| !(4..=60_000_000).contains(&bpm))
    {
        return Err(failure(
            "duet-output",
            "DuET produced invalid playback tempos",
        ));
    }
    let mut losses = vec![
        "DuET inferred the score rhythm, meter, voice and staff assignments from the performance MIDI".to_owned(),
        "Playback tempos are estimated from the performance and may differ from the original MIDI".to_owned(),
        "MIDI note velocities are not retained in the score".to_owned(),
    ];
    if report.sustain_events > 0 {
        losses.push(
            "DuET uses MIDI sustain for inference but does not retain pedal events in the score"
                .to_owned(),
        );
    }
    if report.overlapping_unisons {
        losses.push(
            "Overlapping notes of the same pitch may be combined or shortened during playback"
                .to_owned(),
        );
    }
    if report.conflicting_bars > 0 {
        losses.push(format!(
            "DuET selected between conflicting meter or key predictions in {} bars",
            report.conflicting_bars
        ));
    }
    if report.inherited_bars > 0 {
        losses.push(format!(
            "DuET inferred {} empty bars from neighboring meter",
            report.inherited_bars
        ));
    }
    Ok(Notation {
        lead_in_ms: report.lead_in_ms,
        tempos: report
            .tempos
            .into_iter()
            .map(|(tick, bpm)| (tick, f64::from(bpm)))
            .collect(),
        xml: read_output(scratch, "duet-output.musicxml", 128 * 1024 * 1024)?,
        losses,
    })
}
