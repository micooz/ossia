use crate::{diagnostics, failure, io_error, process, AppError, ErrorCode, RunContext, Scratch};
use ossia_midi2xml::{
    decode_pulses, infer_meter_grid, NotationGrid, PerformanceNote, TimeSignature,
};
use ossia_types::BeatThisOutput;
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

const ACTIVATION_LIMIT: u64 = 256 * 1024 * 1024;

pub(super) fn model_paths(model_dir: &Path) -> Result<[PathBuf; 2], AppError> {
    let model_paths = [
        model_dir.join(ossia_types::BEAT_THIS_LOGMEL_FILE),
        model_dir.join(ossia_types::BEAT_THIS_MODEL_FILE),
    ];
    if model_paths.iter().any(|path| !path.is_file()) {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Beat This! model files are missing; download them in audio transcription settings",
        ));
    }
    Ok(model_paths)
}

pub(super) fn run(
    model_paths: &[PathBuf; 2],
    wav: Vec<u8>,
    scratch: &Scratch,
    context: &RunContext,
) -> Result<BeatThisOutput, AppError> {
    fs::write(scratch.path().join("recording.wav"), wav).map_err(io_error)?;
    let model_paths: Vec<_> = model_paths
        .iter()
        .map(|path| {
            path.to_str()
                .ok_or_else(|| AppError::invalid("Beat This! model directory must be a UTF-8 path"))
        })
        .collect::<Result<_, _>>()?;
    let executable = std::env::current_exe().map_err(io_error)?;
    context.report_progress("beat-detection", None);
    let output = process::run(
        &executable,
        &[],
        &[
            "__audio_worker",
            "beat-this",
            model_paths[0],
            model_paths[1],
            "recording.wav",
            "beats.json",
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
                format!(
                    "Beat This! beat detection failed: {}",
                    diagnostics::redact(
                        &detail.chars().take(512).collect::<String>(),
                        scratch.path(),
                        &executable
                    )
                )
            })
            .unwrap_or_else(|| "Beat This! beat detection failed".into());
        return Err(failure("beat-detection", &message));
    }
    let bytes = read_output(scratch, "beats.json", ACTIVATION_LIMIT)?;
    let output = decode_output(&bytes)?;
    context.check()?;
    Ok(output)
}

fn decode_output(bytes: &[u8]) -> Result<BeatThisOutput, AppError> {
    let output: ossia_types::BeatThisOutput = serde_json::from_slice(bytes)
        .map_err(|_| failure("beat-detection-output", "invalid Beat This! output"))?;
    if output.activations.frames < 2
        || output.activations.views.len() != ossia_types::BEAT_THIS_SCALES.len()
        || output
            .activations
            .views
            .iter()
            .any(|v| v.len() != output.activations.frames)
    {
        return Err(failure(
            "beat-detection-output",
            "invalid Beat This! activation dimensions",
        ));
    }
    Ok(output)
}

pub(super) fn infer_grid(
    output: &BeatThisOutput,
    notes: &[PerformanceNote],
) -> Result<(NotationGrid, Vec<TimeSignature>, u64), AppError> {
    let candidates = decode_pulses(
        &output.beats,
        &output.downbeats,
        &output.activations.views,
        notes,
    )?;
    let meter = infer_meter_grid(&candidates, notes, &output.activations.views)?;
    let pickup_ticks = (meter.pickup_quarters * 480.0).round_ties_even() as u64;
    let first = meter
        .signatures
        .first()
        .ok_or_else(|| AppError::invalid("missing initial meter"))?;
    let full_ticks = u64::from(first.numerator) * 1920 / u64::from(first.denominator);
    let pickup_ticks = if pickup_ticks >= full_ticks {
        0
    } else {
        pickup_ticks
    };
    Ok((meter.grid, meter.signatures, pickup_ticks))
}

fn read_output(scratch: &Scratch, name: &str, limit: u64) -> Result<Vec<u8>, AppError> {
    let path = scratch.path().join(name);
    let invalid_output = || {
        failure(
            "beat-detection-output",
            "beat detector produced missing or oversized output",
        )
    };
    let meta = fs::symlink_metadata(&path).map_err(|_| invalid_output())?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > limit {
        return Err(invalid_output());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path)
        .map_err(io_error)?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.is_empty() || bytes.len() as u64 > limit {
        return Err(invalid_output());
    }
    Ok(bytes)
}

#[cfg(test)]
#[path = "../../tests/ossia_notation/beat_this.rs"]
mod tests;
