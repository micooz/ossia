//! Split complex durations and keep ties and markings on the correct notes.

use crate::articulations::Articulation;
use crate::defaults::FloatType;
use crate::duration::Duration;
use crate::error::{Error, Result};
use crate::expressions::split_expressions;
use crate::notation::{Tie, TieType};
use crate::note::Note;
use crate::stream::{StreamElement, StreamEvent};

mod score;

pub(crate) use score::{beams_made, element_at_durations};

/// Snaps an offset as music21's `opFrac` does, to the nearest fraction with
/// a denominator up to 65535, so that three triplets end on the beat. A
/// negative offset is snapped as its size is.
pub fn op_frac(value: FloatType) -> FloatType {
    if value < 0.0 {
        return -op_frac(-value);
    }
    match crate::duration::limited_fraction(value, 65535) {
        Some((numerator, denominator)) if denominator != 0 => {
            let snapped = numerator as FloatType / denominator as FloatType;
            if (snapped - value).abs() < 1e-9 {
                snapped
            } else {
                value
            }
        }
        _ => value,
    }
}

/// The order music21 sorts two things standing in one stream in, leaving
/// equals in the order they were put there.
pub(crate) fn event_order(left: &StreamEvent, right: &StreamEvent) -> std::cmp::Ordering {
    let grace = |event: &StreamEvent| {
        event
            .element()
            .duration()
            .is_some_and(crate::duration::Duration::is_grace)
    };
    left.offset()
        .total_cmp(&right.offset())
        .then(
            left.element()
                .class_sort_order()
                .cmp(&right.element().class_sort_order()),
        )
        .then(grace(right).cmp(&grace(left)))
}

/// The tie a split leaves on the first piece, and the type of the one the
/// second piece takes.
fn split_tie(note: &mut Note) -> TieType {
    match note.tie().map(Tie::tie_type) {
        Some(TieType::Start) => TieType::Continue,
        Some(TieType::Stop) => {
            let mut tie = note
                .tie()
                .cloned()
                .unwrap_or_else(|| Tie::new(TieType::Stop));
            tie.set_tie_type(TieType::Continue);
            note.set_tie(Some(tie));
            TieType::Stop
        }
        Some(TieType::Continue) => TieType::Continue,
        _ => {
            note.set_tie(Some(Tie::new(TieType::Start)));
            TieType::Stop
        }
    }
}

/// The second piece of a split note does not show its accidental again.
fn hide_tied_accidental(first: &Note, second: &mut Note) {
    if first.pitch().written_accidental().is_none() {
        return;
    }
    let mut pitch = second.pitch().clone();
    if let Some(accidental) = pitch.written_accidental_mut() {
        accidental.set_display_status(Some(false));
        second.set_pitch(pitch);
    }
}

/// An element cut in two at a length into it, the pieces tied: music21's
/// `splitAtQuarterLength`.
///
/// The second piece carries no lyrics, and each mark goes to the piece it is
/// attached to. A rest and a chord of strokes are cut without ties.
pub(crate) fn split_element(
    element: &StreamElement,
    at: FloatType,
) -> Result<(StreamElement, StreamElement)> {
    let whole = element.quarter_length();
    let first_length = Duration::new(at)?;
    let second_length = Duration::new(op_frac(whole - at))?;
    // Marks stay with the piece they are attached to.
    let share = |marks: &[Articulation]| -> (Vec<Articulation>, Vec<Articulation>) {
        let mut first = Vec::new();
        let mut second = Vec::new();
        for mark in marks {
            match mark.tie_attach() {
                "first" => first.push(mark.clone()),
                "last" => second.push(mark.clone()),
                _ => {
                    first.push(mark.clone());
                    second.push(mark.clone());
                }
            }
        }
        (first, second)
    };
    let split_note = |note: &Note| -> (Note, Note) {
        let mut first = note.clone();
        let mut second = note.clone();
        second.lyrics_mut().clear();
        let (kept, moved) = share(note.articulations());
        *first.articulations_mut() = kept;
        *second.articulations_mut() = moved;
        let (kept, moved) = split_expressions(note.expressions());
        *first.expressions_mut() = kept;
        *second.expressions_mut() = moved;
        first.set_duration(first_length.clone());
        second.set_duration(second_length.clone());
        let closing = split_tie(&mut first);
        second.set_tie(Some(Tie::new(closing)));
        hide_tied_accidental(&first, &mut second);
        (first, second)
    };
    match element {
        StreamElement::Note(note) => {
            let (first, second) = split_note(note);
            Ok((first.into(), second.into()))
        }
        StreamElement::Unpitched(stroke) => {
            let (first_note, second_note) = split_note(stroke.written());
            let mut first = stroke.clone();
            let mut second = stroke.clone();
            *first.written_mut() = first_note;
            *second.written_mut() = second_note;
            Ok((first.into(), second.into()))
        }
        StreamElement::Chord(chord) => {
            let mut first = chord.clone();
            let mut second = chord.clone();
            let (kept, moved) = share(chord.articulations());
            *first.articulations_mut() = kept;
            *second.articulations_mut() = moved;
            let (kept, moved) = split_expressions(chord.expressions());
            *first.expressions_mut() = kept;
            *second.expressions_mut() = moved;
            first.set_duration(first_length);
            second.set_duration(second_length);
            // A chord's lyrics are kept on its first note.
            if let Some(singer) = second.notes_mut().first_mut() {
                singer.lyrics_mut().clear();
            }
            for (one, other) in first.notes_mut().iter_mut().zip(second.notes_mut()) {
                let closing = split_tie(one);
                other.set_tie(Some(Tie::new(closing)));
                hide_tied_accidental(one, other);
            }
            Ok((first.into(), second.into()))
        }
        StreamElement::PercussionChord(chord) => {
            let mut first = chord.clone();
            let mut second = chord.clone();
            let (kept, moved) = split_expressions(chord.written().expressions());
            *first.written_mut().expressions_mut() = kept;
            *second.written_mut().expressions_mut() = moved;
            first.written_mut().set_duration(first_length);
            second.written_mut().set_duration(second_length);
            Ok((first.into(), second.into()))
        }
        StreamElement::Rest(rest) => {
            let mut first = rest.clone();
            let mut second = rest.clone();
            second.lyrics_mut().clear();
            let (kept, moved) = split_expressions(rest.expressions());
            *first.expressions_mut() = kept;
            *second.expressions_mut() = moved;
            first.set_duration(first_length);
            second.set_duration(second_length);
            Ok((first.into(), second.into()))
        }
        _ => Err(Error::Duration(
            "only a note, a chord or a rest is cut at a bar".to_string(),
        )),
    }
}

#[cfg(test)]
#[path = "../../tests/makenotation/mod.rs"]
mod tests;
