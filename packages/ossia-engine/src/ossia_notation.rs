use crate::{
    audio, diagnostics, failure, io_error, process, AppError, ContentHash, ErrorCode, PlaybackNote,
    RunContext, SampleInstrument, ScorePlayback, Scratch,
};
use ossia_midi_notation::{
    decode_pulses, infer_meter_grid, quantize_notes, read_performance_midi, simplify_melody_gaps,
    write_musicxml_with_metadata, NotationInstrument, Performance,
};
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
};

const ACTIVATION_LIMIT: u64 = 256 * 1024 * 1024;

pub(crate) struct Notation {
    pub xml: Vec<u8>,
    pub losses: Vec<String>,
    pub instrument: NotationInstrument,
    pub tempos: Vec<(u64, f64)>,
}

pub(crate) fn convert(
    midi: &[u8],
    recording: Option<&[u8]>,
    sample_root: Option<&Path>,
    scratch: &Scratch,
    context: &RunContext,
) -> Result<Notation, AppError> {
    let performance = read_performance_midi(midi)?;
    let using_midi_grid = context.beat_this_model_dir.is_none();
    let (grid, signatures, pickup_ticks) = if let Some(model_dir) =
        context.beat_this_model_dir.as_deref()
    {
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
        let wav = match recording {
            Some(wav) => wav.to_vec(),
            None => synthesize(&performance, midi, sample_root, context)?,
        };
        fs::write(scratch.path().join("recording.wav"), wav).map_err(io_error)?;
        let model_paths: Vec<_> = model_paths
            .iter()
            .map(|path| {
                path.to_str().ok_or_else(|| {
                    AppError::invalid("Beat This! model directory must be a UTF-8 path")
                })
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
        let output: ossia_types::BeatThisOutput = serde_json::from_slice(&bytes)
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
        context.check()?;
        let candidates = decode_pulses(
            &output.beats,
            &output.downbeats,
            &output.activations.views,
            &performance.notes,
        )?;
        let meter = infer_meter_grid(&candidates, &performance.notes, &output.activations.views)?;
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
        (meter.grid, meter.signatures, pickup_ticks)
    } else {
        let (grid, signatures) = ossia_midi_notation::midi_notation_grid(midi)?;
        (grid, signatures, 0)
    };
    context.report_progress("ossia-notation", None);
    let mut quantized = quantize_notes(&grid, &performance.notes)?;
    let inferred_durations = if performance.instrument != NotationInstrument::Piano {
        simplify_melody_gaps(&mut quantized.notes)
    } else {
        0
    };
    let tempos = grid.tempos();
    let xml = write_musicxml_with_metadata(
        &quantized.notes,
        &signatures,
        pickup_ticks,
        performance.instrument,
        context.notation_title.as_deref(),
        &tempos[..1],
    )?
    .into_bytes();
    let mut losses = vec![
        "Automatic notation quantized the original MIDI timing".into(),
        "MIDI note velocities are not retained in the score".into(),
    ];
    if inferred_durations > 0 {
        losses.push(format!("Ossia inferred written durations for {inferred_durations} melody notes across short gaps; score playback does not retain their original note-off timing"));
    }
    if !using_midi_grid {
        losses.push("The opening bar and pickup are inferred; leading silence or earlier complete rests cannot be recovered reliably from a single performance".into());
    }
    if !performance.instrument_explicit {
        losses.push("MIDI has no explicit instrument program for some notes; the default piano program was used".into());
    }
    if matches!(
        performance.instrument,
        NotationInstrument::Flute | NotationInstrument::Cello
    ) {
        losses.push(
            "Ossia playback has no matching sample bank for this instrument and uses piano samples"
                .into(),
        );
    }
    if !using_midi_grid
        && recording.is_none()
        && performance.instrument != ossia_midi_notation::NotationInstrument::Piano
    {
        losses.push(
            "Beat detection used synthesized piano audio as a proxy for the source instrument"
                .into(),
        );
    }
    if using_midi_grid {
        losses.push("Beat detection unavailable; notation uses MIDI tempo and time signatures (default 120 BPM and 4/4 when missing), which may not match the performance".into());
    }
    if !performance.pedal.is_empty() {
        losses.push("MIDI sustain pedal events are not retained in the score".into());
    }
    if quantized.collisions > 0 {
        losses.push(format!(
            "Automatic notation dropped {} same-pitch attacks that collided on the timing grid",
            quantized.collisions
        ));
    }
    if quantized.clamped_onsets > 0 {
        losses.push(format!(
            "Automatic notation moved {} attacks before the grid to its start",
            quantized.clamped_onsets
        ));
    }
    Ok(Notation {
        xml,
        losses,
        instrument: performance.instrument,
        tempos,
    })
}

pub(crate) fn set_playback_tempos(
    mut source: String,
    tempos: &[(u64, f64)],
) -> Result<String, AppError> {
    use std::fmt::Write;
    let clef = source
        .find("\\clef")
        .ok_or_else(|| AppError::unsupported("converted notation is missing its clef"))?;
    source.insert_str(
        clef,
        &format!("\\tempo 4 = {} ", (tempos[0].1.round() as u64).max(1)),
    );
    let score = source
        .rfind("\\score")
        .ok_or_else(|| AppError::unsupported("converted notation is missing its score"))?;
    let relative = source[score..]
        .find("<<")
        .ok_or_else(|| AppError::unsupported("converted notation is missing its score contents"))?;
    let at = score + relative + 2;
    let mut voice = String::from("\n    \\new Devnull {\n");
    for (index, &(tick, bpm)) in tempos.iter().enumerate() {
        let bpm = bpm.round() as u64;
        if bpm == 0 {
            return Err(AppError::invalid("notation tempo is too small"));
        }
        if index > 0 {
            writeln!(
                voice,
                "      \\once \\omit Score.MetronomeMark \\tempo 4 = {bpm}"
            )
            .unwrap();
        }
        if let Some((next, _)) = tempos.get(index + 1) {
            write!(voice, "      s1*{}/1920\n", next - tick).unwrap();
        } else {
            voice.push_str("      s1*1/1920\n");
        }
    }
    voice.push_str("    }\n");
    let mut result = source;
    result.insert_str(at, &voice);
    Ok(result)
}

pub(crate) fn set_melody_instrument(
    source: String,
    instrument: NotationInstrument,
) -> Result<String, AppError> {
    let name = match instrument {
        NotationInstrument::Piano => return Ok(source),
        NotationInstrument::Violin => "violin",
        NotationInstrument::Cello => "cello",
        NotationInstrument::Flute => "flute",
    };
    if !source.contains("\\clef") {
        return Err(AppError::unsupported(
            "converted melody is missing its clef",
        ));
    }
    Ok(source.replacen(
        "\\clef",
        &format!("\\set Staff.midiInstrument = \"{name}\" \\clef"),
        1,
    ))
}

fn synthesize(
    performance: &Performance,
    midi: &[u8],
    samples: Option<&Path>,
    context: &RunContext,
) -> Result<Vec<u8>, AppError> {
    let samples = samples.ok_or_else(|| {
        AppError::invalid("automatic MIDI notation requires the Ossia piano samples")
    })?;
    let duration_seconds = performance
        .notes
        .iter()
        .map(|note| note.end_seconds)
        .fold(0.0, f64::max);
    if duration_seconds > 20.0 * 60.0 {
        return Err(AppError::invalid(
            "automatic notation supports at most 20 minutes of audio",
        ));
    }
    let notes = performance
        .notes
        .iter()
        .map(|note| PlaybackNote {
            pitch: note.pitch,
            start_seconds: note.start_seconds,
            duration_seconds: note.end_seconds - note.start_seconds,
            part_id: "piano".into(),
            instrument: SampleInstrument::Piano,
            ornament_anchor: None,
        })
        .collect();
    let hash = ContentHash::of(midi);
    let playback = ScorePlayback {
        render_key: hash.clone(),
        source_hash: hash,
        duration_seconds,
        parts: Vec::new(),
        notes,
        groups: Vec::new(),
        systems: Vec::new(),
    };
    let gains: Vec<_> = performance
        .notes
        .iter()
        .map(|note| f32::from(note.velocity) / 127.0)
        .collect();
    audio::render_wav_with_gains(&playback, samples, context, Some(&gains))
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
#[path = "../tests/ossia_notation.rs"]
mod tests;
