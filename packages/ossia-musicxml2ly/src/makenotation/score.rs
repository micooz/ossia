use super::{op_frac, split_element};
use crate::defaults::FloatType;
use crate::duration::Duration;
use crate::error::Result;
use crate::stream::{Stream, StreamElement};

/// Whether any note or chord in a stream is beamed: music21's
/// `haveBeamsBeenMade`.
pub(crate) fn beams_made(stream: &Stream) -> bool {
    stream.recurse().iter().any(|(_, element)| match element {
        StreamElement::Note(note) => !note.beams().is_empty(),
        StreamElement::Chord(chord) => !chord.beams().is_empty(),
        StreamElement::Unpitched(stroke) => !stroke.written().beams().is_empty(),
        StreamElement::PercussionChord(chord) => !chord.written().beams().is_empty(),
        _ => false,
    })
}

/// An element of a complex duration cut into one piece for each of its
/// written values, tied: music21's `splitAtDurations` of one element. Each
/// piece comes with its length.
pub(crate) fn element_at_durations(
    element: &StreamElement,
    duration: &Duration,
) -> Result<Vec<(FloatType, StreamElement)>> {
    let multiplier = duration.aggregate_tuplet_multiplier();
    let multiplier = *multiplier.numer().unwrap_or(&1) as FloatType
        / *multiplier.denom().unwrap_or(&1) as FloatType;
    let lengths: Vec<FloatType> = duration
        .written_values()
        .iter()
        .map(|value| op_frac(value.quarter_length() * multiplier))
        .collect();
    let mut pieces = Vec::new();
    let mut remain = element.clone();
    for length in &lengths[..lengths.len().saturating_sub(1)] {
        let (piece, rest) = split_element(&remain, *length)?;
        pieces.push((*length, piece));
        remain = rest;
    }
    pieces.push((lengths.last().copied().unwrap_or(0.0), remain));
    Ok(pieces)
}

#[cfg(test)]
#[path = "../../tests/makenotation/score.rs"]
mod tests;
