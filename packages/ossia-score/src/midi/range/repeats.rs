use super::{clone_kind, parse_raw, write_midi, RawEvent, RawEventKind as Kind, SliceEvent};
use ossia_types::AppError;
use std::collections::BTreeMap;
use std::ops::Range;

/// Splice consecutive measures as a unit so original ordering, releases and
/// sustained notes survive ordinary bar lines. Only jumps need state repair.
pub(crate) fn repeat_runs(bytes: &[u8], runs: &[Range<u64>]) -> Result<Vec<u8>, AppError> {
    let raw = parse_raw(bytes)?;
    let length = runs.iter().try_fold(0u64, |cursor, run| {
        if run.end > raw.last_tick || run.is_empty() {
            return Err(AppError::invalid("invalid MIDI repeat interval"));
        }
        cursor
            .checked_add(run.end - run.start)
            .ok_or_else(|| AppError::unsupported("MIDI repeat duration overflow"))
    })?;
    let tracks = raw
        .tracks
        .iter()
        .map(|events| splice(events, runs, raw.last_tick))
        .collect::<Vec<_>>();
    write_midi(raw.format, raw.division, length, &tracks)
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Key {
    Meta(u8),
    Controller(u8, u8),
    Program(u8),
    Pressure(u8),
    Bend(u8),
}

impl Key {
    fn of(event: &Kind) -> Option<Self> {
        match *event {
            Kind::Meta(k @ (0x51 | 0x58 | 0x59), _) => Some(Self::Meta(k)),
            Kind::Channel(status, a, _) => Some(match status & 0xf0 {
                0xb0 if a < 120 => Self::Controller(status, a),
                0xc0 => Self::Program(status),
                0xd0 => Self::Pressure(status),
                0xe0 => Self::Bend(status),
                _ => return None,
            }),
            _ => None,
        }
    }
    fn initial(self) -> Kind {
        match self {
            Self::Meta(0x51) => Kind::Meta(0x51, vec![7, 161, 32]),
            Self::Meta(0x58) => Kind::Meta(0x58, vec![4, 2, 24, 8]),
            Self::Meta(k) => Kind::Meta(k, vec![0, 0]),
            Self::Controller(status, cc) => Kind::Channel(
                status,
                cc,
                Some(match cc {
                    7 => 100,
                    10 => 64,
                    11 => 127,
                    _ => 0,
                }),
            ),
            Self::Program(s) | Self::Pressure(s) => Kind::Channel(s, 0, None),
            Self::Bend(s) => Kind::Channel(s, 0, Some(64)),
        }
    }
}

fn is_attack(kind: &Kind) -> bool {
    matches!(kind, Kind::Channel(0x90..=0x9f, _, Some(1..=127)))
}

fn is_release(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Channel(0x80..=0x8f, _, _) | Kind::Channel(0x90..=0x9f, _, Some(0))
    )
}

fn splice(events: &[RawEvent], runs: &[Range<u64>], last_tick: u64) -> Vec<SliceEvent> {
    let mut output = Vec::new();
    let mut cursor = 0;
    let mut state = BTreeMap::<Key, usize>::new();
    let mut emit = |tick, kind| {
        output.push(SliceEvent {
            tick,
            priority: 0,
            serial: 0,
            kind,
        })
    };
    for (pass, run) in runs.iter().enumerate() {
        let first = events.partition_point(|e| e.tick < run.start);
        let mut active = BTreeMap::<(u8, u8), usize>::new();
        if pass > 0 {
            // Restore channel and conductor state at the destination without
            // replaying earlier lyrics, markers, track names or SysEx messages.
            let mut target = BTreeMap::new();
            for event in &events[..first] {
                if let Some(key) = Key::of(&event.kind) {
                    target.insert(key, event.serial);
                }
            }
            // A program change after the first attack on the same tick
            // cannot initialize that attack.
            let initialized = |key| {
                events[first..]
                    .iter()
                    .take_while(|e| e.tick == run.start && !is_attack(&e.kind))
                    .any(|e| Key::of(&e.kind) == Some(key))
            };
            for key in state.keys().filter(|key| !target.contains_key(key)) {
                if !initialized(*key) {
                    emit(cursor, key.initial());
                }
            }
            for event in &events[..first] {
                if let Some(key) = Key::of(&event.kind) {
                    if target.get(&key) == Some(&event.serial)
                        && state.get(&key) != Some(&event.serial)
                        && !initialized(key)
                    {
                        emit(cursor, clone_kind(&event.kind));
                    }
                }
            }
            state = target;
        }
        let end = cursor + (run.end - run.start);
        for event in &events[first..] {
            if event.tick > run.end {
                break;
            }
            // Keep the original release velocity at a jump. Other events
            // on that boundary belong to the following measure.
            if event.tick == run.end && run.end != last_tick && !is_release(&event.kind) {
                continue;
            }
            match event.kind {
                Kind::Meta(0x2f, _) => continue,
                Kind::Meta(0x00 | 0x02 | 0x03 | 0x04 | 0x54, _) if pass > 0 && event.tick == 0 => {
                    continue
                }
                Kind::Channel(status, pitch, Some(_)) if matches!(status & 0xf0, 0x80 | 0x90) => {
                    let count = active.entry((status & 15, pitch)).or_default();
                    if is_attack(&event.kind) {
                        *count += 1;
                    } else if *count > 0 {
                        *count -= 1;
                    } else {
                        continue;
                    }
                }
                _ => {}
            }
            if let Some(key) = Key::of(&event.kind) {
                state.insert(key, event.serial);
            }
            emit(cursor + (event.tick - run.start), clone_kind(&event.kind));
        }
        for ((channel, pitch), count) in active {
            for _ in 0..count {
                emit(end, Kind::Channel(0x80 | channel, pitch, Some(0)));
            }
        }
        if pass + 1 < runs.len() {
            // A pedal held across the jump would sustain the previous pass.
            for channel in 0..16 {
                let key = Key::Controller(0xb0 | channel, 64);
                if state.remove(&key).is_some() {
                    emit(end, key.initial());
                }
            }
        }
        cursor = end;
    }
    output
}

#[cfg(test)]
#[path = "../../../tests/midi/range/repeats.rs"]
mod tests;
