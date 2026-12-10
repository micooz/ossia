//! What music21's `makeNotation` does to a whole score, and the pieces of it
//! the other functions of this module do not already cover: brackets over
//! tuplets, tuplets cut to complete one another or joined back into one
//! value, and lengths no single value writes cut into ones that do.

use crate::defaults::FloatType;
use crate::duration::{Duration, Tuplet, TupletBracket, TupletType};
use crate::error::Result;
use crate::spanner::Spanner;
use crate::stream::{Stream, StreamElement, StreamEvent, StreamKind};

use super::{
    is_general_note, is_not_rest, is_voice, make_accidentals_by, make_beams, make_measures,
    make_ties, op_frac, split_element,
};

/// What music21's makeNotation leaves undone on one part, so that its
/// exporter may try again: whether beaming failed.
pub(crate) struct PartNotation {
    #[cfg_attr(not(feature = "musicxml"), allow(dead_code))]
    pub(crate) beams_failed: bool,
}

/// Whether some note or chord in a stream is beamed: music21's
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

/// Gives an element a duration, keeping whatever else it says.
pub(crate) fn set_duration(element: &mut StreamElement, duration: Duration) {
    match element {
        StreamElement::Note(note) => note.set_duration(duration),
        StreamElement::Chord(chord) => chord.set_duration(duration),
        StreamElement::Rest(rest) => rest.set_duration(duration),
        StreamElement::Unpitched(stroke) => stroke.written_mut().set_duration(duration),
        StreamElement::PercussionChord(chord) => chord.written_mut().set_duration(duration),
        StreamElement::ChordSymbol(symbol) => symbol.set_duration(duration),
        _ => {}
    }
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

// --------------------------------------------------------------- spanners

/// Which piece of a cut element a spanner is left holding.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kept {
    /// The first, which is the element itself cut short, whatever end of
    /// the spanner it stands at: music21's `splitAtQuarterLength`.
    Retained,
    /// As `Retained`, for an edit that may move measures but leaves every
    /// element where it stood in its own: the element is looked for by its
    /// measure and its place in it.
    InMeasure,
    /// The first at the spanner's start and the last at its end, and none
    /// in its middle: music21's `splitAtDurations`, which replaces the
    /// element with copies.
    Split,
}

/// One element as it stood before an edit, to be found again after it.
struct Leaf {
    /// The event of the holding stream it is inside.
    top: usize,
    /// The voice it is in, if any.
    voice: Option<String>,
    /// Which of the holder's measures it is in, counted from the first, and
    /// where in it.
    measure: Option<usize>,
    local: FloatType,
    offset: FloatType,
    /// Where its last piece starts, if it is cut into the values it is
    /// written as.
    last_offset: FloatType,
    what: String,
}

/// The spanners a stream and its parts hold, taken off them, with the
/// elements as they stood.
struct HeldSpanners {
    /// For the stream itself and for each stream it holds directly, by
    /// event index: its spanners and its elements.
    holders: Vec<(Option<usize>, Vec<Spanner>, Vec<Leaf>)>,
}
