use crate::{NotationGrid, TimeSignature};
use midly::{Format, Smf, Timing};
use ossia_types::AppError;

/// Build a score grid from MIDI timing events, using defaults when absent.
pub fn midi_notation_grid(input: &[u8]) -> Result<(NotationGrid, Vec<TimeSignature>), AppError> {
    midi_notation_grid_with_meter(input, None)
}

/// Build a MIDI timing grid, optionally replacing all input time signatures.
pub fn midi_notation_grid_with_meter(
    input: &[u8],
    fixed_meter: Option<(u8, u8)>,
) -> Result<(NotationGrid, Vec<TimeSignature>), AppError> {
    let midi = Smf::parse(input).map_err(|error| AppError::invalid(error.to_string()))?;
    build_grid(&midi, fixed_meter)
}

/// Recognize already quantized MIDI in automatic mode. A default tempo
/// alone says nothing about the intended bar structure. Invalid meter
/// metadata disqualifies this candidate, while explicit MIDI still reports it.
pub fn quantized_midi_grid(
    input: &[u8],
    fixed_meter: Option<(u8, u8)>,
    notes: &[crate::PerformanceNote],
) -> Option<(NotationGrid, Vec<TimeSignature>)> {
    let midi = Smf::parse(input).ok()?;
    if fixed_meter.is_none()
        && !midi.tracks.iter().any(|track| {
            track.iter().take_while(|e| e.delta.as_int() == 0).any(|e| {
                matches!(
                    e.kind,
                    midly::TrackEventKind::Meta(midly::MetaMessage::TimeSignature(..))
                )
            })
        })
    {
        return None;
    }
    let (grid, signatures) = build_grid(&midi, fixed_meter).ok()?;
    let mut previous = None;
    let mut distinct = 0;
    // Count simultaneous notes once. Require exact binary or triplet
    // subdivisions (apart from floating point tempo integration error).
    for note in notes {
        let q = grid.position(note.start_seconds).ok()?;
        if previous == Some(q) {
            continue;
        }
        if ![8.0, 6.0].into_iter().any(|division| {
            let slot = q * division;
            (slot - slot.round()).abs() < 1e-6
        }) {
            return None;
        }
        previous = Some(q);
        distinct += 1;
    }
    (distinct >= 8).then_some((grid, signatures))
}

fn build_grid(
    midi: &Smf<'_>,
    fixed_meter: Option<(u8, u8)>,
) -> Result<(NotationGrid, Vec<TimeSignature>), AppError> {
    if fixed_meter.is_some_and(|(n, d)| n == 0 || !matches!(d, 1 | 2 | 4 | 8 | 16)) {
        return Err(AppError::invalid("invalid fixed time signature"));
    }
    let ppqn = match midi.header.timing {
        Timing::Metrical(value)
            if value.as_int() > 0 && midi.header.format != Format::Sequential =>
        {
            u64::from(value.as_int())
        }
        _ => {
            return Err(AppError::invalid(
                "MIDI grid requires format 0 or 1 with ticks-per-quarter timing",
            ))
        }
    };
    let tempos = super::timing::tempos(midi)?;
    let mut signatures = Vec::new();
    if fixed_meter.is_none() {
        for (tick, numerator, denominator) in super::timing::signatures(midi)? {
            let scaled = u128::from(tick) * 480;
            if !scaled.is_multiple_of(u128::from(ppqn)) {
                return Err(AppError::invalid(
                    "MIDI time signature is not representable on the notation grid",
                ));
            }
            let pos = u64::try_from(scaled / u128::from(ppqn))
                .map_err(|_| AppError::invalid("MIDI time signature is too large"))?;
            signatures.push(TimeSignature {
                tick: pos,
                numerator,
                denominator,
            });
        }
    }
    if let Some((numerator, denominator)) = fixed_meter {
        signatures.push(TimeSignature {
            tick: 0,
            numerator,
            denominator,
        });
    } else if signatures.first().is_none_or(|s| s.tick != 0) {
        signatures.insert(
            0,
            TimeSignature {
                tick: 0,
                numerator: 4,
                denominator: 4,
            },
        );
    }
    for pair in signatures.windows(2) {
        let length = u64::from(pair[0].numerator) * 1920 / u64::from(pair[0].denominator);
        if !(pair[1].tick - pair[0].tick).is_multiple_of(length) {
            return Err(AppError::invalid(
                "MIDI time signature change is not on a bar line",
            ));
        }
    }
    let mut seconds = vec![0.0];
    let mut quarters = vec![0.0];
    let mut elapsed = 0.0;
    for pair in tempos.windows(2) {
        elapsed +=
            (pair[1].0 - pair[0].0) as f64 * f64::from(pair[0].1) / (ppqn as f64 * 1_000_000.0);
        seconds.push(elapsed);
        quarters.push(pair[1].0 as f64 / ppqn as f64);
    }
    let (tick, tempo) = *tempos.last().unwrap();
    seconds.push(elapsed + f64::from(tempo) / 1_000_000.0);
    quarters.push(tick as f64 / ppqn as f64 + 1.0);
    Ok((NotationGrid::new(seconds, quarters)?, signatures))
}

#[cfg(test)]
#[path = "../../tests/midi/grid.rs"]
mod tests;
