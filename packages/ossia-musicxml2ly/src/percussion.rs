//! Notes with no pitch: music21's `note.Unpitched` and
//! `percussion.PercussionChord`.
//!
//! A drum stroke is written on a staff line without sounding that line's
//! pitch. What it keeps is where it is *displayed* -- a step and an octave,
//! read as if the staff were in treble clef -- and everything a written note
//! has besides a pitch: a length, a stem, a notehead, beams.

use crate::chord::Chord;
use crate::defaults::IntegerType;
use crate::duration::Duration;
use crate::error::Result;
use crate::instrument::Instrument;
use crate::note::Note;
use crate::pitch::Pitch;

/// A note with no pitch, as a drum stroke: music21's `note.Unpitched`.
#[derive(Clone, Debug)]
#[must_use]
pub struct Unpitched {
    /// A note standing where this one is displayed, carrying everything
    /// written about it.
    written: Note,
}

impl Default for Unpitched {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for Unpitched {
    /// Where they are displayed, what plays them and how long they last,
    /// as music21 compares them.
    fn eq(&self, other: &Self) -> bool {
        self.display_name() == other.display_name()
            && self.stored_instrument() == other.stored_instrument()
            && self.duration() == other.duration()
    }
}

impl Unpitched {
    /// A stroke displayed on the middle line, `B4`, which is where music21
    /// puts one that says nothing.
    pub fn new() -> Self {
        Self::from_display_name("B4").expect("B4 is a pitch name")
    }

    /// A stroke displayed where this pitch would stand in treble clef. An
    /// accidental in the name is dropped, since a display position has
    /// none, and a name with no octave is displayed in the fourth.
    pub fn from_display_name(name: &str) -> Result<Self> {
        let named = Pitch::from_name(name)?;
        Self::displayed_at(named.step().as_char(), named.implicit_octave())
    }

    /// A stroke displayed at this step and octave.
    pub fn displayed_at(step: char, octave: IntegerType) -> Result<Self> {
        Ok(Self {
            written: Note::from_name(format!("{step}{octave}"))?,
        })
    }

    /// Where it is displayed, as a name: music21's `displayName`.
    pub fn display_name(&self) -> String {
        self.written.pitch().name_with_octave()
    }

    /// How long it lasts, where that has been said.
    pub fn duration(&self) -> Option<&Duration> {
        self.written.duration()
    }

    /// The instrument that plays it, where one is kept on the stroke itself:
    /// music21's `storedInstrument`.
    pub fn stored_instrument(&self) -> Option<&Instrument> {
        self.written.stored_instrument()
    }

    /// Everything written about the stroke -- its length, stem, notehead,
    /// beams, tie, lyrics, expressions -- as a note standing where it is
    /// displayed. The note's pitch is that position and nothing sounds it.
    pub fn written(&self) -> &Note {
        &self.written
    }

    /// What is written about the stroke, for editing. Changing the pitch
    /// moves where it is displayed.
    pub fn written_mut(&mut self) -> &mut Note {
        &mut self.written
    }
}

/// One member of a percussion chord: a stroke, or a note with a pitch.
#[derive(Clone, Debug)]
pub enum PercussionNote {
    /// A stroke with no pitch.
    Unpitched(Unpitched),
    /// A note with a pitch, as a timpani's or a glockenspiel's.
    Note(Note),
}

impl From<Unpitched> for PercussionNote {
    fn from(value: Unpitched) -> Self {
        Self::Unpitched(value)
    }
}

impl From<Note> for PercussionNote {
    fn from(value: Note) -> Self {
        Self::Note(value)
    }
}

/// Several strokes at once, as a hi-hat over a bass drum: music21's
/// `percussion.PercussionChord`.
///
/// It is not a harmony and answers none of a chord's harmonic questions;
/// its members stay in the order given.
#[derive(Clone, Debug)]
#[must_use]
pub struct PercussionChord {
    /// The members as written notes, a stroke standing where it is
    /// displayed, with what is written of the chord as a whole.
    written: Chord,
}

impl PercussionChord {
    /// A chord of these members, in this order.
    pub fn new(members: Vec<PercussionNote>) -> Self {
        let notes: Vec<Note> = members
            .into_iter()
            .map(|member| match member {
                PercussionNote::Unpitched(stroke) => stroke.written,
                PercussionNote::Note(note) => note,
            })
            .collect();
        Self {
            written: Chord::new(notes),
        }
    }

    /// How long it lasts, where that has been said.
    pub fn duration(&self) -> Option<&Duration> {
        self.written.duration()
    }

    /// Everything written about the chord as a whole -- its length, stem,
    /// beams, expressions -- and about each member, as a chord of notes
    /// standing where the members are displayed. It is a carrier of
    /// notation: its harmony means nothing.
    pub fn written(&self) -> &Chord {
        &self.written
    }

    /// What is written about the chord, for editing. Adding or removing
    /// notes here is not supported: build a new chord instead.
    pub fn written_mut(&mut self) -> &mut Chord {
        &mut self.written
    }
}

#[cfg(test)]
#[path = "../tests/percussion.rs"]
mod tests;
