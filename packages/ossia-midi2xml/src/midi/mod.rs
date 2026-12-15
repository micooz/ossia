//! Parse performance MIDI while retaining source channels and programs.

mod grid;
mod timing;
pub use grid::{midi_notation_grid, midi_notation_grid_with_meter, quantized_midi_grid};

use crate::PerformanceNote;
use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use ossia_types::{is_percussion_channel, AppError, DrumSound, NotationInstrument, PartSelection};
use std::collections::{BTreeMap, BTreeSet};

/// A MIDI sustain controller event in performance seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerformancePedal {
    pub seconds: f64,
    pub value: u8,
    pub channel: u8,
}

struct ActiveNote {
    start: u64,
    velocity: u8,
    program: Option<u8>,
    selected: bool,
}

/// Source information for one MIDI note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PerformanceSource {
    pub track: usize,
    pub channel: u8,
    /// Explicit program in effect at the note onset, if present.
    pub program: Option<u8>,
}

impl PerformanceSource {
    /// Score part identity. Tracks carrying strokes of the same kit share a
    /// staff. Implicit program zero and an explicit zero select the same sound.
    pub fn part_key(self) -> Self {
        Self {
            track: if is_percussion_channel(self.channel) {
                0
            } else {
                self.track
            },
            channel: self.channel,
            program: Some(self.program.unwrap_or(0)),
        }
    }

    /// Channel ten selects a kit independently of melodic program numbers.
    pub fn instrument(self) -> Result<NotationInstrument, AppError> {
        NotationInstrument::from_midi(self.channel, self.program)
    }
}

/// A performance with its original channel and program for each note.
#[derive(Debug)]
pub struct Performance {
    pub notes: Vec<PerformanceNote>,
    pub pedal: Vec<PerformancePedal>,
    /// Sustain events on channels without notes, which cannot be assigned to a part.
    pub unmapped_pedal: bool,
    pub instrument_explicit: bool,
    /// Source information in the same order as `notes`.
    pub note_sources: Vec<PerformanceSource>,
}

/// Key events in source MIDI ticks, with conflicting simultaneous events omitted.
#[derive(Debug, PartialEq, Eq)]
pub struct MidiKeySignatures {
    pub ticks_per_quarter: u64,
    /// Each event is `(tick, fifths, is_minor)`.
    pub events: Vec<(u64, i8, bool)>,
    pub has_conflicts: bool,
}

/// Read MIDI key signatures from all tracks.
pub fn midi_key_signatures(input: &[u8]) -> Result<MidiKeySignatures, AppError> {
    let midi = Smf::parse(input).map_err(|error| AppError::invalid(error.to_string()))?;
    let ppqn = match midi.header.timing {
        Timing::Metrical(value)
            if value.as_int() > 0 && midi.header.format != Format::Sequential =>
        {
            u64::from(value.as_int())
        }
        _ => {
            return Err(AppError::invalid(
                "MIDI keys require format 0 or 1 with metrical timing",
            ))
        }
    };
    let mut events = BTreeMap::<u64, Option<(i8, bool)>>::new();
    let mut conflict = false;
    for track in &midi.tracks {
        let mut tick = 0u64;
        for event in track {
            tick = tick
                .checked_add(u64::from(event.delta.as_int()))
                .ok_or_else(|| AppError::invalid("MIDI time overflow"))?;
            if let TrackEventKind::Meta(MetaMessage::KeySignature(fifths, minor)) = event.kind {
                if !(-7..=7).contains(&fifths) {
                    return Err(AppError::invalid("invalid MIDI key signature"));
                }
                events
                    .entry(tick)
                    .and_modify(|old| {
                        if *old != Some((fifths, minor)) {
                            *old = None;
                            conflict = true;
                        }
                    })
                    .or_insert(Some((fifths, minor)));
            }
        }
    }
    Ok(MidiKeySignatures {
        ticks_per_quarter: ppqn,
        events: events
            .into_iter()
            .filter_map(|(tick, value)| value.map(|(fifths, minor)| (tick, fifths, minor)))
            .collect(),
        has_conflicts: conflict,
    })
}

/// Identify unambiguously named upper and lower tracks.
pub fn midi_named_piano_hands(
    input: &[u8],
    performance: &Performance,
) -> Result<Option<[PerformanceSource; 2]>, AppError> {
    let midi = Smf::parse(input).map_err(|error| AppError::invalid(error.to_string()))?;
    let mut hands = [None, None];
    for (index, track) in midi.tracks.iter().enumerate() {
        let mut names = track.iter().filter_map(|event| match event.kind {
            TrackEventKind::Meta(MetaMessage::TrackName(name)) => std::str::from_utf8(name).ok(),
            _ => None,
        });
        let Some(name) = names.next() else { continue };
        let hand = if name.trim().eq_ignore_ascii_case("upper") {
            0
        } else if name.trim().eq_ignore_ascii_case("lower") {
            1
        } else {
            continue;
        };
        let mut parts = performance
            .note_sources
            .iter()
            .filter(|source| source.track == index && !is_percussion_channel(source.channel))
            .map(|source| source.part_key());
        let Some(part) = parts.next() else { continue };
        if names.next().is_some()
            || hands[hand].is_some()
            || part.instrument()? != NotationInstrument::Piano
            || parts.any(|other| other != part)
        {
            return Ok(None);
        }
        hands[hand] = Some(part);
    }
    Ok(match hands {
        [Some(upper), Some(lower)] => Some([upper, lower]),
        _ => None,
    })
}

/// Parse supported instruments from format 0 or 1 MIDI.
pub fn read_performance_midi(input: &[u8]) -> Result<Performance, AppError> {
    let (performance, losses) = read_selected_performance_midi(input, PartSelection::All)?;
    if !losses.is_empty() {
        return Err(AppError::unsupported(losses.join(". ")));
    }
    Ok(performance)
}

/// Read selected parts and report omissions for import confirmation. Timing
/// events always come from the complete file, including unselected tracks.
pub fn read_selected_performance_midi(
    input: &[u8],
    selection: PartSelection,
) -> Result<(Performance, Vec<String>), AppError> {
    selection.validate()?;
    let selection = selection.into_filter();
    let midi = Smf::parse(input).map_err(|error| AppError::invalid(error.to_string()))?;
    let ticks_per_quarter = match midi.header.timing {
        Timing::Metrical(value)
            if value.as_int() > 0 && midi.header.format != Format::Sequential =>
        {
            u64::from(value.as_int())
        }
        _ => {
            return Err(AppError::invalid(
                "instrument MIDI requires format 0 or 1 and ticks-per-quarter timing",
            ))
        }
    };
    let tempos = timing::tempos(&midi)?;
    let seconds = |tick: u64| {
        let mut current = 0u64;
        let mut tempo = 500_000u32;
        let mut elapsed = 0.0;
        for &(change, next) in &tempos {
            if change > tick {
                break;
            }
            elapsed += (change - current) as f64 * f64::from(tempo);
            current = change;
            tempo = next;
        }
        (elapsed + (tick - current) as f64 * f64::from(tempo))
            / (ticks_per_quarter as f64 * 1_000_000.0)
    };
    let mut programs = ossia_types::MidiPrograms::default();
    for (track_index, track) in midi.tracks.iter().enumerate() {
        let mut tick = 0u64;
        for (event_index, event) in track.iter().enumerate() {
            tick = tick
                .checked_add(u64::from(event.delta.as_int()))
                .ok_or_else(|| AppError::invalid("MIDI time overflow"))?;
            if let TrackEventKind::Midi {
                channel,
                message: MidiMessage::ProgramChange { program },
            } = event.kind
            {
                programs.insert(
                    track_index,
                    channel.as_int(),
                    tick,
                    event_index,
                    program.as_int(),
                );
            }
        }
    }
    let mut notes = Vec::new();
    let mut controls = Vec::new();
    let mut selected = BTreeSet::new();

    let mut unknown_drums = BTreeMap::<u8, usize>::new();
    let mut kits = BTreeSet::new();
    let mut ignored = 0usize;
    for (track_index, track) in midi.tracks.iter().enumerate() {
        let mut tick = 0u64;
        let mut active = BTreeMap::<(u8, u8), Vec<ActiveNote>>::new();
        for (event_index, event) in track.iter().enumerate() {
            tick = tick
                .checked_add(u64::from(event.delta.as_int()))
                .ok_or_else(|| AppError::invalid("MIDI time overflow"))?;
            let TrackEventKind::Midi { channel, message } = event.kind else {
                continue;
            };
            let channel = channel.as_int();
            match message {
                MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                    let program = programs.for_note(track_index, channel, tick, event_index);
                    let included = selection.includes(track_index, channel, program);
                    if included {
                        selected.insert(channel);
                    } else {
                        ignored += 1;
                    }
                    if is_percussion_channel(channel) {
                        if !included {
                            continue;
                        }
                        // One-shot drums can lack releases or use synthetic 10ms gates.
                        // Only their attacks define the rhythm.
                        if DrumSound::from_midi(key.as_int()).is_none() {
                            *unknown_drums.entry(key.as_int()).or_default() += 1;
                            continue;
                        }
                        if let Some(kit) = program.filter(|kit| *kit != 0) {
                            kits.insert(kit);
                        }
                        let start_seconds = seconds(tick);
                        notes.push((
                            PerformanceNote {
                                pitch: key.as_int(),
                                velocity: vel.as_int(),
                                start_seconds,
                                end_seconds: start_seconds + 0.01,
                            },
                            PerformanceSource {
                                track: track_index,
                                channel,
                                program,
                            },
                        ));
                        continue;
                    }
                    // Excluded attacks still own releases. Without them an
                    // overlapping key on a selected program could end early.
                    active
                        .entry((channel, key.as_int()))
                        .or_default()
                        .push(ActiveNote {
                            start: tick,
                            velocity: vel.as_int(),
                            program,
                            selected: included,
                        });
                }
                MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                    if let Some(open) = active.get_mut(&(channel, key.as_int())) {
                        if let Some(index) = open.iter().position(|note| note.start < tick) {
                            let ActiveNote {
                                start,
                                velocity,
                                program,
                                selected: included,
                            } = open.remove(index);
                            if !included {
                                continue;
                            }
                            notes.push((
                                PerformanceNote {
                                    pitch: key.as_int(),
                                    velocity,
                                    start_seconds: seconds(start),
                                    end_seconds: seconds(tick),
                                },
                                PerformanceSource {
                                    track: track_index,
                                    channel,
                                    program,
                                },
                            ));
                        }
                    }
                }
                MidiMessage::Controller { controller, value }
                    if !is_percussion_channel(channel) && controller.as_int() == 64 =>
                {
                    controls.push((track_index, channel, tick, value.as_int()));
                }
                _ => {}
            }
        }
        if active.values().flatten().any(|note| note.selected) {
            return Err(AppError::invalid("MIDI contains unterminated notes"));
        }
    }
    let mut losses = Vec::new();
    // Only read our fixed, numeric marker at the start of a transcription.
    if let Some(TrackEventKind::Meta(MetaMessage::Text(text))) = midi
        .tracks
        .first()
        .and_then(|track| track.first())
        .map(|event| event.kind)
    {
        if let Some(count) = std::str::from_utf8(text)
            .ok()
            .and_then(|value| value.strip_prefix(ossia_types::MUSCRIPTOR_OMITTED_NOTES))
            .and_then(|count| count.parse::<u32>().ok())
            .filter(|count| *count > 0)
        {
            losses.push(format!(
                "MuScriptor omitted {count} pitched notes without an identifiable instrument"
            ));
        }
    }
    if notes.is_empty() && ignored > 0 && unknown_drums.is_empty() {
        return Err(AppError::unsupported(
            "No MIDI notes match the requested part selection",
        ));
    }
    if ignored > 0 {
        losses.push(format!("Part selection excluded {ignored} MIDI attacks"));
    }
    if !kits.is_empty() {
        losses.push(format!(
            "Channel 10 kit programs {kits:?} were interpreted using the standard GM drum kit"
        ));
    }
    for (pitch, count) in unknown_drums {
        losses.push(format!(
            "Omitted {count} unmapped drum attacks on channel 10 (MIDI key {pitch})"
        ));
    }
    if notes.is_empty() {
        if !losses.is_empty() {
            return Err(AppError::unsupported(losses.join(". ")));
        }
        return Err(AppError::invalid("MIDI has no notes"));
    }
    let unmapped_pedal = selection == Default::default()
        && controls
            .iter()
            .any(|(_, channel, _, _)| !selected.contains(channel));
    let mut pedal: Vec<_> = controls
        .into_iter()
        .filter(|(_, channel, _, _)| selected.contains(channel))
        .map(|(_, channel, tick, value)| PerformancePedal {
            seconds: seconds(tick),
            value,
            channel,
        })
        .collect();
    pedal.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    notes.sort_by(|a, b| a.0.start_seconds.total_cmp(&b.0.start_seconds));
    let instrument_explicit = notes
        .iter()
        .all(|(_, source)| is_percussion_channel(source.channel) || source.program.is_some());
    let (notes, note_sources) = notes.into_iter().unzip();
    Ok((
        Performance {
            notes,
            pedal,
            unmapped_pedal,
            instrument_explicit,
            note_sources,
        },
        losses,
    ))
}

#[cfg(test)]
#[path = "../../tests/midi/mod.rs"]
mod tests;
