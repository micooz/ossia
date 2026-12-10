/// Guitar tuning and fingering helpers.
pub(crate) mod guitar;
pub(crate) mod root;
pub(crate) mod tables;

use crate::common::numbertools::ORDINALS;
use crate::defaults::{FloatType, IntegerType, UnsignedIntegerType};
use crate::duration::Duration;
use crate::error::Error;
use crate::error::Result;
use crate::interval::Interval;
use crate::key::Key;
use crate::key::keysignature::KeySignature;
use crate::notation::{Beams, Lyric, Notehead, StemDirection, Tie};
use crate::note::{IntoNote, Note};
use crate::pitch::{Pitch, PitchClass, PitchClassSpecifier};
use crate::volume::Volume;

pub(crate) use guitar::{GuitarFingering, GuitarTuning};

use num::integer::{gcd, lcm};
use std::fmt::{Display, Formatter};
use std::ops::Index;
use std::str::FromStr;
use std::sync::LazyLock;

mod names;
mod notation;
mod quality;
mod resolution;
mod setclass;

use quality::*;

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A collection of notes analyzed as one vertical sonority.
///
/// `Chord` accepts several note-like inputs, including whitespace-separated
/// pitch names, slices of pitches or notes, MIDI pitch numbers, vectors, and
/// `None` for an empty chord.
#[must_use]
pub struct Chord {
    notes: Vec<Note>,
    duration: Option<Duration>,
    /// The tick a MIDI file starts it on: music21's
    /// `editorial.midiTickStart`.
    #[cfg_attr(feature = "serde", serde(default))]
    midi_tick_start: crate::display::Drawn<Option<u64>>,
    /// How far quantizing moved its offset and its length: music21's
    /// `editorial.offsetQuantizationError` and
    /// `quarterLengthQuantizationError`.
    #[cfg_attr(feature = "serde", serde(default))]
    quantization_errors: crate::display::Drawn<(Option<FloatType>, Option<FloatType>)>,
    /// A volume for the chord as a whole, used when its notes carry none.
    #[cfg_attr(feature = "serde", serde(default))]
    volume: Option<Volume>,
    /// A colour for the chord as a whole, used when its notes carry none.
    #[cfg_attr(feature = "serde", serde(default))]
    color: Option<String>,
    /// The notation the chord carries in its own right, apart from its
    /// notes': music21 keeps these on `NotRest`, which a chord is, and a
    /// chord's are read independently of the notes inside it.
    #[cfg_attr(feature = "serde", serde(default))]
    notehead: Notehead,
    #[cfg_attr(feature = "serde", serde(default))]
    notehead_fill: Option<bool>,
    #[cfg_attr(feature = "serde", serde(default))]
    notehead_parenthesis: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    stem_direction: StemDirection,
    /// The beams joining the chord's flags to its neighbours'.
    #[cfg_attr(feature = "serde", serde(default))]
    beams: Beams,
    /// The instrument the chord is played on, over whichever is in force;
    /// boxed, since an instrument is large and most chords carry none.
    #[cfg_attr(feature = "serde", serde(default))]
    stored_instrument: Option<Box<crate::instrument::Instrument>>,
    /// A root the caller decided on, which wins over the one the pitches
    /// imply: music21's overridden root, for chords spelled oddly or with
    /// added notes.
    #[cfg_attr(feature = "serde", serde(default))]
    root_override: Option<Pitch>,
    /// A bass the caller decided on, which wins over the lowest pitch.
    #[cfg_attr(feature = "serde", serde(default))]
    bass_override: Option<Pitch>,
    /// An inversion the caller decided on, which wins over the one the
    /// bass and root imply: music21's `setInversion(n, transpose=False)`.
    #[cfg_attr(feature = "serde", serde(default))]
    inversion_override: Option<u8>,
    /// The fermatas, ornaments and arpeggios written on the chord as a
    /// whole.
    #[cfg_attr(feature = "serde", serde(default))]
    expressions: Vec<crate::expressions::Expression>,
    /// How the chord as a whole is played, fingerings one to a note.
    #[cfg_attr(feature = "serde", serde(default))]
    articulations: Vec<crate::articulations::Articulation>,
    /// The name the chord is known by, where a reader found one.
    #[cfg_attr(feature = "serde", serde(default))]
    id: Option<String>,
}

use crate::interval::constants::PERFECT_FIFTH_UP as PERFECT_FIFTH;

impl Index<usize> for Chord {
    type Output = Note;

    fn index(&self, index: usize) -> &Self::Output {
        &self.notes[index]
    }
}

impl IntoIterator for Chord {
    type Item = Note;
    type IntoIter = std::vec::IntoIter<Note>;

    fn into_iter(self) -> Self::IntoIter {
        self.notes.into_iter()
    }
}

impl<'a> IntoIterator for &'a Chord {
    type Item = &'a Note;
    type IntoIter = std::slice::Iter<'a, Note>;

    fn into_iter(self) -> Self::IntoIter {
        self.notes.iter()
    }
}

impl<'a> IntoIterator for &'a mut Chord {
    type Item = &'a mut Note;
    type IntoIter = std::slice::IterMut<'a, Note>;

    fn into_iter(self) -> Self::IntoIter {
        self.notes.iter_mut()
    }
}

impl FromStr for Chord {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<&str> for Chord {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<String> for Chord {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<&[Pitch]> for Chord {
    type Error = Error;

    fn try_from(value: &[Pitch]) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<&[Note]> for Chord {
    type Error = Error;

    fn try_from(value: &[Note]) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<&[IntegerType]> for Chord {
    type Error = Error;

    fn try_from(value: &[IntegerType]) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<&[&str]> for Chord {
    type Error = Error;

    fn try_from(value: &[&str]) -> Result<Self> {
        Self::new(value)
    }
}

impl TryFrom<&[String]> for Chord {
    type Error = Error;

    fn try_from(value: &[String]) -> Result<Self> {
        Self::new(value)
    }
}

impl Display for Chord {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.pitched_common_name())
    }
}

impl Chord {
    /// The tick a MIDI file starts the chord on: music21's
    /// `editorial.midiTickStart`.
    pub fn midi_tick_start(&self) -> Option<u64> {
        self.midi_tick_start.0
    }

    /// Says which tick a MIDI file starts the chord on.
    pub fn set_midi_tick_start(&mut self, tick: Option<u64>) {
        self.midi_tick_start.0 = tick;
    }

    /// How far quantizing moved the chord's offset and its length, where
    /// it moved them.
    pub fn quantization_errors(&self) -> (Option<FloatType>, Option<FloatType>) {
        self.quantization_errors.0
    }

    /// Says how far quantizing moved the chord.
    pub fn set_quantization_errors(&mut self, errors: (Option<FloatType>, Option<FloatType>)) {
        self.quantization_errors.0 = errors;
    }

    /// Builds a chord from any supported note collection.
    ///
    /// Empty inputs are valid: pass `""`, an empty vector or slice, or
    /// `Option::<&str>::None` to construct an empty chord.
    pub fn new<T>(notes: T) -> Result<Self>
    where
        T: IntoNotes,
    {
        Ok(Self {
            notes: notes.try_into_notes()?.into_iter().collect(),
            ..Self::empty()
        })
    }

    /// Builds an empty chord.
    pub fn empty() -> Self {
        Self {
            notes: Vec::new(),
            duration: None,
            midi_tick_start: crate::display::Drawn(None),
            quantization_errors: crate::display::Drawn((None, None)),
            volume: None,
            color: None,
            notehead: Notehead::default(),
            notehead_fill: None,
            notehead_parenthesis: false,
            stem_direction: StemDirection::default(),
            beams: Beams::default(),
            stored_instrument: None,
            root_override: None,
            bass_override: None,
            inversion_override: None,
            expressions: Vec::new(),
            articulations: Vec::new(),
            id: None,
        }
    }

    /// The name the chord is known by, where a reader found one: music21's
    /// `id`, from MEI's `xml:id`.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Names the chord, or takes its name away.
    pub fn set_id(&mut self, id: Option<String>) {
        self.id = id;
    }

    /// Returns a suggested standard-tuning guitar fingering.
    ///
    /// The fingering is a compact voicing on six-string guitar in
    /// E2-A2-D3-G3-B3-E4 tuning. It prefers shapes that cover all chord pitches,
    /// place the
    /// root in the bass when possible, avoid internal muted strings, and stay
    /// within a small fret span.
    pub fn guitar_fingering(&self) -> Option<GuitarFingering> {
        guitar::suggested_guitar_fingering(self)
    }

    /// Returns a suggested guitar fingering for the supplied tuning.
    ///
    /// The tuning strings must be ordered from low to high. Fingering generation
    /// uses exact pitch spaces, so both the chord pitches and open-string
    /// octaves affect the result.
    pub fn guitar_fingering_with_tuning(&self, tuning: &GuitarTuning) -> Option<GuitarFingering> {
        guitar::suggested_guitar_fingering_with_tuning(self, tuning)
    }

    /// Returns the distinct pitch classes in ascending order.
    pub fn pitch_classes(&self) -> Vec<u8> {
        self.ordered_pitch_classes()
    }

    /// Maps this chord's pitch classes to a reduced integer polyrhythm ratio.
    ///
    /// Pitch classes are measured from the inferred root when possible, or
    /// from the lowest pitch class otherwise. Each semitone offset is mapped
    /// to a compact just-intonation ratio and reduced to whole-number
    /// components.
    pub fn polyrhythm_components(&self) -> Vec<UnsignedIntegerType> {
        let pitch_classes = self.ordered_pitch_classes();
        if pitch_classes.is_empty() {
            return vec![1];
        }

        let root_pc = self
            .find_root_pitch()
            .map(root::pitch_class)
            .filter(|root_pc| pitch_classes.contains(root_pc))
            .unwrap_or(pitch_classes[0]);
        let mut offsets = pitch_classes
            .iter()
            .map(|pc| (*pc + 12 - root_pc) % 12)
            .collect::<Vec<_>>();
        offsets.sort_unstable();

        let ratios = offsets
            .into_iter()
            .map(Self::just_ratio_for_semitone)
            .collect::<Vec<_>>();
        let common_denominator = ratios
            .iter()
            .fold(1, |acc, (_, denominator)| lcm(acc, *denominator));
        let integers = ratios
            .iter()
            .map(|(numerator, denominator)| numerator * (common_denominator / denominator))
            .collect::<Vec<_>>();
        let divisor = integers.iter().copied().reduce(gcd).unwrap_or(1).max(1);

        integers.into_iter().map(|value| value / divisor).collect()
    }

    /// Returns [`Self::polyrhythm_components`] formatted as `a:b:c`.
    pub fn polyrhythm_ratio_string(&self) -> String {
        self.polyrhythm_components()
            .into_iter()
            .map(|component| component.to_string())
            .collect::<Vec<_>>()
            .join(":")
    }

    /// Adds pitches or notes to the end of the chord, as music21's
    /// `Chord.add` does. The chord is not re-sorted: the new notes sit after
    /// the ones already there.
    pub fn add<T>(&mut self, notes: T) -> Result<()>
    where
        T: IntoNotes,
    {
        self.notes.extend(notes.try_into_notes()?);
        Ok(())
    }

    /// Removes the first note whose pitch equals this one, as music21's
    /// `Chord.remove` does, and errors when the chord has no such pitch.
    pub fn remove(&mut self, pitch: &Pitch) -> Result<()> {
        let found = self.notes.iter().position(|note| &note.pitch == pitch);
        match found {
            Some(index) => {
                let _ = self.notes.remove(index);
                Ok(())
            }
            None => Err(Error::Chord("Chord.remove(x), x not in chord".to_string())),
        }
    }

    /// Removes the first note whose written pitch name matches, as music21's
    /// `Chord.remove` does with a string.
    pub fn remove_named(&mut self, name_with_octave: &str) -> Result<()> {
        let found = self
            .notes
            .iter()
            .position(|note| note.pitch.name_with_octave() == name_with_octave);
        match found {
            Some(index) => {
                let _ = self.notes.remove(index);
                Ok(())
            }
            None => Err(Error::Chord("Chord.remove(x), x not in chord".to_string())),
        }
    }

    /// Returns cloned pitches for every note in the chord, in input order.
    pub fn pitches(&self) -> Vec<Pitch> {
        self.notes.iter().map(|note| note.pitch.clone()).collect()
    }

    /// Borrows the pitches in input order.
    ///
    /// [`Chord::pitches`] is music21's accessor and clones each pitch; an
    /// `Accidental` owns two `String`s, so that is two allocations a pitch a
    /// caller that only reads them does not need.
    pub fn iter_pitches(&self) -> impl Iterator<Item = &Pitch> + '_ {
        self.notes.iter().map(|note| &note.pitch)
    }

    /// Returns the notes in input order.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// The notes in input order, for editing in place. This is how a note's
    /// notation is changed through the chord: `chord.notes_mut()[1]
    /// .set_notehead(Notehead::Diamond)`.
    pub fn notes_mut(&mut self) -> &mut [Note] {
        &mut self.notes
    }

    /// How many notes the chord holds: what `len(chord)` answers upstream.
    pub fn len(&self) -> usize {
        self.notes.len()
    }

    /// Whether the chord holds no notes at all.
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// The first note whose pitch equals this one: music21's per-note
    /// accessors take a pitch this way.
    pub fn note_for_pitch(&self, pitch: &Pitch) -> Option<&Note> {
        self.notes.iter().find(|note| &note.pitch == pitch)
    }

    /// The first note whose pitch equals this one, for editing in place.
    pub fn note_for_pitch_mut(&mut self, pitch: &Pitch) -> Option<&mut Note> {
        self.notes.iter_mut().find(|note| &note.pitch == pitch)
    }

    /// Returns the chord duration when one has been assigned.
    pub fn duration(&self) -> Option<&Duration> {
        self.duration.as_ref()
    }

    /// Assigns a duration to the chord.
    pub fn set_duration(&mut self, duration: Duration) {
        self.duration = Some(duration);
    }

    /// Returns a copy of this chord with the supplied duration.
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.set_duration(duration);
        self
    }

    /// Returns the inversion number the way music21 finds it: root position
    /// is `0`, and the number climbs with the chord step the bass sits on,
    /// so a bass on the seventh is `3`. `None` only for an empty chord.
    ///
    /// An inversion fixed with [`Self::set_inversion_override`] is the
    /// answer, whatever the notes say.
    pub fn inversion(&self) -> Option<u8> {
        if self.notes.is_empty() {
            return None;
        }
        if let Some(fixed) = self.inversion_override {
            return Some(fixed);
        }
        self.found_inversion()
    }

    /// The inversion the notes imply, ignoring any override.
    pub fn found_inversion(&self) -> Option<u8> {
        self.inversion_with_root(self.root()?)
    }

    /// The inversion a caller fixed with [`Self::set_inversion_override`],
    /// and nothing when none was.
    pub fn overridden_inversion(&self) -> Option<u8> {
        self.inversion_override
    }

    /// Fixes the inversion the chord reports without moving a note, or
    /// clears the override with `None`: music21's
    /// `setInversion(n, transpose=False)`, for a chord badly spelt or with a
    /// note added that is to be read in a given inversion all the same.
    ///
    /// ```
    /// use music21::Chord;
    ///
    /// let mut chord = Chord::new("C4 E4 G4")?;
    /// chord.set_inversion_override(Some(1));
    /// assert_eq!(chord.inversion(), Some(1));
    /// assert_eq!(chord.found_inversion(), Some(0));
    /// assert_eq!(chord.inversion_name()?, Some(6));
    /// # Ok::<(), music21::Error>(())
    /// ```
    pub fn set_inversion_override(&mut self, inversion: Option<u8>) {
        self.inversion_override = inversion;
    }

    /// The inversion the way [`Self::inversion`] counts it, but measured from a
    /// root the caller has decided on rather than the one the chord infers.
    pub(crate) fn inversion_with_root(&self, root: &Pitch) -> Option<u8> {
        let bass_to_root = diatonic_steps_above(self.bass()?, root);
        Some([0, 3, 6, 2, 5, 1, 4][usize::from(bass_to_root - 1)])
    }

    /// The figured-bass number music21's `inversionName` answers: `53`, `6`
    /// and `64` for a triad, `7`, `65`, `43` and `42` for a seventh. `None`
    /// when the chord has no inversion, and an error when it is neither a
    /// triad nor a seventh, as music21 raises there. For the words, see
    /// [`Self::inversion_text`].
    pub fn inversion_name(&self) -> Result<Option<IntegerType>> {
        // The root is found once and every question below is asked of it.
        let Some(root) = self.root() else {
            return Ok(None);
        };
        let Some(inversion) = self
            .inversion_override
            .or_else(|| self.inversion_with_root(root))
        else {
            return Ok(None);
        };
        self.inversion_name_from(root, IntegerType::from(inversion))
    }

    /// The figured-bass number for this chord standing in `inversion`,
    /// whatever inversion it is in: what [`Self::inversion_name`] answers
    /// once the inversion is known. An inversion of `-1` is music21's for
    /// none, and answers `None`; one past what a triad or a seventh has is
    /// an error, as music21 raises for an inversion fixed by hand.
    pub fn inversion_name_of(&self, inversion: IntegerType) -> Result<Option<IntegerType>> {
        let Some(root) = self.root() else {
            return Ok(None);
        };
        if inversion == -1 {
            return Ok(None);
        }
        self.inversion_name_from(root, inversion)
    }

    fn inversion_name_from(
        &self,
        root: &Pitch,
        inversion: IntegerType,
    ) -> Result<Option<IntegerType>> {
        let at = |names: &[IntegerType]| {
            usize::try_from(inversion)
                .ok()
                .and_then(|index| names.get(index))
                .copied()
        };
        // A seventh chord has a seventh, so having one is the whole test.
        if self.chord_step_from(7, root).is_some() {
            return at(&[7, 65, 43, 42]).map(Some).ok_or_else(|| {
                Error::Chord(format!("Not a normal inversion for a seventh: {inversion}"))
            });
        }
        if self.is_triad_from(root) {
            return at(&[53, 6, 64]).map(Some).ok_or_else(|| {
                Error::Chord(format!("Not a normal inversion for a triad: {inversion}"))
            });
        }
        Err(Error::Chord(
            "Not a triad or Seventh, cannot determine inversion.".to_string(),
        ))
    }

    /// Returns a copy with simplified enharmonic spellings.
    ///
    /// This mirrors music21's explicit enharmonic simplification workflow:
    /// construction stays side-effect free, and callers can request simpler
    /// spellings with an optional key-signature context.
    pub fn simplify_enharmonics(&self, key_context: Option<KeySignature>) -> Result<Self> {
        let mut chord = self.clone();
        chord.simplify_enharmonics_in_place(key_context)?;
        Ok(chord)
    }

    /// Simplifies this chord's pitch spellings in place.
    pub fn simplify_enharmonics_in_place(
        &mut self,
        key_context: Option<KeySignature>,
    ) -> Result<()> {
        match crate::pitch::simplify_multiple_enharmonics(&self.pitches(), None, key_context) {
            Ok(pitches) => {
                for (i, pitch) in pitches.iter().enumerate() {
                    if let Some(note) = self.notes.get_mut(i) {
                        note.pitch = pitch.clone();
                    }
                }
                Ok(())
            }
            Err(err) => Err(Error::Chord(format!(
                "simplifying multiple enharmonics failed because of {err}"
            ))),
        }
    }

    /// Returns the root, found the way music21's `Chord.root` finds it.
    pub fn root(&self) -> Option<&Pitch> {
        self.root_override
            .as_ref()
            .or_else(|| self.find_root_pitch())
    }

    /// The root the pitches imply, ignoring any override.
    pub fn found_root(&self) -> Option<&Pitch> {
        self.find_root_pitch()
    }

    /// Fixes the root the chord reports, or clears the override with `None`:
    /// music21's `root(newroot)`. The pitch need not be in the chord, which
    /// is the point of it for oddly spelled or added-note chords.
    pub fn set_root(&mut self, root: Option<Pitch>) {
        self.root_override = root;
    }

    /// Returns the lowest pitch, or the bass a caller fixed with
    /// [`Self::set_bass`].
    pub fn bass(&self) -> Option<&Pitch> {
        self.bass_override.as_ref().or_else(|| self.bass_pitch())
    }

    /// The lowest pitch, ignoring any override.
    pub fn found_bass(&self) -> Option<&Pitch> {
        self.bass_pitch()
    }

    /// The bass a caller fixed with [`Self::set_bass`], and nothing when
    /// none was.
    pub fn overridden_bass(&self) -> Option<&Pitch> {
        self.bass_override.as_ref()
    }

    /// The root a caller fixed with [`Self::set_root`], and nothing when
    /// none was.
    pub fn overridden_root(&self) -> Option<&Pitch> {
        self.root_override.as_ref()
    }

    /// Fixes the bass the chord reports, or clears the override with `None`:
    /// music21's `bass(newbass)`. A pitch the chord does not already carry is
    /// added below the others, as music21 adds it.
    pub fn set_bass(&mut self, bass: Option<Pitch>) {
        let Some(bass) = bass else {
            self.bass_override = None;
            return;
        };
        let known = self
            .notes
            .iter()
            .any(|note| note.pitch.name_with_octave() == bass.name_with_octave());
        if !known {
            self.notes.insert(0, Note::from_pitch(bass.clone()));
        }
        self.bass_override = Some(bass);
    }

    /// Rearranges the chord so it stands in the given inversion, raising the
    /// bass by octaves until it does: music21's `inversion(newInversion)`.
    /// An inversion or bass fixed by hand is forgotten, as music21 forgets
    /// them. An inversion the chord cannot reach is an error.
    pub fn set_inversion(&mut self, inversion: u8) -> Result<()> {
        self.bass_override = None;
        self.inversion_override = None;
        let mut runs = self.notes.len() + 2;
        while self.inversion() != Some(inversion) {
            if runs == 0 {
                return Err(Error::Chord(
                    "Could not invert chord: inversion may not exist".to_string(),
                ));
            }
            runs -= 1;
            let highest_ps = self
                .notes
                .iter()
                .map(|note| note.pitch.ps())
                .fold(FloatType::NEG_INFINITY, FloatType::max);
            let Some(bass_name) = self.bass().map(Pitch::name_with_octave) else {
                return Err(Error::Chord(
                    "Could not invert chord: inversion may not exist".to_string(),
                ));
            };
            let Some(index) = self
                .notes
                .iter()
                .position(|note| note.pitch.name_with_octave() == bass_name)
            else {
                return Err(Error::Chord(
                    "Could not invert chord: inversion may not exist".to_string(),
                ));
            };
            while self.notes[index].pitch.ps() < highest_ps {
                let octave = self.notes[index].pitch.implicit_octave();
                self.notes[index].pitch.octave_setter(Some(octave + 1));
            }
        }
        *self = self.sort_ascending();
        Ok(())
    }

    /// Returns a copy with every pitch brought within an octave above the
    /// bass, duplicates removed and the notes sorted, as music21's
    /// `closedPosition` does. `force_octave` moves the bass to that octave
    /// first, carrying the rest of the chord with it.
    pub fn closed_position(
        &self,
        force_octave: Option<IntegerType>,
        leave_redundant_pitches: bool,
    ) -> Self {
        let mut chord = self.clone();
        let Some(bass_index) = chord.bass_index() else {
            return chord;
        };
        let implicit_octave = crate::defaults::PITCH_OCTAVE as IntegerType;
        if let Some(force_octave) = force_octave {
            let bass_octave = chord.notes[bass_index]
                .pitch
                .octave()
                .unwrap_or(implicit_octave);
            let shift = force_octave - bass_octave;
            for note in &mut chord.notes {
                let octave = note.pitch.octave().unwrap_or(implicit_octave);
                note.pitch.octave_setter(Some(octave + shift));
            }
        }
        let bass_ps = chord.notes[bass_index].pitch.ps();
        let bass_number = root::diatonic_note_number(&chord.notes[bass_index].pitch);
        for note in &mut chord.notes {
            let mut octave = note.pitch.octave().unwrap_or(implicit_octave);
            note.pitch.octave_setter(Some(octave));
            while note.pitch.ps() >= bass_ps + 12.0 {
                octave -= 1;
                note.pitch.octave_setter(Some(octave));
            }
            if root::diatonic_note_number(&note.pitch) < bass_number {
                note.pitch.octave_setter(Some(octave + 1));
            }
        }
        if !leave_redundant_pitches {
            chord.retain_first_by(spelling_and_octave);
        }
        chord.sort_ascending_in_place();
        chord
    }

    /// The chord with duplicate pitches removed, and the pitches that went:
    /// music21's `removeRedundantPitches`, which hands back what it dropped.
    pub fn remove_redundant_pitches_reporting(&self) -> (Self, Vec<Pitch>) {
        self.reduced_reporting(spelling_and_octave)
    }

    /// The chord with pitches of the same name removed, and the ones that
    /// went: music21's `removeRedundantPitchNames`.
    pub fn remove_redundant_pitch_names_reporting(&self) -> (Self, Vec<Pitch>) {
        self.reduced_reporting(Pitch::name)
    }

    /// The chord with pitches of the same pitch class removed, and the ones
    /// that went: music21's `removeRedundantPitchClasses`.
    pub fn remove_redundant_pitch_classes_reporting(&self) -> (Self, Vec<Pitch>) {
        self.reduced_reporting(root::pitch_class)
    }

    fn reduced_reporting<K: PartialEq>(&self, key: impl Fn(&Pitch) -> K) -> (Self, Vec<Pitch>) {
        let mut kept = self.clone();
        let mut seen: Vec<K> = Vec::with_capacity(self.notes.len());
        let mut removed = Vec::new();
        kept.notes.retain(|note| {
            let candidate = key(&note.pitch);
            if seen.contains(&candidate) {
                removed.push(note.pitch.clone());
                false
            } else {
                seen.push(candidate);
                true
            }
        });
        (kept, removed)
    }

    /// Returns a copy keeping the first of every pitch that appears more than
    /// once with the same name and octave. `Bb1` and `B` in octave -1 are
    /// different pitches (music21 prints both `B-1`), and so are `C` with no
    /// octave of its own and `C4`.
    pub fn remove_redundant_pitches(&self) -> Self {
        let mut chord = self.clone();
        chord.retain_first_by(spelling_and_octave);
        chord
    }

    /// Returns a copy keeping the first of every pitch name, regardless of
    /// octave.
    pub fn remove_redundant_pitch_names(&self) -> Self {
        let mut chord = self.clone();
        chord.retain_first_by(Pitch::name);
        chord
    }

    /// Returns a copy keeping the first of every pitch class, so `C#` and
    /// `D-` count as one.
    pub fn remove_redundant_pitch_classes(&self) -> Self {
        let mut chord = self.clone();
        chord.retain_first_by(root::pitch_class);
        chord
    }

    /// Returns a copy sorted by staff position and then pitch space, so
    /// `F##` sorts below `G-`.
    pub fn sort_ascending(&self) -> Self {
        let mut chord = self.clone();
        chord.sort_ascending_in_place();
        chord
    }

    /// How many distinct pitch names the chord has, without writing any of
    /// them: two pitches share a name when they share a letter and an
    /// accidental, whatever octave each is in.
    ///
    /// music21 counts these to decide whether a chord is a triad, a seventh
    /// or a ninth, so a chord is asked constantly -- and a name is a
    /// `String`, so building the set cost an allocation a pitch and a tree
    /// besides. The walk is quadratic in the notes, which for a chord is a
    /// handful of comparisons of two characters and a modifier.
    pub(crate) fn unique_pitch_name_count(&self) -> usize {
        self.notes
            .iter()
            .enumerate()
            .filter(|(index, note)| {
                !self.notes[..*index]
                    .iter()
                    .any(|earlier| same_pitch_name(&earlier.pitch, &note.pitch))
            })
            .count()
    }

    /// Which note carries the bass [`Self::found_bass`] finds: the one
    /// written lowest, as music21's `bass()` reads it, so `E#4` is under
    /// `Fb4` though it sounds above.
    fn bass_index(&self) -> Option<usize> {
        let bass = self.bass_pitch()?;
        self.notes
            .iter()
            .position(|note| std::ptr::eq(&note.pitch, bass))
    }

    fn retain_first_by<K: PartialEq>(&mut self, key: impl Fn(&Pitch) -> K) {
        let mut seen: Vec<K> = Vec::with_capacity(self.notes.len());
        self.notes.retain(|note| {
            let candidate = key(&note.pitch);
            if seen.contains(&candidate) {
                false
            } else {
                seen.push(candidate);
                true
            }
        });
    }

    fn sort_ascending_in_place(&mut self) {
        let order = self.ascending_order();
        self.notes = order
            .iter()
            .map(|&index| self.notes[index].clone())
            .collect();
    }

    /// The indices of the notes, sorted by staff position and then pitch
    /// space, equal notes keeping their order.
    pub(crate) fn ascending_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.notes.len()).collect();
        order.sort_by(|&left, &right| {
            let (left, right) = (&self.notes[left].pitch, &self.notes[right].pitch);
            root::diatonic_note_number(left)
                .cmp(&root::diatonic_note_number(right))
                .then_with(|| {
                    left.ps()
                        .partial_cmp(&right.ps())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });
        order
    }

    /// Returns a copy with every note transposed by the interval.
    pub fn transpose(&self, interval: &Interval) -> Result<Self> {
        let mut chord = self.clone();
        for note in &mut chord.notes {
            note.pitch = interval.transpose_pitch(&note.pitch)?;
        }
        // A root or bass a caller fixed moves with the chord, as music21
        // moves it: a chord symbol carries its root as an override, and one
        // transposed up a semitone is a chord on the note above.
        if let Some(root) = &chord.root_override {
            chord.root_override = Some(interval.transpose_pitch(root)?);
        }
        if let Some(bass) = &chord.bass_override {
            chord.bass_override = Some(interval.transpose_pitch(bass)?);
        }
        Ok(chord)
    }

    /// Returns each pitch's degree in `scale` with the accidental that
    /// separates it from the scale's spelling, as music21's `scaleDegrees`
    /// does: `C E- G` in C major is `(1, None), (3, flat), (5, None)`. A pitch
    /// whose letter the scale lacks reports `(None, None)`.
    pub fn scale_degrees(
        &self,
        scale: &crate::scale::Scale,
    ) -> Result<Vec<(Option<usize>, Option<crate::pitch::Accidental>)>> {
        self.pitch_refs()
            .map(|pitch| match scale.degree_and_accidental_of(pitch) {
                Ok((degree, accidental)) => Ok((Some(degree), accidental)),
                Err(Error::Scale(_)) => Ok((None, None)),
                Err(error) => Err(error),
            })
            .collect()
    }

    fn bass_pitch(&self) -> Option<&Pitch> {
        root::bass_pitch(self.pitch_refs())
    }

    fn find_root_pitch(&self) -> Option<&Pitch> {
        root::find_root_pitch(self.pitch_refs())
    }

    fn pitch_refs(&self) -> impl Iterator<Item = &Pitch> {
        self.notes.iter().map(|note| &note.pitch)
    }

    fn just_ratio_for_semitone(offset: u8) -> (UnsignedIntegerType, UnsignedIntegerType) {
        const RATIOS: [(UnsignedIntegerType, UnsignedIntegerType); 12] = [
            (1, 1),
            (16, 15),
            (9, 8),
            (6, 5),
            (5, 4),
            (4, 3),
            (7, 5),
            (3, 2),
            (25, 16),
            (5, 3),
            (7, 4),
            (15, 8),
        ];
        RATIOS[offset as usize % 12]
    }
}

/// Whether two pitches are written with the same letter and accidental,
/// which is what having the same name is.
fn same_pitch_name(left: &Pitch, right: &Pitch) -> bool {
    left.step() == right.step() && left.accidental().modifier() == right.accidental().modifier()
}

/// Tries to convert a supported chord input into notes.
///
/// Implementations are provided for strings, slices, vectors, other chords,
/// integer pitch inputs, and `Option<T>`. `None` converts to an empty note list.
/// String and integer inputs can fail while constructing pitches or simplifying
/// enharmonics, so this trait stays explicitly fallible.
pub trait IntoNotes {
    /// Whether this input should be treated as integer-derived pitches.
    const FROM_INTEGER_PITCHES: bool = false;

    /// Iterator-like collection returned by the conversion.
    type Notes: IntoIterator<Item = Note>;

    /// Converts the input into notes.
    fn try_into_notes(self) -> Result<Self::Notes>;
}

impl<T> IntoNotes for Option<T>
where
    T: IntoNotes,
{
    const FROM_INTEGER_PITCHES: bool = T::FROM_INTEGER_PITCHES;

    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        match self {
            Some(notes) => Ok(notes.try_into_notes()?.into_iter().collect()),
            None => Ok(Vec::new()),
        }
    }
}

impl<T> IntoNotes for Vec<T>
where
    T: IntoNote,
{
    const FROM_INTEGER_PITCHES: bool = T::FROM_INTEGER_PITCH;

    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        let mut notes = self
            .into_iter()
            .map(IntoNote::try_into_note)
            .collect::<Result<Vec<_>>>()?;
        if Self::FROM_INTEGER_PITCHES {
            simplify_integer_notes(&mut notes)?;
        }
        Ok(notes)
    }
}

/// What `removeRedundantPitches` compares: the spelling and the octave as
/// music21 keeps them, not the printed `nameWithOctave`, which in music21
/// reads `B-1` for both B-flat 1 and B in octave -1, and the same for `C`
/// with and without an octave.
fn spelling_and_octave(pitch: &Pitch) -> (String, crate::defaults::Octave) {
    (pitch.name(), pitch.octave())
}

fn simplify_integer_notes(notes: &mut [Note]) -> Result<()> {
    if notes.is_empty() {
        return Ok(());
    }

    let pitches = notes
        .iter()
        .map(|note| note.pitch.clone())
        .collect::<Vec<_>>();
    for (note, pitch) in notes
        .iter_mut()
        .zip(crate::pitch::simplify_multiple_enharmonics(
            &pitches, None, None,
        )?)
    {
        note.pitch = pitch;
    }

    Ok(())
}

impl IntoNotes for &[Pitch] {
    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        Ok(self.iter().cloned().map(Note::from_pitch).collect())
    }
}

impl IntoNotes for &[Note] {
    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        Ok(self.to_vec())
    }
}

impl IntoNotes for &[Chord] {
    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        Ok(self.iter().flat_map(|chord| chord.notes.clone()).collect())
    }
}

impl IntoNotes for &[String] {
    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        self.iter()
            .map(|name| Note::from_name(name.as_str()))
            .collect::<Result<Vec<_>>>()
    }
}

impl IntoNotes for String {
    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        self.as_str().try_into_notes()
    }
}

impl IntoNotes for &[&str] {
    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        let mut vec = vec![];
        for str in self {
            vec.append(&mut str.try_into_notes()?);
        }
        Ok(vec)
    }
}

impl IntoNotes for &str {
    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        if self.trim().is_empty() {
            Ok(Vec::new())
        } else if self.contains(char::is_whitespace) {
            self.split_whitespace()
                .collect::<Vec<&str>>()
                .try_into_notes()
        } else {
            Ok(vec![Note::from_name(self)?])
        }
    }
}

impl IntoNotes for &[IntegerType] {
    const FROM_INTEGER_PITCHES: bool = true;

    type Notes = Vec<Note>;

    fn try_into_notes(self) -> Result<Self::Notes> {
        let mut notes = self
            .iter()
            .map(|number| Note::from_number(*number as FloatType))
            .collect::<Result<Vec<_>>>()?;
        simplify_integer_notes(&mut notes)?;
        Ok(notes)
    }
}

impl Chord {
    /// Returns music21's `inversionText`: `Root Position`, `First Inversion`
    /// and so on, or `Unknown Position` for an empty chord.
    pub fn inversion_text(&self) -> String {
        Self::inversion_text_of(self.inversion().map_or(-1, IntegerType::from))
    }

    /// music21's `inversionText` for a chord standing in `inversion`: `-1`,
    /// music21's for none, is `Unknown Position`, and so is an inversion
    /// fixed by hand past any ordinal.
    pub fn inversion_text_of(inversion: IntegerType) -> String {
        if inversion == 0 {
            return "Root Position".to_string();
        }
        match usize::try_from(inversion)
            .ok()
            .and_then(|index| ORDINALS.get(index))
        {
            Some(ordinal) => format!("{ordinal} Inversion"),
            None => "Unknown Position".to_string(),
        }
    }

    /// Returns the chord in closed position with every repeated step raised
    /// an octave, so an eight-note cluster spreads into a scale: music21's
    /// `semiClosedPosition`.
    pub fn semi_closed_position(
        &self,
        force_octave: Option<IntegerType>,
        leave_redundant_pitches: bool,
    ) -> Self {
        let mut chord = self.closed_position(force_octave, leave_redundant_pitches);
        let implicit_octave = crate::defaults::PITCH_OCTAVE as IntegerType;
        let mut remaining: Vec<usize> = (0..chord.notes.len()).collect();
        while !remaining.is_empty() {
            let mut used_steps = Vec::new();
            let mut still_clashing = Vec::new();
            for index in remaining {
                let pitch = &mut chord.notes[index].pitch;
                let step = root::diatonic_note_number(pitch).rem_euclid(7);
                if used_steps.contains(&step) {
                    let octave = pitch.octave().unwrap_or(implicit_octave) + 1;
                    pitch.octave_setter(Some(octave));
                    still_clashing.push(index);
                } else {
                    used_steps.push(step);
                }
            }
            remaining = still_clashing;
        }
        chord.sort_ascending_in_place();
        chord
    }

    /// Returns a copy sorted by pitch space alone, so enharmonic pairs keep
    /// their input order: music21's `sortChromaticAscending`.
    pub fn sort_chromatic_ascending(&self) -> Self {
        let mut chord = self.clone();
        chord.notes.sort_by(|left, right| {
            left.pitch
                .ps()
                .partial_cmp(&right.pitch.ps())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        chord
    }

    /// Returns a copy sorted by staff position and then pitch space, so
    /// `B#3` sorts below `C4`: music21's `sortDiatonicAscending`, which is
    /// also what [`Self::sort_ascending`] does.
    pub fn sort_diatonic_ascending(&self) -> Self {
        self.sort_ascending()
    }

    /// Where each note of [`Self::sort_diatonic_ascending`] comes from: the
    /// index in this chord of the note it puts first, then second, and so
    /// on, equal notes keeping their order.
    ///
    /// ```
    /// use music21::Chord;
    ///
    /// assert_eq!(Chord::new("G4 C4 E-4 D#4")?.diatonic_ascending_order(), [1, 3, 2, 0]);
    /// # Ok::<(), music21::Error>(())
    /// ```
    pub fn diatonic_ascending_order(&self) -> Vec<usize> {
        self.ascending_order()
    }

    /// Whether the notes already stand in the order
    /// [`Self::sort_diatonic_ascending`] puts them in, lowest to highest on
    /// the staff: music21's `isSortedDiatonicAscending`.
    ///
    /// Staff position decides first, so `B#3 C4` is sorted and `C4 B#3` is
    /// not though both sound the same two notes, and `C4 D#4 E-4` is sorted
    /// where `C4 E-4 D#4` is not. A chord of one note, or of none, is
    /// sorted.
    ///
    /// ```
    /// use music21::Chord;
    ///
    /// assert!(Chord::new("C4 E4 G4")?.is_sorted_diatonic_ascending());
    /// assert!(!Chord::new("E4 C4 G4")?.is_sorted_diatonic_ascending());
    /// # Ok::<(), music21::Error>(())
    /// ```
    pub fn is_sorted_diatonic_ascending(&self) -> bool {
        self.notes.windows(2).all(|pair| {
            let (left, right) = (&pair[0].pitch, &pair[1].pitch);
            let step = root::diatonic_note_number(left).cmp(&root::diatonic_note_number(right));
            step.then(left.ps().total_cmp(&right.ps())).is_le()
        })
    }

    /// Returns a copy sorted by frequency: music21's `sortFrequencyAscending`.
    pub fn sort_frequency_ascending(&self) -> Self {
        let mut chord = self.clone();
        chord.notes.sort_by(|left, right| {
            left.pitch
                .frequency_hz()
                .partial_cmp(&right.pitch.frequency_hz())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        chord
    }

    /// Returns the pitch names in input order, without octaves.
    pub fn pitch_names(&self) -> Vec<String> {
        self.notes.iter().map(|note| note.pitch.name()).collect()
    }

    /// The pitch class of every note, in the order the chord holds them and
    /// with repeats kept: music21's `pitchClasses`. For the sorted, distinct
    /// list see [`Self::pitch_classes`].
    pub fn note_pitch_classes(&self) -> Vec<u8> {
        self.notes
            .iter()
            .map(|note| root::pitch_class(&note.pitch))
            .collect()
    }
}
