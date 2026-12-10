use crate::articulations::Articulation;
use crate::defaults::{FloatType, IntegerType};
use crate::duration::Duration;
use crate::error::Result;
use crate::expressions::Expression;
use crate::instrument::Instrument;
use crate::interval::Interval;
use crate::notation::{Beams, Lyric, NoteSize, Notehead, StemDirection, Tie, verses};
use crate::pitch::Pitch;
use crate::volume::Volume;

use std::fmt::{Display, Formatter};
use std::str::FromStr;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A pitched note.
#[must_use]
pub struct Note {
    pub(crate) pitch: Pitch,
    duration: Option<Duration>,
    #[cfg_attr(feature = "serde", serde(default))]
    notation: Notation,
}

/// The notation a note carries besides its pitch and duration: how it is
/// tied, drawn, stemmed, coloured, sung and sounded.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
struct Notation {
    tie: Option<Tie>,
    notehead: Notehead,
    notehead_fill: Option<bool>,
    notehead_parenthesis: bool,
    stem_direction: StemDirection,
    color: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    size: Option<NoteSize>,
    volume: Option<Volume>,
    lyrics: Vec<Lyric>,
    beams: Beams,
    /// Boxed: an instrument is large and most notes carry none.
    stored_instrument: Option<Box<Instrument>>,
    expressions: Vec<Expression>,
    articulations: Vec<Articulation>,
    hidden: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    id: Option<String>,
    /// The tick a MIDI file starts it on, before it is quantized: what
    /// music21 keeps as `editorial.midiTickStart`.
    #[cfg_attr(feature = "serde", serde(default))]
    midi_tick_start: crate::display::Drawn<Option<u64>>,
    /// How far quantizing moved its offset and its length: music21's
    /// `editorial.offsetQuantizationError` and
    /// `quarterLengthQuantizationError`.
    #[cfg_attr(feature = "serde", serde(default))]
    quantization_errors: crate::display::Drawn<(Option<FloatType>, Option<FloatType>)>,
}

impl Note {
    /// Builds a note from a pitch name such as `"C#4"` or `"E-"`.
    pub fn from_name(name: impl AsRef<str>) -> Result<Self> {
        Pitch::from_name(name).map(Self::from_pitch)
    }

    /// Builds a note from a pitch-space number, where 60 is middle C.
    pub fn from_number(number: FloatType) -> Result<Self> {
        Pitch::from_number(number).map(Self::from_pitch)
    }

    /// Builds a note from an existing [`Pitch`].
    pub fn from_pitch(pitch: Pitch) -> Self {
        Self {
            pitch,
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

    /// Returns the pitch name without an octave, such as `"C#"` or `"E-"`.
    pub fn pitch_name(&self) -> String {
        self.pitch.name()
    }

    /// Returns the pitch name with an octave when one is set.
    pub fn pitch_name_with_octave(&self) -> String {
        self.pitch.name_with_octave()
    }

    /// The pitch's step letter.
    pub fn step(&self) -> char {
        self.pitch.step().as_char()
    }

    /// The pitch's octave, if it has one.
    pub fn octave(&self) -> crate::defaults::Octave {
        self.pitch.octave()
    }

    /// The note's one pitch as a list, the shape a chord's `pitches` has.
    pub fn pitches(&self) -> Vec<Pitch> {
        vec![self.pitch.clone()]
    }

    /// music21's `fullName`: `E-flat in octave 4 Quarter Note`, with the
    /// duration's name left out when the note has none.
    pub fn full_name(&self) -> String {
        match self.duration.as_ref() {
            Some(duration) => format!("{} {} Note", self.pitch.full_name(), duration.full_name()),
            None => format!("{} Note", self.pitch.full_name()),
        }
    }

    /// Returns the note duration when one has been assigned.
    pub fn duration(&self) -> Option<&Duration> {
        self.duration.as_ref()
    }

    /// Assigns a duration to the note.
    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = Some(duration);
    }

    /// Returns a copy of this note with the supplied duration.
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.set_duration(duration);
        self
    }

    /// This note as a grace note: written as it is, sounding for no time,
    /// music21's `getGrace`. A grace note is slashed and takes no time, and
    /// an `appoggiatura` is unslashed and takes its time from the note it
    /// leans on.
    ///
    /// ```
    /// use music21::{Duration, DurationType, Note};
    ///
    /// let note = Note::from_name("G4")?.with_duration(Duration::half());
    /// let grace = note.grace_note(false);
    /// let duration = grace.duration().unwrap();
    /// assert_eq!(duration.quarter_length(), 0.0);
    /// assert_eq!(duration.components(), [(DurationType::Half, 0)]);
    /// assert!(duration.grace().unwrap().slash());
    /// assert!(!note.grace_note(true).duration().unwrap().grace().unwrap().slash());
    /// # Ok::<(), music21::Error>(())
    /// ```
    pub fn grace_note(&self, appoggiatura: bool) -> Self {
        let written = self.duration.clone().unwrap_or_default();
        self.clone()
            .with_duration(written.grace_duration_as(appoggiatura))
    }

    /// Returns this note transposed by the interval, keeping everything but
    /// its pitch.
    pub fn transpose(&self, interval: &Interval) -> Result<Self> {
        Ok(Self {
            pitch: interval.transpose_pitch(&self.pitch)?,
            duration: self.duration.clone(),
            notation: self.notation.clone(),
        })
    }

    // ---- notation --------------------------------------------------------

    /// The beams joining this note's flags to its neighbours': music21's
    /// `beams`.
    pub fn beams(&self) -> &Beams {
        &self.notation.beams
    }

    /// The same, to be changed.
    pub fn beams_mut(&mut self) -> &mut Beams {
        &mut self.notation.beams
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

    /// The shape the note head is drawn with.
    pub fn notehead(&self) -> Notehead {
        self.notation.notehead
    }

    /// Sets the shape the note head is drawn with.
    pub fn set_notehead(&mut self, notehead: Notehead) {
        self.notation.notehead = notehead;
    }

    /// Whether the note head is filled in: `Some(true)` filled,
    /// `Some(false)` hollow, `None` to let the duration decide, which is
    /// music21's default.
    pub fn notehead_fill(&self) -> Option<bool> {
        self.notation.notehead_fill
    }

    /// Sets whether the note head is filled in.
    pub fn set_notehead_fill(&mut self, fill: Option<bool>) {
        self.notation.notehead_fill = fill;
    }

    /// Whether the note head is written in parentheses.
    pub fn notehead_parenthesis(&self) -> bool {
        self.notation.notehead_parenthesis
    }

    /// Sets whether the note head is written in parentheses.
    pub fn set_notehead_parenthesis(&mut self, parenthesis: bool) {
        self.notation.notehead_parenthesis = parenthesis;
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

    /// How large the note is drawn, where a score says: music21 keeps this
    /// on the note's style as `noteSize`.
    pub fn size(&self) -> Option<NoteSize> {
        self.notation.size
    }

    /// Says how large the note is drawn.
    pub fn set_size(&mut self, size: Option<NoteSize>) {
        self.notation.size = size;
    }

    /// How loud the note is. music21 makes a volume on first access, so this
    /// answers a default one for a note nobody has marked; see
    /// [`Self::has_volume_information`] to tell the two apart.
    pub fn volume(&self) -> Volume {
        self.notation.volume.clone().unwrap_or_default()
    }

    /// Sets how loud the note is, or clears it.
    pub fn set_volume(&mut self, volume: Option<Volume>) {
        self.notation.volume = volume;
    }

    /// The instrument this one note is played on, over whichever is in force
    /// where it stands: music21's `storedInstrument`.
    pub fn stored_instrument(&self) -> Option<&Instrument> {
        self.notation.stored_instrument.as_deref()
    }

    /// Sets the instrument this one note is played on, or clears it.
    pub fn set_stored_instrument(&mut self, instrument: Option<Instrument>) {
        self.notation.stored_instrument = instrument.map(Box::new);
    }

    /// The instrument that plays this note, as far as the note itself can
    /// say: music21's `getInstrument`, whose search of the streams around a
    /// note is a question for whoever holds the stream.
    pub fn instrument(&self) -> Option<&Instrument> {
        self.stored_instrument()
    }

    /// Whether a volume was ever set on this note: music21's
    /// `hasVolumeInformation`, which asks only whether the object is there
    /// and not whether a velocity was written on it, so a bare
    /// `Volume::new()` set on a note counts.
    pub fn has_volume_information(&self) -> bool {
        self.notation.volume.is_some()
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

    /// The name the note is known by, where it has been given one:
    /// music21's `id`, when that is a name and not a number of its own
    /// making.
    pub fn id(&self) -> Option<&str> {
        self.notation.id.as_deref()
    }

    /// Names the note, or takes its name away.
    pub fn set_id(&mut self, id: Option<String>) {
        self.notation.id = id;
    }

    /// The tick a MIDI file starts the note on: music21's
    /// `editorial.midiTickStart`.
    pub fn midi_tick_start(&self) -> Option<u64> {
        self.notation.midi_tick_start.0
    }

    /// Says which tick a MIDI file starts the note on.
    pub fn set_midi_tick_start(&mut self, tick: Option<u64>) {
        self.notation.midi_tick_start.0 = tick;
    }

    /// How far quantizing moved the note's offset and its length, where it
    /// moved them: music21's `editorial.offsetQuantizationError` and
    /// `quarterLengthQuantizationError`.
    pub fn quantization_errors(&self) -> (Option<FloatType>, Option<FloatType>) {
        self.notation.quantization_errors.0
    }

    /// Says how far quantizing moved the note.
    pub fn set_quantization_errors(&mut self, errors: (Option<FloatType>, Option<FloatType>)) {
        self.notation.quantization_errors.0 = errors;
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

    /// The text of the first verse, with the hyphens of every further verse
    /// joined by newlines: music21's `lyric`.
    pub fn lyric(&self) -> Option<String> {
        verses::joined(&self.notation.lyrics)
    }

    /// Replaces every lyric with one verse of text, or clears them with
    /// `None`. Newlines start further verses, and hyphens say where each
    /// syllable falls in its word: music21's `lyric` setter.
    pub fn set_lyric(&mut self, lyric: Option<&str>) -> Result<()> {
        verses::set(&mut self.notation.lyrics, lyric);
        Ok(())
    }

    /// Adds a syllable as a verse: music21's `addLyric`.
    ///
    /// With no `number` it becomes the next verse. With one, it *replaces*
    /// the text of the verse already carrying that number — leaving where
    /// that syllable falls in its word alone, as music21's plain text
    /// assignment does — and only becomes a new verse when no verse has it.
    /// Hyphens in the text say where the syllable falls in its word unless
    /// `apply_raw` is set, which takes the text as written.
    pub fn add_lyric(
        &mut self,
        text: &str,
        number: Option<IntegerType>,
        apply_raw: bool,
    ) -> Result<()> {
        verses::add(&mut self.notation.lyrics, text, number, apply_raw);
        Ok(())
    }

    /// Puts a syllable in front of the verse at `index`, moving the verses
    /// from there on down a line: music21's `insertLyric`.
    ///
    /// An index past the end appends, as inserting into a list does.
    pub fn insert_lyric(&mut self, text: &str, index: usize, apply_raw: bool) -> Result<()> {
        verses::insert(&mut self.notation.lyrics, text, index, apply_raw);
        Ok(())
    }
}

impl FromStr for Note {
    type Err = crate::error::Error;

    fn from_str(value: &str) -> Result<Self> {
        Self::from_name(value)
    }
}

impl TryFrom<&str> for Note {
    type Error = crate::error::Error;

    fn try_from(value: &str) -> Result<Self> {
        Self::from_name(value)
    }
}

impl TryFrom<String> for Note {
    type Error = crate::error::Error;

    fn try_from(value: String) -> Result<Self> {
        Self::from_name(value)
    }
}

impl From<Pitch> for Note {
    fn from(value: Pitch) -> Self {
        Self::from_pitch(value)
    }
}

impl From<&Pitch> for Note {
    fn from(value: &Pitch) -> Self {
        Self::from_pitch(value.clone())
    }
}

impl TryFrom<IntegerType> for Note {
    type Error = crate::error::Error;

    fn try_from(value: IntegerType) -> Result<Self> {
        Self::from_number(value as FloatType)
    }
}

impl Display for Note {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.pitch_name_with_octave())
    }
}

/// Converts a single note-like value into a [`Note`].
///
/// This is useful when constructing vectors or other collections that are
/// later passed to APIs such as `Chord::new`.
pub trait IntoNote {
    /// Whether this value came from an integer pitch class or MIDI-like number.
    const FROM_INTEGER_PITCH: bool = false;

    /// Converts the value into a note.
    fn try_into_note(self) -> Result<Note>;
}

impl IntoNote for Note {
    fn try_into_note(self) -> Result<Note> {
        Ok(self)
    }
}

impl IntoNote for &Note {
    fn try_into_note(self) -> Result<Note> {
        Ok(self.clone())
    }
}

impl IntoNote for Pitch {
    fn try_into_note(self) -> Result<Note> {
        Ok(Note::from_pitch(self))
    }
}

impl IntoNote for &Pitch {
    fn try_into_note(self) -> Result<Note> {
        Ok(Note::from_pitch(self.clone()))
    }
}

impl IntoNote for String {
    fn try_into_note(self) -> Result<Note> {
        Note::from_name(self)
    }
}

impl IntoNote for &String {
    fn try_into_note(self) -> Result<Note> {
        Note::from_name(self.as_str())
    }
}

impl IntoNote for &str {
    fn try_into_note(self) -> Result<Note> {
        Note::from_name(self)
    }
}

impl IntoNote for IntegerType {
    const FROM_INTEGER_PITCH: bool = true;

    fn try_into_note(self) -> Result<Note> {
        Note::from_number(self as FloatType)
    }
}
