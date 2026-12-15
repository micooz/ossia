//! Validate complete 3:2 groups before splitting voices into tied fragments.

use super::Chord;
use ossia_types::AppError;

#[derive(Clone, Copy)]
pub(super) struct Triplet {
    pub kind: &'static str,
    pub edge: Option<&'static str>,
}

pub(super) fn kind(step: u64) -> Option<&'static str> {
    match step {
        160 => Some("eighth"),
        80 => Some("16th"),
        40 => Some("32nd"),
        _ => None,
    }
}

pub(super) fn mark(mut pending: &mut [Chord]) -> Result<(), AppError> {
    while let Some(first) = pending.first() {
        let start = first.start_tick;
        let step = first.end_tick - start;
        let Some(kind) = kind(step) else {
            if !start.is_multiple_of(15)
                || first.pitches.iter().any(|(_, end)| !end.is_multiple_of(15))
            {
                return Err(AppError::invalid("invalid quantized note boundary"));
            }
            pending = &mut pending[1..];
            continue;
        };
        if !start.is_multiple_of(15) || pending.len() < 3 {
            return Err(AppError::invalid("incomplete triplet"));
        }
        let (group, rest) = pending.split_at_mut(3);
        let mut cursor = start;
        for (chord, edge) in group.iter_mut().zip([Some("start"), None, Some("stop")]) {
            if chord.start_tick != cursor
                || chord.end_tick - chord.start_tick != step
                || chord.pitches.iter().any(|(_, end)| *end != chord.end_tick)
            {
                return Err(AppError::invalid("expected three equal triplet attacks"));
            }
            chord.triplet = Some(Triplet { kind, edge });
            cursor = chord.end_tick;
        }
        pending = rest;
    }
    Ok(())
}
