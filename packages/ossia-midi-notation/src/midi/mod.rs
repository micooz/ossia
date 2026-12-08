//! Parse performance MIDI while retaining source channels and programs.

mod grid;
mod timing;
pub use grid::{midi_notation_grid, midi_notation_grid_with_meter};

use crate::PerformanceNote;
use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use ossia_types::AppError;
use std::collections::{BTreeMap, BTreeSet};

/// A MIDI sustain controller event in performance seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerformancePedal {
    pub seconds: f64,
    pub value: u8,
    pub channel: u8,
}

/// Instruments supported by the notation writer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotationInstrument {
    Piano,
    Violin,
    Cello,
    Flute,
    Piccolo,
    /// General MIDI guitar program, in the range 24–31.
    Guitar(u8),
}

impl NotationInstrument {
    /// Resolve a supported General MIDI program to its notation instrument.
    pub fn from_program(program: u8) -> Result<Self, AppError> {
        match program {
            0 => Ok(Self::Piano),
            40 => Ok(Self::Violin),
            42 => Ok(Self::Cello),
            72 => Ok(Self::Piccolo),
            73 => Ok(Self::Flute),
            24..=31 => Ok(Self::Guitar(program)),
            _ => Err(AppError::unsupported(
                "Ossia notation supports acoustic piano, guitar, violin, cello, flute and piccolo",
            )),
        }
    }
}

/// Source information for one MIDI note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PerformanceSource {
    pub track: usize,
    pub channel: u8,
    /// Explicit program in effect at the note onset, if present.
    pub program: Option<u8>,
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
) -> Result<Option<[u8; 2]>, AppError> {
    let midi = Smf::parse(input).map_err(|error| AppError::invalid(error.to_string()))?;
    let mut channels = [None, None];
    for (index, track) in midi.tracks.iter().enumerate() {
        let names: Vec<_> = track
            .iter()
            .filter_map(|event| match event.kind {
                TrackEventKind::Meta(MetaMessage::TrackName(name)) => {
                    std::str::from_utf8(name).ok()
                }
                _ => None,
            })
            .collect();
        let sources: Vec<_> = performance
            .note_sources
            .iter()
            .filter(|source| source.track == index)
            .collect();
        if sources.is_empty() {
            continue;
        }
        let hand = if names.len() == 1 && names[0].trim().eq_ignore_ascii_case("upper") {
            0
        } else if names.len() == 1 && names[0].trim().eq_ignore_ascii_case("lower") {
            1
        } else {
            return Ok(None);
        };
        let channel = sources[0].channel;
        if channels[hand].is_some()
            || sources
                .iter()
                .any(|s| s.channel != channel || s.program.unwrap_or(0) != 0)
        {
            return Ok(None);
        }
        channels[hand] = Some(channel);
    }
    match channels {
        [Some(upper), Some(lower)] if upper != lower => Ok(Some([upper, lower])),
        _ => Ok(None),
    }
}

/// Parse supported instruments from format 0 or 1 MIDI.
pub fn read_performance_midi(input: &[u8]) -> Result<Performance, AppError> {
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
    let mut program_changes = [const { Vec::new() }; 16];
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
                program_changes[channel.as_int() as usize].push((
                    tick,
                    track_index,
                    event_index,
                    program.as_int(),
                ));
            }
        }
    }
    for changes in &mut program_changes {
        changes.sort_unstable();
    }
    let mut notes = Vec::new();
    let mut controls = Vec::new();
    let mut selected = BTreeSet::new();
    let mut channel_instruments = BTreeMap::new();
    let mut instrument_explicit = true;
    for (track_index, track) in midi.tracks.iter().enumerate() {
        let mut tick = 0u64;
        let mut active = BTreeMap::<(u8, u8), Vec<(u64, u8, Option<u8>)>>::new();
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
                    let changes = &program_changes[channel as usize];
                    let index = changes.partition_point(|&(t, track, event, _)| {
                        (t, track, event) <= (tick, track_index, event_index)
                    });
                    let program = index.checked_sub(1).map(|i| changes[i].3);
                    instrument_explicit &= program.is_some();
                    if channel == 9 {
                        return Err(AppError::unsupported(
                            "percussion notation is not supported",
                        ));
                    }
                    let instrument = NotationInstrument::from_program(program.unwrap_or(0))?;
                    if channel_instruments
                        .insert(channel, instrument)
                        .is_some_and(|previous| previous != instrument)
                    {
                        return Err(AppError::unsupported(
                            "instrument changes on a MIDI channel are not supported",
                        ));
                    }
                    selected.insert(channel);
                    active.entry((channel, key.as_int())).or_default().push((
                        tick,
                        vel.as_int(),
                        program,
                    ));
                }
                MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                    if let Some(open) = active.get_mut(&(channel, key.as_int())) {
                        if let Some(index) = open.iter().position(|(start, _, _)| *start < tick) {
                            let (start, velocity, program) = open.remove(index);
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
                MidiMessage::Controller { controller, value } if controller.as_int() == 64 => {
                    controls.push((track_index, channel, tick, value.as_int()));
                }
                _ => {}
            }
        }
        if active.values().any(|notes| !notes.is_empty()) {
            return Err(AppError::invalid("MIDI contains unterminated notes"));
        }
    }
    if selected.is_empty() {
        return Err(AppError::invalid("MIDI has no notes"));
    }
    let unmapped_pedal = controls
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
    let (notes, note_sources) = notes.into_iter().unzip();
    Ok(Performance {
        notes,
        pedal,
        unmapped_pedal,
        instrument_explicit,
        note_sources,
    })
}

#[cfg(test)]
#[path = "../../tests/midi/mod.rs"]
mod tests;
