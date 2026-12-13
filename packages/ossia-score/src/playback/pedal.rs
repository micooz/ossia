use super::matching::Attack;
use super::timing::seconds_at;
use crate::MidiFile;
use std::collections::HashMap;

pub(super) fn apply(notes: &mut [Attack], midi: &MidiFile, ppqn: u64) {
    if midi.sustain.is_empty() {
        return;
    }
    let mut pedals = vec![Vec::new(); 16];
    for event in &midi.sustain {
        pedals[usize::from(event.channel)].push((seconds_at(event.time, ppqn, midi), event.down));
    }
    let mut onsets: HashMap<(u8, u8), Vec<f64>> = HashMap::new();
    for (note, _, _, channel) in notes.iter() {
        onsets
            .entry((*channel, note.pitch))
            .or_default()
            .push(note.start_seconds);
    }
    for times in onsets.values_mut() {
        times.sort_by(f64::total_cmp);
    }
    let end = seconds_at(midi.end_tick, ppqn, midi).max(
        notes
            .iter()
            .map(|(note, ..)| note.start_seconds + note.duration_seconds)
            .fold(0.0, f64::max),
    );
    for (note, _, _, channel) in notes.iter_mut() {
        if note.unpitched.is_some() {
            continue;
        }
        let release = note.start_seconds + note.duration_seconds;
        let events = &pedals[usize::from(*channel)];
        let index = events.partition_point(|(time, _)| *time <= release);
        if !events[..index].last().is_some_and(|(_, down)| *down) {
            continue;
        }
        let pedal_up = events[index..]
            .iter()
            .find(|(_, down)| !down)
            .map_or(end, |(time, _)| *time);
        let starts = &onsets[&(*channel, note.pitch)];
        let next = starts.partition_point(|start| *start <= note.start_seconds || *start < release);
        let next_attack = starts.get(next).copied().unwrap_or(f64::INFINITY);
        note.duration_seconds = pedal_up.min(next_attack).max(release) - note.start_seconds;
    }
}

#[cfg(test)]
#[path = "../../tests/playback/pedal.rs"]
mod tests;
