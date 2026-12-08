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
    if fixed_meter.is_some_and(|(n, d)| n == 0 || !matches!(d, 1 | 2 | 4 | 8 | 16)) {
        return Err(AppError::invalid("invalid fixed time signature"));
    }
    let midi = Smf::parse(input).map_err(|error| AppError::invalid(error.to_string()))?;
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
    let tempos = super::timing::tempos(&midi)?;
    let mut signatures = Vec::new();
    if fixed_meter.is_none() {
        for (tick, numerator, denominator) in super::timing::signatures(&midi)? {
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
