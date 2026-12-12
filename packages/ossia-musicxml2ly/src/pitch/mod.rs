pub(crate) mod accidental;
mod enharmonic;
mod microtone;

use crate::defaults::FloatType;
use crate::defaults::IntegerType;
use crate::defaults::Octave;
use crate::defaults::PITCH_OCTAVE;
use crate::defaults::PITCH_SPACE_SIGNIFICANT_DIGITS;
use crate::defaults::PITCH_STEP;
use crate::defaults::UnsignedIntegerType;
use crate::error::Error;
use crate::error::Result;
use crate::interval::Interval;
use crate::stepname::StepName;

pub(crate) use accidental::Accidental;
pub(crate) use microtone::Microtone;
use microtone::cents_to_alter_and_cents;

use std::cmp::Ordering;
use std::fmt::{Display, Formatter};
use std::hash::{Hash, Hasher};
use std::sync::LazyLock;

#[derive(Clone, Debug)]
/// A musical pitch with spelling, octave, accidental and optional microtone.
#[must_use]
pub struct Pitch {
    step: StepName,
    octave: Octave,
    /// The accidental written, if any: a bare `D` has none and `Dn` a
    /// natural, as music21 keeps them.
    accidental: Option<Accidental>,
    microtone: Option<Microtone>,
    spelling_is_inferred: bool,
}

impl PartialEq for Pitch {
    fn eq(&self, other: &Self) -> bool {
        self.step == other.step
            && self.octave == other.octave
            && self.accidental == other.accidental
            && self.microtone == other.microtone
    }
}

impl Eq for Pitch {}

/// Hashes what equality compares, so pitches can key a map or fill a set:
/// `Bb4` twice is one entry, `Bb4` and `A#4` two.
impl Hash for Pitch {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.step.hash(state);
        self.octave.hash(state);
        self.accidental.hash(state);
        self.microtone.hash(state);
    }
}

impl Display for Pitch {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name_with_octave())
    }
}

impl Pitch {
    pub(crate) fn from_step(step: char, octave: IntegerType) -> Result<Self> {
        Ok(Self {
            step: StepName::try_from(step)?,
            octave: Some(octave),
            ..Self::default()
        })
    }

    /// Builds a pitch from a name such as `"C#4"` or `"E-"`.
    pub fn from_name(name: impl AsRef<str>) -> Result<Self> {
        let mut pitch = Self::default();
        pitch.name_setter(name.as_ref())?;
        // A name is a spelling somebody wrote, whatever the step setter made
        // of it on the way through.
        pitch.spelling_is_inferred = false;
        Ok(pitch)
    }

    /// Builds a pitch from a pitch-space number.
    pub fn from_number(number: FloatType) -> Result<Self> {
        if !number.is_finite() {
            return Err(Error::Pitch(format!(
                "a pitch-space number must be finite, got {number}"
            )));
        }
        let (step, accidental, microtone, octave_shift) = convert_ps_to_step(number);
        Ok(Self {
            step,
            accidental: Some(accidental),
            microtone: (microtone.cents() != 0.0).then_some(microtone),
            spelling_is_inferred: true,
            octave: (number >= 12.0).then(|| convert_ps_to_oct(number) + octave_shift),
        })
    }

    /// Returns the pitch name with the octave suffix when one is set.
    pub fn name_with_octave(&self) -> String {
        let mut name = self.name();
        if let Some(octave) = self.octave {
            use std::fmt::Write;
            let _ = write!(name, "{octave}");
        }
        name
    }

    /// Returns the pitch name without octave, such as `"F#"` or `"B-"`.
    pub fn name(&self) -> String {
        // Written out rather than formatted: a name is a letter and a
        // modifier, and `format!` costs more than the string it builds. Every
        // comparison of two pitches by name goes through here.
        let modifier = self.accidental().modifier();
        let mut name = String::with_capacity(1 + modifier.len());
        name.push(self.step.as_char());
        name.push_str(modifier);
        name
    }

    fn name_setter(&mut self, usr_str: &str) -> Result<()> {
        let usr_str = usr_str.trim();

        // A name written the ordinary way -- a letter, an accidental, an
        // octave -- is read in place. Every pitch built from a string comes
        // through here, and the general reading below builds three of them
        // to take one apart.
        let digits_at = usr_str.find(|character: char| character.is_ascii_digit());
        let written_plainly = digits_at
            .is_none_or(|at| at > 0 && usr_str[at..].bytes().all(|byte| byte.is_ascii_digit()));
        if written_plainly {
            let (name_part, octave_part) = usr_str.split_at(digits_at.unwrap_or(usr_str.len()));
            let mut characters = name_part.chars();
            let step = characters.next().ok_or(Error::Pitch(format!(
                "Cannot make a name out of {name_part:?}"
            )))?;
            self.step_setter(StepName::try_from(step)?);
            let accidental_str = characters.as_str();
            if accidental_str.is_empty() {
                self.accidental = None;
            } else if let Some(accidental) = Accidental::from_standard(accidental_str) {
                self.accidental_setter(accidental);
            } else {
                // Not one music21 has a name for, which `Accidental::new`
                // says in the words music21 says it in.
                self.accidental_setter(Accidental::new(accidental_str.to_string())?);
            }
            if !octave_part.is_empty() {
                let octave = octave_part
                    .parse::<IntegerType>()
                    .map_err(|_| Error::Pitch(format!("Cannot parse {octave_part:?} to octave")))?;
                self.octave_setter(Some(octave));
            }
            return Ok(());
        }

        let mut pitch_part = String::with_capacity(usr_str.len());
        let mut octave_part = String::new();
        for character in usr_str.chars() {
            if character.is_ascii_digit() {
                if pitch_part.is_empty() {
                    return Err(Error::Value(format!(
                        "Cannot have octave given before pitch name in '{usr_str}'."
                    )));
                }
                octave_part.push(character);
            } else {
                pitch_part.push(character);
            }
        }

        let mut pitch_chars = pitch_part.chars();
        let step = pitch_chars.next().ok_or(Error::Pitch(format!(
            "Cannot make a name out of {pitch_part:?}"
        )))?;
        self.step_setter(StepName::try_from(step)?);

        let accidental_str: String = pitch_chars.collect();
        if accidental_str.is_empty() {
            self.accidental = None;
        } else {
            self.accidental_setter(Accidental::new(accidental_str)?);
        }

        if !octave_part.is_empty() {
            let octave = octave_part
                .parse::<IntegerType>()
                .map_err(|_| Error::Pitch(format!("Cannot parse {octave_part:?} to octave")))?;
            self.octave_setter(Some(octave));
        }

        Ok(())
    }

    /// Returns the total semitone alteration from the natural step.
    pub fn alter(&self) -> FloatType {
        let mut post = 0.0;

        post += self
            .accidental
            .as_ref()
            .map_or(0.0, |accidental| accidental.alter);

        if let Some(microtone) = &self.microtone {
            post += microtone.alter();
        }

        post
    }

    /// The pitch's accidental, a natural where none is written: every pitch
    /// has one, so `D` and `Dn` both answer a natural. Whether one was
    /// written is [`Self::written_accidental`].
    pub fn accidental(&self) -> &Accidental {
        static NATURAL: LazyLock<Accidental> = LazyLock::new(Accidental::natural);
        self.accidental.as_ref().unwrap_or(&NATURAL)
    }

    /// The accidental written on the pitch, if any: music21's `accidental`.
    /// A bare `D` has none and `Dn` a natural, so the two are different
    /// pitches as they are upstream.
    pub fn written_accidental(&self) -> Option<&Accidental> {
        self.accidental.as_ref()
    }

    /// The written accidental, for editing in place, if the pitch has one.
    pub fn written_accidental_mut(&mut self) -> Option<&mut Accidental> {
        self.accidental.as_mut()
    }

    /// Returns this pitch's microtone adjustment, when present.
    pub fn microtone(&self) -> Option<&Microtone> {
        self.microtone.as_ref()
    }

    /// Puts this pitch in an octave, or in none at all: music21's settable
    /// `octave`, which only moves the pitch and does not respell it.
    pub fn set_octave(&mut self, octave: Octave) {
        self.octave = octave;
    }

    pub(crate) fn octave_setter(&mut self, octave: Octave) {
        self.set_octave(octave);
    }

    /// Returns this pitch transposed by the interval, as music21's
    /// `Pitch.transpose` does: a pitch whose spelling was inferred from a
    /// number is respelled to its most common enharmonic afterwards, one
    /// spelled explicitly keeps its accidentals.
    pub fn transpose(&self, interval: &Interval) -> Result<Pitch> {
        let mut p = interval.transpose_pitch(self)?;

        if !interval.implicit_diatonic {
            p.spelling_is_inferred = self.spelling_is_inferred;
        }
        if p.spelling_is_inferred {
            p.simplify_enharmonic_in_place()?;
        }
        Ok(p)
    }

    /// Returns the pitch-space value for this pitch.
    pub fn ps(&self) -> FloatType {
        self.pitch_space()
    }

    /// Returns the pitch-space value for this pitch.
    pub fn pitch_space(&self) -> FloatType {
        let octave = self.octave.unwrap_or(PITCH_OCTAVE as IntegerType);
        // In floats, where the last octave an integer holds has a next.
        (FloatType::from(octave) + 1.0) * 12.0 + self.step.step_ref() as FloatType + self.alter()
    }

    fn step_setter(&mut self, step_name: StepName) {
        self.step = step_name;
        self.spelling_is_inferred = false;
    }

    /// Writes an accidental on the pitch, a natural included.
    pub fn set_accidental(&mut self, accidental: Accidental) {
        self.accidental_setter(accidental);
    }

    /// Sets or removes the written accidental the way music21's
    /// `accidental` setter does: `None` leaves none written, which reads as
    /// a natural.
    pub fn set_written_accidental(&mut self, accidental: Option<Accidental>) {
        self.accidental = accidental;
    }

    /// Sets the accidental from a semitone alteration the way music21's
    /// setter does with a float: the part that is a quarter-tone or larger
    /// becomes the accidental and the rest a microtone, so `-1.5` is a flat
    /// with fifty cents down.
    pub fn set_accidental_alter(&mut self, alter: FloatType) -> Result<()> {
        let (alter_shift, cents) = cents_to_alter_and_cents(alter * 100.0);
        self.accidental_setter(Accidental::new(alter_shift)?);
        if cents.abs() > 0.01 {
            self.microtone = Some(Microtone::from_cents(cents));
        }
        Ok(())
    }

    fn accidental_setter(&mut self, value: Accidental) {
        self.accidental = Some(value);
    }

    /// Sets the microtone from a cent shift, removing it when the shift is
    /// zero.
    pub fn set_microtone_cents(&mut self, cents: FloatType) {
        self.microtone = (cents != 0.0).then(|| Microtone::from_cents(cents));
    }

    fn ps_setter(&mut self, p: FloatType) {
        let (step, accidental, microtone, octave_shift) = convert_ps_to_step(p);
        self.step = step;
        self.accidental = (accidental.alter() != 0.0).then_some(accidental);
        if microtone.alter() == 0.0 {
            self.microtone = None;
        } else {
            self.microtone = Some(microtone);
        }

        let octave = convert_ps_to_oct(p) + octave_shift;
        self.octave = Some(octave);
        self.spelling_is_inferred = true;
    }

    /// Returns the octave, or music21's default of 4 when none is set.
    ///
    /// Use [`Self::octave`] to distinguish an omitted octave from an explicit one.
    pub fn implicit_octave(&self) -> IntegerType {
        self.octave.unwrap_or(PITCH_OCTAVE as IntegerType)
    }

    /// Returns music21's `diatonicNoteNum`: the staff position counting `C0`
    /// as `1`, with the implicit octave standing in when none is set.
    pub fn diatonic_note_number(&self) -> IntegerType {
        let octave = self.octave.unwrap_or(PITCH_OCTAVE as IntegerType);
        self.step.step_to_dnn_offset() + 7 * octave
    }

    /// [`Self::diatonic_note_number`], or nothing for an octave too far out
    /// to count its steps in an integer.
    pub(crate) fn checked_diatonic_note_number(&self) -> Option<IntegerType> {
        let octave = self.octave.unwrap_or(PITCH_OCTAVE as IntegerType);
        octave
            .checked_mul(7)?
            .checked_add(self.step.step_to_dnn_offset())
    }

    /// Returns whether this pitch lies on the twelve-tone grid: no quarter
    /// tone accidental and no microtone.
    pub fn is_twelve_tone(&self) -> bool {
        self.accidental().is_twelve_tone()
            && self
                .microtone
                .as_ref()
                .is_none_or(|microtone| microtone.cents() == 0.0)
    }

    /// Returns the stored octave.
    ///
    /// Returns `None` when the pitch was created without an explicit octave,
    /// such as `Pitch::from_name("C")`. In calculations, octave-less pitches
    /// use the library default octave.
    pub fn octave(&self) -> Octave {
        self.octave
    }

    pub(crate) fn step(&self) -> StepName {
        self.step
    }

    pub(crate) fn set_ps(&mut self, p: FloatType) {
        self.ps_setter(p);
    }
}

impl Default for Pitch {
    fn default() -> Self {
        Self {
            step: PITCH_STEP,
            accidental: None,
            microtone: None,
            octave: None,
            spelling_is_inferred: false,
        }
    }
}

fn convert_ps_to_oct(ps: FloatType) -> IntegerType {
    let factor = (10 as FloatType).powi(PITCH_SPACE_SIGNIFICANT_DIGITS as IntegerType);
    let ps_rounded = (ps * factor).round() / factor;
    (ps_rounded / 12.0).floor() as IntegerType - 1
}

fn convert_ps_to_step(ps: FloatType) -> (StepName, Accidental, Microtone, IntegerType) {
    let (pc, alter, micro) = if ps.fract() == 0.0 {
        ((ps as IntegerType).rem_euclid(12), 0.0, 0.0)
    } else {
        let ps = round_to_digits(ps, PITCH_SPACE_SIGNIFICANT_DIGITS);
        let pc_real = ps.rem_euclid(12.0);
        let pc = pc_real.floor() as IntegerType;
        let mut micro = pc_real - pc as FloatType;

        // A quarter of a semitone exactly is *not* a quarter tone: music21
        // writes `F` plus twenty-five cents rather than an F half-sharp
        // twenty-five cents flat, and the bound it draws is exclusive.
        let alter = if round_to_digits(micro, 1) == 0.5 || (0.25 < micro && micro < 0.75) {
            micro -= 0.5;
            0.5
        } else if (0.75..1.0).contains(&micro) {
            micro -= 1.0;
            1.0
        } else if micro > 0.0 {
            0.0
        } else {
            micro = 0.0;
            0.0
        };

        (pc, alter, micro)
    };

    let octave_shift = IntegerType::from(pc == 11 && alter == 1.0);
    let (pc_name, accidental_alter) = match pc {
        4 | 11 if alter == 1.0 => ((pc + 1).rem_euclid(12), 0.0),
        1 | 6 | 8 if alter >= 1.0 => (pc + 1, alter - 1.0),
        1 | 6 | 8 => (pc - 1, 1.0 + alter),
        3 | 10 if alter <= -1.0 => (pc - 1, 1.0 + alter),
        3 | 10 => (pc + 1, -1.0 + alter),
        _ => (pc, alter),
    };

    let step = StepName::ref_to_step(pc_name.rem_euclid(12))
        .unwrap_or_else(|err| panic!("pitch class should map to a step: {err}"));
    let accidental = Accidental::new(accidental_alter)
        .unwrap_or_else(|err| panic!("accidental conversion should not fail: {err}"));
    let microtone = Microtone::from_cents(micro * 100.0);

    (step, accidental, microtone, octave_shift)
}

fn round_to_digits(value: FloatType, digits: UnsignedIntegerType) -> FloatType {
    let factor = (10 as FloatType).powi(digits as IntegerType);
    (value * factor).round() / factor
}
