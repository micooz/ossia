use crate::AppError;
use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use std::collections::{BTreeMap, BTreeSet};

const UNREPRESENTED: &str =
    "MIDI sustain pedal events could not be mapped to a single-channel staff";
const PARTIAL: &str = "MIDI sustain pedal values were reduced to on/off; half-pedal detail is lost";

/// Preserve CC 64 in midi2ly's generated staves when their channel mapping is unambiguous.
pub(crate) fn preserve(input: &[u8], source: &str) -> Result<(String, Vec<String>), AppError> {
    let midi = Smf::parse(input).map_err(|error| AppError::invalid(error.to_string()))?;
    let mut events: BTreeMap<u8, Vec<(u64, usize, usize, u8)>> = BTreeMap::new();
    let mut channels = vec![BTreeSet::new(); midi.tracks.len()];
    let mut names = Vec::with_capacity(midi.tracks.len());
    let mut invalid_name = false;
    for (track, items) in midi.tracks.iter().enumerate() {
        let mut time = 0u64;
        let mut name = None;
        for (order, event) in items.iter().enumerate() {
            time = time
                .checked_add(u64::from(event.delta.as_int()))
                .ok_or_else(|| AppError::invalid("MIDI time overflow"))?;
            match event.kind {
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::Controller { controller, value },
                } if controller.as_int() == 64 => {
                    events.entry(channel.as_int()).or_default().push((
                        time,
                        track,
                        order,
                        value.as_int(),
                    ));
                }
                TrackEventKind::Midi {
                    channel,
                    message: MidiMessage::NoteOn { vel, .. },
                } if vel.as_int() > 0 => {
                    channels[track].insert(channel.as_int());
                }
                TrackEventKind::Meta(MetaMessage::TrackName(value)) if name.is_none() => {
                    name = std::str::from_utf8(value).ok().map(str::to_owned);
                    invalid_name |= name.is_none();
                }
                _ => {}
            }
        }
        names.push(name);
    }
    if events.is_empty() {
        return Ok((source.to_owned(), Vec::new()));
    }
    let ppqn = match midi.header.timing {
        Timing::Metrical(ticks)
            if ticks.as_int() > 0 && midi.header.format != Format::Sequential =>
        {
            u64::from(ticks.as_int())
        }
        _ => return Ok((source.to_owned(), vec![UNREPRESENTED.into()])),
    };
    // midi2ly merges consecutive tracks with the same name prefix; do not guess their staff indices.
    if invalid_name
        || names.windows(2).any(|pair| match (&pair[0], &pair[1]) {
            (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => {
                a.split(':').next() == b.split(':').next()
            }
            _ => false,
        })
    {
        return Ok((source.to_owned(), vec![UNREPRESENTED.into()]));
    }
    let mut losses = BTreeSet::new();
    let mut result = source.to_owned();
    for (channel, mut changes) in events {
        changes.sort_unstable_by_key(|event| (event.0, event.1, event.2));
        if changes.iter().any(|event| event.3 != 0 && event.3 != 127) {
            losses.insert(PARTIAL.to_owned());
        }
        let mut cursor = 0u64;
        let mut down = false;
        let mut notation = String::new();
        for (tick, _, _, value) in changes {
            let next_down = value >= 64;
            if next_down == down {
                continue;
            }
            if tick > cursor {
                notation.push_str(&format!("s4*{}/{ppqn} ", tick - cursor));
            }
            notation.push_str(if next_down {
                "<>\\sustainOn "
            } else {
                "<>\\sustainOff "
            });
            cursor = tick;
            down = next_down;
        }
        if notation.is_empty() {
            continue;
        }
        let mut placed = false;
        for (track, active) in channels
            .iter()
            .enumerate()
            .filter(|(_, active)| active.contains(&channel))
        {
            if active.len() != 1 {
                losses.insert(UNREPRESENTED.to_owned());
                continue;
            }
            let name = track_name(track);
            let anchor = format!("\\context Staff={name} \\{name}");
            let locations: Vec<_> = result
                .match_indices(&anchor)
                .filter(|(index, _)| {
                    let after = index + anchor.len();
                    result[after..].starts_with('\n') || result[after..].starts_with("\r\n")
                })
                .map(|(index, _)| index + anchor.len())
                .collect();
            if locations.len() != 1 {
                losses.insert(UNREPRESENTED.to_owned());
                continue;
            }
            result.insert_str(
                locations[0],
                &format!("\n    \\context Staff={name} {{ {notation}}}"),
            );
            placed = true;
        }
        if !placed {
            losses.insert(UNREPRESENTED.to_owned());
        }
    }
    Ok((result, losses.into_iter().collect()))
}

fn track_name(mut index: usize) -> String {
    let mut letters = String::new();
    index += 1;
    while index > 0 {
        let digit = (index - 1) % 26;
        letters.insert(0, (b'A' + digit as u8) as char);
        index = (index - 1) / 26;
    }
    format!("track{letters}")
}

#[cfg(test)]
#[path = "../tests/unit/midi_pedal.rs"]
mod tests;
