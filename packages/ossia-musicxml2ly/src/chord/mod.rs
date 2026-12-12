//! A group of notes sharing a duration and engraving marks.
use crate::duration::Duration;
use crate::notation::{Beams, Lyric, StemDirection, Tie};
use crate::note::Note;

mod notation;

#[derive(Clone, Debug, Default)]
pub struct Chord {
    notes: Vec<Note>,
    duration: Option<Duration>,
    stem_direction: StemDirection,
    beams: Beams,
    expressions: Vec<crate::expressions::Expression>,
    articulations: Vec<crate::articulations::Articulation>,
}

impl Chord {
    pub fn new(notes: Vec<Note>) -> Self {
        Self {
            notes,
            ..Self::default()
        }
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn notes_mut(&mut self) -> &mut [Note] {
        &mut self.notes
    }

    pub fn duration(&self) -> Option<&Duration> {
        self.duration.as_ref()
    }

    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = Some(duration);
    }
}
