use crate::articulations::Articulation;
use crate::defaults::IntegerType;
use crate::duration::Duration;
use crate::expressions::Expression;
use crate::notation::Lyric;

/// What a rest says of its measure: music21's `fullMeasure`, which is
/// `True`, `False`, `'auto'` or `'always'`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FullMeasure {
    /// music21's `'auto'`: a whole-measure rest where it fills its measure.
    #[default]
    Auto,
    /// music21's `True`: it stands for its whole measure. Braille writes it
    /// as a measure rest whatever its length.
    Yes,
}

/// A silent musical event with a duration.
///
/// A rest may still carry words: a syllable written under a rest is how a
/// score says a line is spoken there, or how a verse number sits at the start
/// of a phrase that opens on a rest. music21 writes the lyric methods once on
/// `GeneralNote`, and a rest has them as a note does.
///
/// Two rests are equal when they last as long; what is written under them
/// does not count, as it does not in music21.
#[derive(Clone, Debug)]
#[must_use]
pub struct Rest {
    duration: Duration,
    lyrics: Vec<Lyric>,
    hidden: bool,
    expressions: Vec<Expression>,
    articulations: Vec<Articulation>,
    step_shift: IntegerType,
    size: Option<crate::notation::NoteSize>,
    tie: Option<crate::notation::Tie>,
    full_measure: FullMeasure,
    color: Option<String>,
}

impl PartialEq for Rest {
    fn eq(&self, other: &Self) -> bool {
        self.duration == other.duration
    }
}

impl Rest {
    /// Creates a rest with the supplied duration.
    pub fn new(duration: Duration) -> Self {
        Self {
            duration,
            lyrics: Vec::new(),
            hidden: false,
            expressions: Vec::new(),
            articulations: Vec::new(),
            step_shift: 0,
            size: None,
            tie: None,
            full_measure: FullMeasure::Auto,
            color: None,
        }
    }

    pub(crate) fn is_full_measure(&self) -> bool {
        self.full_measure == FullMeasure::Yes
    }

    /// Says what the rest says of its measure.
    pub fn set_full_measure(&mut self, full_measure: FullMeasure) {
        self.full_measure = full_measure;
    }

    /// The tie written on the rest, which music21 lets a rest carry and a
    /// score now and then writes.
    pub fn tie(&self) -> Option<&crate::notation::Tie> {
        self.tie.as_ref()
    }

    /// Sets the colour the rest is written in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.color = color;
    }

    /// Says how large the rest is drawn.
    pub fn set_size(&mut self, size: Option<crate::notation::NoteSize>) {
        self.size = size;
    }

    /// Says how many staff steps from the middle line it is drawn.
    pub fn set_step_shift(&mut self, shift: IntegerType) {
        self.step_shift = shift;
    }

    /// The fermatas and other marks written over the rest: music21's
    /// `expressions`, which a rest has as a note does.
    pub fn expressions(&self) -> &[Expression] {
        &self.expressions
    }

    /// The same, to be changed.
    pub fn expressions_mut(&mut self) -> &mut Vec<Expression> {
        &mut self.expressions
    }

    /// The same, to be changed.
    pub fn articulations_mut(&mut self) -> &mut Vec<Articulation> {
        &mut self.articulations
    }

    /// Whether it is left off the printed page, keeping its place and its
    /// time: music21's `style.hideObjectOnPrint`, which a score uses for a
    /// rest that only fills out a voice.
    pub fn hidden(&self) -> bool {
        self.hidden
    }

    /// Says whether it is left off the printed page.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    /// Returns the rest duration.
    pub fn duration(&self) -> &Duration {
        &self.duration
    }

    /// Updates the rest duration.
    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = duration;
    }

    /// The syllables written under the rest, for editing in place.
    pub fn lyrics_mut(&mut self) -> &mut Vec<Lyric> {
        &mut self.lyrics
    }
}

impl Default for Rest {
    fn default() -> Self {
        Self::new(Duration::default())
    }
}

impl From<Duration> for Rest {
    fn from(value: Duration) -> Self {
        Self::new(value)
    }
}

#[cfg(test)]
#[path = "../tests/rest.rs"]
mod tests;
