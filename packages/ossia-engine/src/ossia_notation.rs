mod beat_this;
mod grid;
mod pedal;
mod source;
mod synthesis;
pub use synthesis::synthesize;

pub(crate) use source::{set_instruments_and_pedal, set_playback_tempos};

use crate::{AppError, ErrorCode, MidiBeatSource, RunContext, Scratch};
use ossia_midi2xml::{
    midi_key_signatures, midi_named_piano_hands, quantize_drums, quantize_notes,
    quantize_piano_performance, read_selected_performance_midi, simplify_melody_gaps,
    write_musicxml_parts_with_keys, NotationInstrument, NotationPart, QuantizedNote,
};
use std::{collections::BTreeMap, path::Path};

const PEDAL_TICKS_PER_QUARTER: u64 = 480_000;

pub(crate) struct Notation {
    pub xml: Vec<u8>,
    pub models_used: Vec<String>,
    pub losses: Vec<String>,
    pub instruments: Vec<NotationInstrument>,
    pub pedal: Vec<PedalPart>,
    pub tempos: Vec<(u64, f64)>,
    pub lead_in_ms: u32,
}

struct WrittenPart {
    instrument: NotationInstrument,
    notes: Vec<QuantizedNote>,
    staves: Option<Vec<u8>>,
    pedal: PedalPart,
}

pub(crate) struct PedalPart {
    events: Vec<(u64, bool)>,
    staves: [bool; 2],
}

pub(crate) fn convert(
    midi: &[u8],
    recording: Option<&[u8]>,
    sample_root: Option<&Path>,
    scratch: &Scratch,
    context: &RunContext,
) -> Result<Notation, AppError> {
    let options = context.midi_notation.as_ref();
    let selection = options
        .and_then(|value| value.part_selection.as_ref())
        .cloned()
        .unwrap_or_default();
    let filtered = selection != ossia_types::PartSelection::All;
    let (performance, mut losses) = read_selected_performance_midi(midi, selection)?;
    let midi_keys = midi_key_signatures(midi)?;
    let hands = midi_named_piano_hands(midi, &performance)?;
    let beat_source = options
        .and_then(|value| value.beat_source)
        .unwrap_or_default();
    let mut by_part = BTreeMap::new();
    for (note, source) in performance.notes.iter().zip(&performance.note_sources) {
        by_part
            .entry(source.part_key())
            .or_insert_with(Vec::new)
            .push(*note);
    }
    let mut missing_samples = std::collections::BTreeSet::new();
    if let Some(root) = sample_root {
        for (source, notes) in &by_part {
            if let Some(bank) = source.instrument()?.sample().filter(|bank| bank.is_keyed()) {
                missing_samples.extend(notes.iter().map(|note| (bank.catalog_key(), note.pitch)));
            }
        }
        missing_samples = crate::audio::missing_keys(root, context, missing_samples)?;
        for (bank, key) in &missing_samples {
            losses.push(format!("{bank} has no sample for MIDI key {key}. Notation and MIDI retain the key, but it cannot be played or rendered to WAV"));
        }
    }
    let fixed_meter = options
        .and_then(|value| value.time_signature)
        .map(|s| (s.numerator, s.denominator));
    let authored = if beat_source == MidiBeatSource::Auto
        && recording.is_none()
        && context.beat_this_model_dir.is_some()
    {
        ossia_midi2xml::quantized_midi_grid(midi, fixed_meter, &performance.notes)
    } else {
        None
    };
    // Automatic beat detection needs a complete mix. Original recordings
    // are independent of sample availability. Honor explicit model requests.
    let mut unavailable = false;
    if recording.is_none()
        && authored.is_none()
        && beat_source != MidiBeatSource::Midi
        && context.beat_this_model_dir.is_some()
    {
        let mut required = std::collections::BTreeSet::new();
        for source in by_part.keys() {
            if let Some(bank) = source.instrument()?.sample() {
                required.insert(bank.catalog_key());
            }
        }
        if let Some(error) = crate::audio::unavailable(context, &required) {
            if beat_source == MidiBeatSource::BeatThis {
                return Err(error);
            }
            losses.push(format!(
                "Cannot synthesize audio for beat detection. {}",
                error.message
            ));
            unavailable = true;
        }
    }
    let model_dir = match beat_source {
        MidiBeatSource::Auto if unavailable || authored.is_some() => None,
        MidiBeatSource::Midi => None,
        MidiBeatSource::Auto if recording.is_none() && !missing_samples.is_empty() => None,
        _ => context.beat_this_model_dir.as_deref(),
    };
    if beat_source == MidiBeatSource::BeatThis && model_dir.is_none() {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Beat This! must be enabled and downloaded for the selected beat source",
        ));
    }
    let model_paths = model_dir.map(beat_this::model_paths).transpose()?;
    let span = performance
        .notes
        .iter()
        .map(|note| note.end_seconds)
        .fold(0.0, f64::max)
        - performance
            .notes
            .iter()
            .map(|note| note.start_seconds)
            .fold(f64::INFINITY, f64::min);
    let skip_short = model_dir.is_some()
        && beat_source == MidiBeatSource::Auto
        && recording.is_none()
        && span < 1.0;
    let mut using_midi_grid = model_dir.is_none() || skip_short;
    let mut short_grid_fallback = skip_short;
    let mut models_used = Vec::new();
    let midi_grid = || ossia_midi2xml::midi_notation_grid_with_meter(midi, fixed_meter);
    let prefer_midi = authored.is_some();
    let (grid, signatures, pickup_ticks) = if let Some((grid, signatures)) = authored {
        (grid, signatures, 0)
    } else if let Some(paths) = model_paths.filter(|_| !skip_short) {
        let wav = match recording {
            Some(wav) => wav.to_vec(),
            None => synthesize(&performance, midi, sample_root, context)?,
        };
        let output = beat_this::run(&paths, wav, scratch, context)?;
        models_used.push("beat-this".into());
        // Only grid inference failures may fall back to MIDI for short clips.
        match beat_this::infer_grid(&output, &performance.notes) {
            Ok(result) => result,
            Err(_) if beat_source == MidiBeatSource::Auto && recording.is_none() && span <= 4.0 => {
                let (grid, signatures) = midi_grid()?;
                using_midi_grid = true;
                short_grid_fallback = true;
                (grid, signatures, 0)
            }
            Err(error) => return Err(error),
        }
    } else {
        let (grid, signatures) = midi_grid()?;
        (grid, signatures, 0)
    };
    let first_attack = performance
        .notes
        .iter()
        .map(|note| note.start_seconds)
        .fold(f64::INFINITY, f64::min);
    let (grid, mut signatures, pickup_ticks) =
        grid::apply_options(grid, signatures, pickup_ticks, options, first_attack)?;
    context.report_progress("ossia-notation", None);
    let mut written = BTreeMap::new();
    let mut inferred_durations = 0;
    let mut piano_releases = 0;
    let mut staccato_notes = 0;
    let mut collisions = 0;
    let mut clamped_onsets = 0;
    let mut truncated = 0;
    let mut pedal_losses = pedal::PedalLosses::default();
    for (source, notes) in by_part {
        let instrument = source.instrument()?;
        let hand = hands
            .and_then(|pair| pair.iter().position(|key| *key == source))
            .map(|index| index as u8);
        let channel_pedal: Vec<_> = performance
            .pedal
            .iter()
            .copied()
            .filter(|e| e.channel == source.channel)
            .collect();
        let quantized = if instrument == NotationInstrument::Drums {
            let part = quantize_drums(&grid, &notes, &signatures, pickup_ticks)?;
            losses.extend(drum_report(&notes, part.collisions, recording.is_some()));
            part
        } else if instrument == NotationInstrument::Piano && !using_midi_grid && recording.is_none()
        {
            let (part, changes) = quantize_piano_performance(
                &grid,
                &notes,
                &channel_pedal,
                hand,
                &signatures,
                pickup_ticks,
            )?;
            piano_releases += changes;
            staccato_notes += part.notes.iter().filter(|n| n.staccato).count();
            part
        } else {
            let mut part = quantize_notes(&grid, &notes)?;
            if instrument != NotationInstrument::Piano {
                inferred_durations += simplify_melody_gaps(&mut part.notes);
            }
            part
        };
        if instrument != NotationInstrument::Drums {
            collisions += quantized.collisions;
        }
        clamped_onsets += quantized.clamped_onsets;
        truncated += quantized.truncated;
        let pedal = pedal_losses.quantize(&grid, &channel_pedal)?;
        let staves = if instrument == NotationInstrument::Piano {
            [
                quantized.notes.iter().any(|note| note.staff_index() == 0),
                quantized.notes.iter().any(|note| note.staff_index() == 1),
            ]
        } else {
            [true, false]
        };
        written.insert(
            source,
            WrittenPart {
                instrument,
                notes: quantized.notes,
                staves: None,
                pedal: PedalPart {
                    events: pedal,
                    staves,
                },
            },
        );
    }
    if let Some([upper, lower]) = hands {
        // Same-channel hands share a pedal stream. Different streams must
        // remain independent unless they are identical or one is empty.
        let a = &written[&upper].pedal.events;
        let b = &written[&lower].pedal.events;
        if a.is_empty() || b.is_empty() || a == b {
            let lower_part = written.remove(&lower).unwrap();
            let upper_part = written.get_mut(&upper).unwrap();
            let mut staves = vec![0; upper_part.notes.len()];
            upper_part.notes.extend(lower_part.notes);
            staves.resize(upper_part.notes.len(), 1);
            upper_part.staves = Some(staves);
            if upper_part.pedal.events.is_empty() {
                upper_part.pedal.events = lower_part.pedal.events;
            }
            upper_part.pedal.staves = [true, true];
        }
    }
    let (lead_in_ms, mut tempos) =
        if using_midi_grid || options.is_some_and(|value| value.start_offset_ms.is_some()) {
            (0, grid.tempos())
        } else {
            let playback = grid.inferred_playback()?;
            (playback.lead_in_ms, playback.tempos)
        };
    let score_end = written
        .values()
        .flat_map(|part| &part.notes)
        .map(|note| note.end_tick)
        .max()
        .unwrap_or(0);
    // A selected part may finish before the final tempo or meter change.
    if filtered {
        signatures.retain(|s| s.tick < score_end);
        tempos.retain(|t| t.0 < score_end);
    }
    let (keys, omitted_key) = grid::midi_keys(
        &midi_keys.events,
        midi_keys.ticks_per_quarter,
        &signatures,
        pickup_ticks,
        score_end,
        using_midi_grid,
        options
            .and_then(|value| value.start_offset_ms)
            .is_some_and(|offset| offset != 0),
    );
    let parts: Vec<_> = written
        .values()
        .map(|part| NotationPart {
            notes: &part.notes,
            instrument: part.instrument,
            staves: part.staves.as_deref(),
        })
        .collect();
    let xml = write_musicxml_parts_with_keys(
        &parts,
        &signatures,
        pickup_ticks,
        context.notation_title.as_deref(),
        &tempos[..1],
        &keys,
    )?
    .into_bytes();
    let (instruments, pedal_parts): (Vec<_>, Vec<_>) = written
        .into_values()
        .map(|part| (part.instrument, part.pedal))
        .unzip();
    losses.push("Automatic notation quantized the original MIDI timing".into());
    losses.push("MIDI note velocities are not retained in the score".into());
    if midi_keys.has_conflicts || omitted_key {
        losses.push("Some MIDI key signatures conflict or cannot be mapped to bar boundaries; those key signatures were not retained".into());
    }
    if inferred_durations > 0 {
        losses.push(format!("Ossia inferred written durations for {inferred_durations} melody notes across short gaps; score playback does not retain their original note-off timing"));
    }
    if piano_releases > 0 {
        losses.push(format!(
            "Ossia adjusted {piano_releases} piano note endings based on the spacing and length of nearby key presses. Playback may differ from the original articulation"
        ));
    }
    if staccato_notes > 0 {
        losses.push(format!("Ossia inferred staccato on {staccato_notes} piano notes from short key presses and relative velocity. Check the articulation against the performance"));
    }
    if !using_midi_grid && options.is_none_or(|value| value.start_offset_ms.is_none()) {
        losses.push("The opening bar and pickup are inferred. Earlier complete rests cannot be recovered reliably from a single performance".into());
    }
    if !performance.instrument_explicit {
        losses.push("MIDI has no explicit instrument program for some notes; the default piano program was used".into());
    }
    let missing_banks = instruments
        .iter()
        .filter(|instrument| instrument.sample().is_none())
        .map(|instrument| instrument.midi_instrument())
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    if !missing_banks.is_empty() {
        losses.push(format!(
            "Ossia playback has no matching sample bank for {} and uses piano samples",
            missing_banks.into_iter().collect::<Vec<_>>().join(", ")
        ));
        if !using_midi_grid && recording.is_none() {
            losses.push("Beat detection used synthesized piano audio for instruments without a matching sample bank".into());
        }
    }
    if instruments.contains(&NotationInstrument::Piccolo) {
        losses.push("MIDI piccolo may represent MuScriptor's entire flutes family; piccolo is written at sounding pitch without an octave-transposing clef".into());
    }
    if using_midi_grid {
        if prefer_midi {
            losses.push("Automatic beat selection kept the MIDI tempo grid because note attacks align with its subdivisions".into());
        } else if beat_source == MidiBeatSource::Midi && fixed_meter.is_some() {
            losses.push("Notation uses the selected MIDI tempo (default 120 BPM when missing) and the supplied time signature; they may not match the performance".into());
        } else if beat_source == MidiBeatSource::Midi {
            losses.push("Notation uses the selected MIDI tempo and time signatures (default 120 BPM and 4/4 when missing), which may not match the performance".into());
        } else if fixed_meter.is_some() {
            losses.push("Beat detection unavailable; notation uses MIDI tempo (default 120 BPM when missing) and the supplied time signature, which may not match the performance".into());
        } else {
            losses.push("Beat detection unavailable; notation uses MIDI tempo and time signatures (default 120 BPM and 4/4 when missing), which may not match the performance".into());
        }
    }
    if fixed_meter.is_some() {
        losses.push("A fixed time signature was supplied; input or inferred time signature changes are not retained".into());
    }
    if options
        .is_some_and(|value| value.start_offset_ms.is_some() && value.pickup_sixteenths.is_none())
    {
        losses.push(
            "The supplied score start uses a complete first measure unless a pickup is specified"
                .into(),
        );
    }
    if short_grid_fallback {
        losses.push("Beat detection could not infer a grid from this short input; MIDI tempo and time signatures were used instead".into());
    }
    pedal_losses.report(performance.unmapped_pedal, &mut losses);
    if !using_midi_grid && !performance.pedal.is_empty() {
        losses.push(
            "MIDI sustain pedal timing follows the inferred beat grid and rounded playback tempos"
                .into(),
        );
    }
    if collisions > 0 {
        losses.push(format!(
            "Automatic notation dropped {} same-pitch attacks that collided on the timing grid",
            collisions
        ));
    }
    if clamped_onsets > 0 {
        losses.push(format!(
            "Automatic notation moved {} attacks before the grid to its start",
            clamped_onsets
        ));
    }
    if truncated > 0 {
        losses.push(format!("Automatic notation shortened {truncated} overlapping same-pitch notes before a repeated attack"));
    }
    Ok(Notation {
        xml,
        models_used,
        losses,
        instruments,
        pedal: pedal_parts,
        tempos,
        lead_in_ms,
    })
}

fn drum_report(
    notes: &[ossia_midi2xml::PerformanceNote],
    collisions: usize,
    from_audio: bool,
) -> Vec<String> {
    let mut counts = BTreeMap::new();
    for note in notes {
        *counts.entry(note.pitch).or_insert(0usize) += 1;
    }
    let summary = counts
        .into_iter()
        .map(|(pitch, count)| {
            let drum = ossia_types::DrumSound::from_midi(pitch).unwrap();
            format!("{} ({pitch}) × {count}", drum.name())
        })
        .collect::<Vec<_>>()
        .join(", ");
    let mut report = vec![format!("Channel 10 drum attacks: {summary}. Hand and foot voices and written durations were inferred from onsets, not MIDI releases")];
    if from_audio {
        report.push("Transcribed drum velocities are synthetic. Verify drum identities and timing against the recording".into());
    } else if notes.iter().any(|note| note.velocity != notes[0].velocity) {
        report.push("Strong velocity contrasts may be interpreted as accents or snare ghost notes. Check the inferred articulations".into());
    }
    if collisions > 0 {
        report.push(format!(
            "Dropped {collisions} duplicate drum attacks on the same kit piece and grid position"
        ));
    }
    if notes.len() < 4 {
        report.push(
            "Very few drum attacks were detected. Check the drum part for missing hits".into(),
        );
    }
    report
}

#[cfg(test)]
#[path = "../tests/ossia_notation.rs"]
mod tests;
