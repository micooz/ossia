use crate::articulations::Articulation;
use crate::duration::Duration;
use crate::error::Result;
use crate::expressions::Expression;
use crate::instrument::Instrument;
use crate::notation::{Beams, Lyric, NoteSize, Notehead, StemDirection, Tie};
use crate::pitch::Pitch;
use crate::volume::Volume;
use std::sync::Arc;

#[derive(Clone, Debug)]
/// Written notation for a pitch or an unpitched staff position.
#[must_use]
pub struct Note {
    pub(crate) pitch: Pitch,
    pub(crate) written_ties: WrittenTies,
    pub(crate) no_spacing: bool,
    pub(crate) drum: Option<ossia_types::DrumSound>,
    duration: Option<Duration>,
    notation: Notation,
}

/// Graphic endpoints independent of the sounding tie on a note.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WrittenTies {
    pub start: Option<String>,
    pub stop: Option<String>,
    pub ring: bool,
    pub placement: Option<crate::notation::Placement>,
}

/// The notation a note carries besides its pitch and duration: how it is
/// tied, drawn, stemmed, coloured, sung and sounded.
#[derive(Clone, Debug, Default, PartialEq)]
struct Notation {
    tie: Option<Tie>,
    notehead: Notehead,
    notehead_fill: Option<bool>,
    notehead_parenthesis: bool,
    stem_direction: StemDirection,
    color: Option<String>,
    size: Option<NoteSize>,
    volume: Option<Volume>,
    lyrics: Vec<Lyric>,
    beams: Beams,
    /// Strokes with the same instrument ID share one declaration.
    stored_instrument: Option<Arc<Instrument>>,
    expressions: Vec<Expression>,
    articulations: Vec<Articulation>,
    hidden: bool,
}

impl Note {
    /// Builds a note from a pitch name such as `"C#4"` or `"E-"`.
    pub fn from_name(name: impl AsRef<str>) -> Result<Self> {
        Pitch::from_name(name).map(Self::from_pitch)
    }

    /// Builds a note from an existing [`Pitch`].
    pub fn from_pitch(pitch: Pitch) -> Self {
        Self {
            pitch,
            written_ties: WrittenTies::default(),
            no_spacing: false,
            drum: None,
            duration: None,
            notation: Notation::default(),
        }
    }

    /// Returns the note's pitch.
    pub fn pitch(&self) -> &Pitch {
        &self.pitch
    }

    /// Sets the note's pitch, keeping its duration and notation: music21's
    /// `Note.pitch` setter.
    pub fn set_pitch(&mut self, pitch: Pitch) {
        self.pitch = pitch;
    }

    /// Returns the note duration when one has been assigned.
    pub fn duration(&self) -> Option<&Duration> {
        self.duration.as_ref()
    }

    /// Assigns a duration to the note.
    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = Some(duration);
    }

    // ---- notation --------------------------------------------------------

    /// The beams joining this note's flags to its neighbours': music21's
    /// `beams`.
    pub fn beams(&self) -> &Beams {
        &self.notation.beams
    }

    /// Replaces the beams.
    pub fn set_beams(&mut self, beams: Beams) {
        self.notation.beams = beams;
    }

    /// The tie joining this note to its neighbours, if any.
    pub fn tie(&self) -> Option<&Tie> {
        self.notation.tie.as_ref()
    }

    /// Ties this note, or unties it with `None`.
    pub fn set_tie(&mut self, tie: Option<Tie>) {
        self.notation.tie = tie;
    }

    /// Sets the shape the note head is drawn with.
    pub fn set_notehead(&mut self, notehead: Notehead) {
        self.notation.notehead = notehead;
    }

    /// Sets whether the note head is filled in.
    pub fn set_notehead_fill(&mut self, fill: Option<bool>) {
        self.notation.notehead_fill = fill;
    }

    /// Sets whether the note head is written in parentheses.
    pub fn set_notehead_parenthesis(&mut self, parenthesis: bool) {
        self.notation.notehead_parenthesis = parenthesis;
    }

    /// Whether to parenthesize this individual notehead.
    pub(crate) fn parenthesized(&self) -> bool {
        self.notation.notehead_parenthesis
    }

    /// Which way the stem points.
    pub fn stem_direction(&self) -> StemDirection {
        self.notation.stem_direction
    }

    /// Sets which way the stem points.
    pub fn set_stem_direction(&mut self, direction: StemDirection) {
        self.notation.stem_direction = direction;
    }

    /// The colour the note is written in, if one was said: music21 keeps
    /// this on the note's style.
    pub fn color(&self) -> Option<&str> {
        self.notation.color.as_deref()
    }

    /// Sets the colour the note is written in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.notation.color = color;
    }

    /// Says how large the note is drawn.
    pub fn set_size(&mut self, size: Option<NoteSize>) {
        self.notation.size = size;
    }

    /// Sets how loud the note is, or clears it.
    pub fn set_volume(&mut self, volume: Option<Volume>) {
        self.notation.volume = volume;
    }

    pub(crate) fn set_stored_instrument(&mut self, instrument: Arc<Instrument>) {
        self.notation.stored_instrument = Some(instrument);
    }

    pub(crate) fn notehead(&self) -> Notehead {
        self.notation.notehead
    }

    /// The instrument this one note is played on, over whichever is in force
    /// where it stands: music21's `storedInstrument`.
    pub fn stored_instrument(&self) -> Option<&Instrument> {
        self.notation.stored_instrument.as_deref()
    }

    /// The fermatas, ornaments and other marks written on the note:
    /// music21's `expressions`.
    pub fn expressions(&self) -> &[Expression] {
        &self.notation.expressions
    }

    /// The same, to be changed.
    pub fn expressions_mut(&mut self) -> &mut Vec<Expression> {
        &mut self.notation.expressions
    }

    /// Whether it is left off the printed page, keeping its place and its
    /// time: music21's `style.hideObjectOnPrint`, which a score uses for a
    /// rest that only fills out a voice.
    pub fn hidden(&self) -> bool {
        self.notation.hidden
    }

    /// Says whether it is left off the printed page.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.notation.hidden = hidden;
    }

    /// How the note is played: its accents, staccatos, bowings and
    /// fingerings, music21's `articulations`.
    pub fn articulations(&self) -> &[Articulation] {
        &self.notation.articulations
    }

    /// The same, to be changed.
    pub fn articulations_mut(&mut self) -> &mut Vec<Articulation> {
        &mut self.notation.articulations
    }

    /// The syllables sung on this note, one per verse.
    pub fn lyrics(&self) -> &[Lyric] {
        &self.notation.lyrics
    }

    /// The syllables sung on this note, for editing in place.
    pub fn lyrics_mut(&mut self) -> &mut Vec<Lyric> {
        &mut self.notation.lyrics
    }
}

#[cfg(test)]
#[path = "../../tests/note/mod.rs"]
mod tests;
