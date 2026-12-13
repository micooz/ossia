use crate::{invalid, Result};
use ossia_score::{MidiDivision, MidiTempo};
use serde::Deserialize;
use serde_json::{json, Value};

/// A page of performed notes from a local Standard MIDI File.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MidiNotesArgs {
    pub path: String,
    pub offset: Option<usize>,
    pub limit: Option<usize>,
}

pub fn inspect(bytes: &[u8], args: &MidiNotesArgs) -> Result<Value> {
    let midi = ossia_score::parse_midi(bytes)?;
    if midi.format == 2 {
        return Err(invalid("MIDI format 2 has independent track timelines"));
    }
    let ppqn = match midi.division {
        MidiDivision::Ppqn { ticks_per_quarter } if ticks_per_quarter > 0 => {
            u64::from(ticks_per_quarter)
        }
        _ => return Err(invalid("MIDI inspection requires ticks-per-quarter timing")),
    };
    let limit = args.limit.unwrap_or(128);
    if limit == 0 || limit > 512 {
        return Err(invalid("limit must be between 1 and 512"));
    }
    let mut tempos = midi.tempos.clone();
    tempos.sort_by_key(|tempo| tempo.tick);
    let mut notes: Vec<_> = midi
        .tracks
        .iter()
        .flat_map(|track| {
            track
                .notes
                .iter()
                .enumerate()
                .map(move |(index, note)| (track.track, index, note))
        })
        .collect();
    notes.sort_by_key(|(track, _, note)| (note.time, *track, note.channel, note.note));
    let total = notes.len();
    let offset = args.offset.unwrap_or(0).min(total);
    let end = offset.saturating_add(limit).min(total);
    let programs = ossia_score::ProgramTimeline::new(&midi);
    let page: Vec<_> = notes[offset..end]
        .iter()
        .map(|(track, index, note)| {
            let start = seconds(note.time, ppqn, &tempos);
            let end = note
                .duration
                .map(|duration| seconds(note.time.saturating_add(duration), ppqn, &tempos));
            let program = programs.for_note(*track, *index, note);
            let mut event = json!({
                "track": track, "channel": note.channel, "pitch": note.note,
                "program": program, "startTick": note.time, "durationTicks": note.duration,
                "startSeconds": start, "durationSeconds": end.map(|end| end - start),
                "durationReason": note.duration_reason,
            });
            event["velocity"] = json!(note.velocity);
            event["family"] = json!(ossia_types::InstrumentFamily::from_midi(
                note.channel,
                program
            ));
            if let Some(sound) = note.unpitched() {
                event["unpitched"] = json!(sound);
            }
            event
        })
        .collect();
    Ok(
        json!({"ticksPerQuarter": ppqn, "total": total, "offset": offset, "nextOffset": (end < total).then_some(end), "notes": page}),
    )
}

fn seconds(tick: u64, ppqn: u64, tempos: &[MidiTempo]) -> f64 {
    let mut elapsed = 0f64;
    let mut last = 0u64;
    let mut micros = 500_000u32;
    for tempo in tempos.iter().filter(|tempo| tempo.tick <= tick) {
        elapsed += (tempo.tick - last) as f64 * f64::from(micros) / ppqn as f64 / 1_000_000.0;
        last = tempo.tick;
        micros = tempo.microseconds_per_quarter;
    }
    elapsed + (tick - last) as f64 * f64::from(micros) / ppqn as f64 / 1_000_000.0
}

#[cfg(test)]
#[path = "../../tests/importing/midi_notes.rs"]
mod tests;
