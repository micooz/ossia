use crate::{failure, AppError, MidiNotation, RunContext};
use midly::{num::u28, MetaMessage, Smf, Timing, TrackEvent, TrackEventKind};

/// Rebase MIDI ticks on a constant tempo without changing event times.
fn rebase_tempo(input: &[u8], bpm: u16, context: &RunContext) -> Result<Vec<u8>, AppError> {
    let parsed = ossia_score::parse_midi(input)?;
    let mut smf = Smf::parse(input).map_err(|error| AppError::invalid(error.to_string()))?;
    if smf.header.format == midly::Format::Sequential
        || !matches!(smf.header.timing, Timing::Metrical(_))
    {
        return Err(AppError::invalid(
            "tempo override requires a format 0 or 1 MIDI with ticks-per-quarter timing",
        ));
    }
    let target = 60_000_000u64 / u64::from(bpm);
    let mut tempo_map = vec![(0u64, 0u128, 500_000u64)];
    for change in &parsed.tempos {
        let &(tick, elapsed, tempo) = tempo_map.last().unwrap();
        let elapsed = elapsed + u128::from(change.tick - tick) * u128::from(tempo);
        tempo_map.push((
            change.tick,
            elapsed,
            u64::from(change.microseconds_per_quarter),
        ));
    }
    for (track_index, track) in smf.tracks.iter_mut().enumerate() {
        context.check()?;
        let mut original = 0u64;
        let mut previous = 0u64;
        let mut result = Vec::with_capacity(track.len() + 1);
        if track_index == 0 {
            result.push(TrackEvent {
                delta: 0.into(),
                kind: TrackEventKind::Meta(MetaMessage::Tempo((target as u32).into())),
            });
        }
        for (index, event) in track.iter().enumerate() {
            if index % 1024 == 0 {
                context.check()?;
            }
            original += u64::from(event.delta.as_int());
            if matches!(event.kind, TrackEventKind::Meta(MetaMessage::Tempo(_))) {
                continue;
            }
            let index = tempo_map.partition_point(|(tick, _, _)| *tick <= original) - 1;
            let (cursor, elapsed, tempo) = tempo_map[index];
            let elapsed = elapsed + u128::from(original - cursor) * u128::from(tempo);
            let tick = u64::try_from((elapsed + u128::from(target / 2)) / u128::from(target))
                .map_err(|_| AppError::invalid("rebased MIDI time is too large"))?;
            let delta = tick
                .checked_sub(previous)
                .ok_or_else(|| AppError::invalid("invalid MIDI event order"))?;
            if delta > 0x0fff_ffff {
                return Err(AppError::invalid(
                    "rebased MIDI event interval is too large",
                ));
            }
            result.push(TrackEvent {
                delta: u28::new(delta as u32),
                kind: event.kind,
            });
            previous = tick;
        }
        *track = result;
    }
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes)
        .map_err(|error| failure("midi-write", &error.to_string()))?;
    Ok(bytes)
}

pub(crate) fn convert(
    input: &[u8],
    options: &MidiNotation,
    context: &RunContext,
) -> Result<Vec<u8>, AppError> {
    context.check()?;
    let bytes = match options.tempo_bpm {
        Some(bpm @ 4..=1000) => rebase_tempo(input, bpm, context)?,
        Some(_) => return Err(AppError::invalid("tempoBpm must be between 4 and 1000")),
        None => input.to_vec(),
    };
    let score = music21::midi::from_midi(&bytes)
        .map_err(|error| failure("music21-midi", &error.to_string()))?;
    context.check()?;
    let mut export = music21::musicxml::ExportOptions::default();
    export.make_notation = true;
    let xml = music21::musicxml::to_musicxml(&score, &export)
        .map_err(|error| failure("music21-musicxml", &error.to_string()))?;
    context.check()?;
    Ok(xml.into_bytes())
}

#[cfg(test)]
#[path = "../tests/unit/midi_notation.rs"]
mod tests;
