//! Parse performance MIDI in the order expected by DuET.

use super::{DuetNote, DuetPedal, DuetPerformance};
use anyhow::{bail, Context, Result};
use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use std::collections::{BTreeMap, VecDeque};

/// Parse a synchronous MIDI file and retain note-on order and sustain events.
pub fn read_performance(bytes: &[u8]) -> Result<DuetPerformance> {
    let file = Smf::parse(bytes).context("invalid MIDI")?;
    let ppq = match file.header.timing {
        Timing::Metrical(ppq) if ppq.as_int() > 0 && file.header.format != Format::Sequential => {
            f64::from(ppq.as_int())
        }
        _ => bail!("DuET requires synchronous metrical MIDI"),
    };
    let mut events = Vec::new();
    for (track, items) in file.tracks.iter().enumerate() {
        let mut tick = 0u64;
        for (order, event) in items.iter().enumerate() {
            tick = tick
                .checked_add(u64::from(event.delta.as_int()))
                .context("MIDI time overflow")?;
            events.push((tick, track, order, event.kind));
        }
    }
    events.sort_by_key(|e| (e.0, e.1, e.2));
    let mut tempo = 500_000u32;
    let mut prev = 0u64;
    let mut seconds = 0.0;
    let mut tempo_events = BTreeMap::new();
    let mut notes: Vec<(DuetNote, bool)> = Vec::new();
    let mut active: BTreeMap<(usize, u8, u8), VecDeque<usize>> = BTreeMap::new();
    let mut pedal = Vec::new();
    let mut programs = [0u8; 16];
    for (tick, track, _, event) in events {
        seconds += (tick - prev) as f64 * f64::from(tempo) / (ppq * 1_000_000.0);
        prev = tick;
        match event {
            TrackEventKind::Meta(MetaMessage::Tempo(value)) => {
                let value = value.as_int();
                if value == 0
                    || tempo_events
                        .insert(tick, value)
                        .is_some_and(|old| old != value)
                {
                    bail!("invalid or conflicting MIDI tempo");
                }
                tempo = value;
            }
            TrackEventKind::Midi { channel, message } => {
                let channel = channel.as_int();
                match message {
                    MidiMessage::ProgramChange { program } => {
                        programs[usize::from(channel)] = program.as_int();
                    }
                    MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                        if channel == 9 || programs[usize::from(channel)] > 7 {
                            bail!("DuET supports piano performance MIDI only");
                        }
                        let key = key.as_int();
                        let id = notes.len();
                        notes.push((
                            DuetNote {
                                pitch: key,
                                velocity: vel.as_int(),
                                start_seconds: seconds,
                                end_seconds: seconds,
                            },
                            false,
                        ));
                        active
                            .entry((track, channel, key))
                            .or_default()
                            .push_back(id);
                    }
                    MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                        let id = active
                            .entry((track, channel, key.as_int()))
                            .or_default()
                            .pop_front()
                            .context("MIDI contains an unmatched note-off")?;
                        if seconds <= notes[id].0.start_seconds {
                            bail!("MIDI contains a nonpositive note duration");
                        }
                        notes[id].0.end_seconds = seconds;
                        notes[id].1 = true;
                    }
                    MidiMessage::Controller { controller, value } if controller.as_int() == 64 => {
                        pedal.push(DuetPedal {
                            seconds,
                            value: value.as_int(),
                            channel,
                        })
                    }
                    MidiMessage::Controller { controller, .. }
                        if matches!(controller.as_int(), 120 | 123)
                            && active
                                .iter()
                                .any(|((_, c, _), v)| *c == channel && !v.is_empty()) =>
                    {
                        bail!("MIDI all-notes-off with active notes is ambiguous")
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if notes.iter().any(|(_, valid)| !valid) {
        bail!("MIDI contains unterminated notes");
    }
    let notes: Vec<_> = notes
        .into_iter()
        .filter_map(|(note, valid)| valid.then_some(note))
        .collect();
    if notes.is_empty() {
        bail!("MIDI contains no valid notes");
    }
    Ok(DuetPerformance { notes, pedal })
}

#[cfg(test)]
#[path = "../../tests/duet/midi.rs"]
mod tests;
