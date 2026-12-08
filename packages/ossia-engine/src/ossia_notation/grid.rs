use crate::AppError;
use ossia_midi_notation::{KeySignature, NotationGrid, TimeSignature};
use ossia_types::MidiNotation;

pub(super) fn midi_keys(
    events: &[(u64, i8, bool)],
    ppqn: u64,
    signatures: &[TimeSignature],
    pickup: u64,
    score_end: u64,
    use_midi_grid: bool,
    shifted: bool,
) -> (Vec<KeySignature>, bool) {
    let mut output = Vec::new();
    let mut omitted = false;
    for &(tick, fifths, minor) in events {
        if shifted && (events.len() > 1 || tick != 0) {
            omitted = true;
            continue;
        }
        if tick != 0 && !use_midi_grid {
            omitted = true;
            continue;
        }
        let scaled = u128::from(tick) * 480;
        if !scaled.is_multiple_of(u128::from(ppqn)) {
            omitted = true;
            continue;
        }
        let Ok(position) = u64::try_from(scaled / u128::from(ppqn)) else {
            omitted = true;
            continue;
        };
        if position >= score_end {
            omitted = true;
            continue;
        }
        let Some(meter) = signatures.iter().rev().find(|meter| meter.tick <= position) else {
            omitted = true;
            continue;
        };
        let anchor = if meter.tick == 0 && pickup > 0 {
            pickup
        } else {
            meter.tick
        };
        let length = u64::from(meter.numerator) * 1920 / u64::from(meter.denominator);
        if position != 0 && (position < anchor || !(position - anchor).is_multiple_of(length)) {
            omitted = true;
            continue;
        }
        output.push(KeySignature {
            tick: position,
            fifths,
            minor,
        });
    }
    (output, omitted)
}

pub(super) fn apply_options(
    mut grid: NotationGrid,
    mut signatures: Vec<TimeSignature>,
    mut pickup_ticks: u64,
    options: Option<&MidiNotation>,
    first_attack: f64,
) -> Result<(NotationGrid, Vec<TimeSignature>, u64), AppError> {
    let Some(options) = options else {
        return Ok((grid, signatures, pickup_ticks));
    };
    options.validate()?;
    if signatures.is_empty() {
        return Err(AppError::invalid("missing initial meter"));
    }
    if let Some(offset_ms) = options.start_offset_ms {
        let seconds = offset_ms as f64 / 1000.0;
        if seconds > first_attack + 1e-9 {
            return Err(AppError::invalid(
                "score start cannot be later than the first MIDI note",
            ));
        }
        let origin = grid.position(seconds)? * 480.0;
        if options.time_signature.is_none() {
            let initial = signatures
                .iter()
                .rev()
                .find(|s| s.tick as f64 <= origin)
                .copied()
                .unwrap_or(signatures[0]);
            let mut shifted = vec![TimeSignature { tick: 0, ..initial }];
            for signature in signatures.iter().skip(1).filter(|s| s.tick as f64 > origin) {
                let tick = signature.tick as f64 - origin;
                let rounded = tick.round_ties_even();
                if (tick - rounded).abs() > 1e-6 || rounded > u64::MAX as f64 {
                    return Err(AppError::invalid("score start cannot represent a time signature change exactly; specify a fixed timeSignature"));
                }
                shifted.push(TimeSignature {
                    tick: rounded as u64,
                    ..*signature
                });
            }
            signatures = shifted;
        }
        grid = grid.anchored_at(seconds)?;
        // An explicit origin removes the inferred opening; the caller may specify a pickup.
        pickup_ticks = 0;
    }
    if let Some(meter) = options.time_signature {
        signatures = vec![TimeSignature {
            tick: 0,
            numerator: meter.numerator,
            denominator: meter.denominator,
        }];
    }
    if let Some(pickup) = options.pickup_sixteenths {
        pickup_ticks = u64::from(pickup) * 120;
    }
    let first = signatures
        .first()
        .ok_or_else(|| AppError::invalid("missing initial meter"))?;
    let full = u64::from(first.numerator) * 1920 / u64::from(first.denominator);
    if pickup_ticks >= full {
        return Err(AppError::invalid(
            "pickup must be shorter than the first measure",
        ));
    }
    Ok((grid, signatures, pickup_ticks))
}

#[cfg(test)]
#[path = "../../tests/ossia_notation_grid.rs"]
mod tests;
