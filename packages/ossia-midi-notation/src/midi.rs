//! Parse piano performance MIDI while preserving key velocities and pedal values.

use crate::PerformanceNote;
use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use ossia_types::AppError;
use std::collections::{BTreeMap, BTreeSet};

/// A MIDI sustain controller event in performance seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerformancePedal {
    pub seconds: f64,
    pub value: u8,
}

/// A single acoustic piano performance.
#[derive(Debug)]
pub struct PianoPerformance {
    pub notes: Vec<PerformanceNote>,
    pub pedal: Vec<PerformancePedal>,
}

/// Parse a format 0 or 1 MIDI file containing acoustic grand piano tracks.
pub fn read_piano_midi(input: &[u8]) -> Result<PianoPerformance, AppError> {
    let midi = Smf::parse(input).map_err(|error| AppError::invalid(error.to_string()))?;
    let ticks_per_quarter = match midi.header.timing {
        Timing::Metrical(value)
            if value.as_int() > 0 && midi.header.format != Format::Sequential =>
        {
            u64::from(value.as_int())
        }
        _ => {
            return Err(AppError::invalid(
                "piano MIDI requires format 0 or 1 and ticks-per-quarter timing",
            ))
        }
    };
    let mut tempos = vec![(0u64, 500_000u32)];
    if let Some(track) = midi.tracks.first() {
        let mut tick = 0u64;
        for event in track {
            tick = tick
                .checked_add(u64::from(event.delta.as_int()))
                .ok_or_else(|| AppError::invalid("MIDI time overflow"))?;
            if let TrackEventKind::Meta(MetaMessage::Tempo(value)) = event.kind {
                if value.as_int() == 0 {
                    return Err(AppError::invalid("invalid MIDI tempo"));
                }
                tempos.push((tick, value.as_int()));
            }
        }
    }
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
    let mut notes = Vec::new();
    let mut controls = Vec::new();
    let mut selected = BTreeSet::new();
    for (track_index, track) in midi.tracks.iter().enumerate() {
        let mut tick = 0u64;
        let mut programs = [0u8; 16];
        let mut active = BTreeMap::<(u8, u8), Vec<(u64, u8)>>::new();
        for event in track {
            tick = tick
                .checked_add(u64::from(event.delta.as_int()))
                .ok_or_else(|| AppError::invalid("MIDI time overflow"))?;
            let TrackEventKind::Midi { channel, message } = event.kind else {
                continue;
            };
            let channel = channel.as_int();
            match message {
                MidiMessage::ProgramChange { program } => {
                    programs[channel as usize] = program.as_int()
                }
                MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                    if channel == 9 || programs[channel as usize] != 0 {
                        return Err(AppError::unsupported(
                            "automatic notation requires one acoustic grand piano",
                        ));
                    }
                    selected.insert(channel);
                    active
                        .entry((channel, key.as_int()))
                        .or_default()
                        .push((tick, vel.as_int()));
                }
                MidiMessage::NoteOff { key, .. } | MidiMessage::NoteOn { key, .. } => {
                    if let Some(open) = active.get_mut(&(channel, key.as_int())) {
                        let mut retained = Vec::new();
                        for &(start, velocity) in open.iter() {
                            if start == tick {
                                retained.push((start, velocity));
                                continue;
                            }
                            notes.push(PerformanceNote {
                                pitch: key.as_int(),
                                velocity,
                                start_seconds: seconds(start),
                                end_seconds: seconds(tick),
                            });
                        }
                        *open = retained;
                    }
                }
                MidiMessage::Controller { controller, value } if controller.as_int() == 64 => {
                    controls.push((track_index, channel, tick, value.as_int()));
                }
                _ => {}
            }
        }
        if active.values().any(|notes| !notes.is_empty()) {
            return Err(AppError::invalid("piano MIDI contains unterminated notes"));
        }
    }
    if selected.is_empty() {
        return Err(AppError::invalid("piano MIDI has no notes"));
    }
    let mut pedal: Vec<_> = controls
        .into_iter()
        .filter(|(_, channel, _, _)| selected.contains(channel))
        .map(|(_, _, tick, value)| PerformancePedal {
            seconds: seconds(tick),
            value,
        })
        .collect();
    pedal.sort_by(|a, b| a.seconds.total_cmp(&b.seconds).then(a.value.cmp(&b.value)));
    pedal.dedup();
    notes.sort_by(|a, b| a.start_seconds.total_cmp(&b.start_seconds));
    Ok(PianoPerformance { notes, pedal })
}

#[cfg(test)]
#[path = "../tests/midi.rs"]
mod tests;
