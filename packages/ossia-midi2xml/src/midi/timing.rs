use midly::{MetaMessage, Smf, TrackEventKind};
use ossia_types::AppError;
use std::collections::BTreeMap;

/// Merge matching global events across tracks and reject conflicting events.
fn insert<T: Copy + Eq>(
    events: &mut BTreeMap<u64, T>,
    tick: u64,
    value: T,
    label: &str,
) -> Result<(), AppError> {
    if events.insert(tick, value).is_some_and(|old| old != value) {
        return Err(AppError::invalid(format!(
            "conflicting MIDI {label} events at the same position"
        )));
    }
    Ok(())
}

pub(super) fn tempos(midi: &Smf<'_>) -> Result<Vec<(u64, u32)>, AppError> {
    let mut events = BTreeMap::new();
    for track in &midi.tracks {
        let mut tick = 0u64;
        for event in track {
            tick = tick
                .checked_add(u64::from(event.delta.as_int()))
                .ok_or_else(|| AppError::invalid("MIDI time overflow"))?;
            if let TrackEventKind::Meta(MetaMessage::Tempo(value)) = event.kind {
                if value.as_int() == 0 {
                    return Err(AppError::invalid("invalid MIDI tempo"));
                }
                insert(&mut events, tick, value.as_int(), "tempo")?;
            }
        }
    }
    events.entry(0).or_insert(500_000);
    Ok(events.into_iter().collect())
}

pub(super) fn signatures(midi: &Smf<'_>) -> Result<Vec<(u64, u8, u8)>, AppError> {
    let mut events = BTreeMap::new();
    for track in &midi.tracks {
        let mut tick = 0u64;
        for event in track {
            tick = tick
                .checked_add(u64::from(event.delta.as_int()))
                .ok_or_else(|| AppError::invalid("MIDI time overflow"))?;
            if let TrackEventKind::Meta(MetaMessage::TimeSignature(numerator, exponent, _, _)) =
                event.kind
            {
                if numerator == 0 || exponent > 4 {
                    return Err(AppError::invalid(
                        "MIDI time signatures require a denominator from 1 to 16",
                    ));
                }
                insert(
                    &mut events,
                    tick,
                    (numerator, 1 << exponent),
                    "time signature",
                )?;
            }
        }
    }
    Ok(events
        .into_iter()
        .map(|(tick, (numerator, denominator))| (tick, numerator, denominator))
        .collect())
}
