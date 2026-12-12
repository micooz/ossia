pub(crate) mod chromaticinterval;
pub(crate) mod diatonicinterval;
pub(crate) mod direction;
pub(crate) mod genericinterval;
pub(crate) mod specifier;

pub(crate) mod constants;

pub(crate) use chromaticinterval::ChromaticInterval;
pub(crate) use diatonicinterval::DiatonicInterval;
pub(crate) use genericinterval::GenericInterval;
pub(crate) use specifier::Specifier;

use std::fmt;

use crate::error::{Error, Result};
use crate::{
    defaults::{FloatType, IntegerType},
    pitch::Pitch,
    stepname::StepName,
};

/// Direction of a directed interval.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IntervalDirection {
    /// The end pitch is lower than the start pitch.
    Descending = -1,
    /// The interval is an oblique unison.
    Oblique = 0,
    /// The end pitch is higher than the start pitch.
    Ascending = 1,
}

#[derive(Clone, Debug)]
/// A directed musical interval with diatonic spelling and chromatic size.
#[must_use]
pub struct Interval {
    pub(crate) implicit_diatonic: bool,
    pub(crate) diatonic: DiatonicInterval,
    pub(crate) chromatic: ChromaticInterval,
}

impl PartialEq for Interval {
    /// Two intervals are the same when they are the same written distance
    /// and the same sounding one, which is music21's own comparison — the
    /// pitches an interval was built between are not part of what it is.
    fn eq(&self, other: &Self) -> bool {
        self.diatonic == other.diatonic && self.chromatic == other.chromatic
    }
}

fn specifier_from_generic_chromatic(
    g_int: &GenericInterval,
    c_int: &ChromaticInterval,
) -> Result<Specifier> {
    let normal_semis = StepName::ALL[(g_int.simple_undirected() - 1) as usize].step_ref()
        + 12 * g_int.simple_steps_and_octaves().1;

    let c_direction = c_int.direction();

    let these_semis = if g_int.direction() != c_direction
        && g_int.direction() != direction::Direction::Oblique
        && c_direction != direction::Direction::Oblique
    {
        -c_int.undirected()
    } else if g_int.undirected() == 1 {
        c_int.directed()
    } else {
        c_int.undirected()
    };

    let rounding_error = if c_int.undirected() > 0.0 {
        0.0001
    } else {
        -0.0001
    };
    // Saturating, so a count no specifier reaches is refused, not wrapped.
    let diff = ((these_semis + rounding_error).round() as IntegerType).saturating_sub(normal_semis);

    if g_int.is_perfectable() {
        specifier_at(
            &PERFECTABLE_SPECIFIERS,
            diff.saturating_add(4),
            "Perfect",
            diff,
        )
    } else {
        specifier_at(&MAJOR_SPECIFIERS, diff.saturating_add(5), "Major", diff)
    }
}

/// The qualities a perfectable interval takes, widest flat to widest sharp:
/// music21's `perfSpecifiers`, with `Perfect` in the middle.
const PERFECTABLE_SPECIFIERS: [Specifier; 9] = [
    Specifier::QuadrupleDiminished,
    Specifier::TripleDiminished,
    Specifier::DoubleDiminished,
    Specifier::Diminished,
    Specifier::Perfect,
    Specifier::Augmented,
    Specifier::DoubleAugmented,
    Specifier::TripleAugmented,
    Specifier::QuadrupleAugmented,
];

/// The same for an interval that is major or minor rather than perfect:
/// music21's `specifiers`.
const MAJOR_SPECIFIERS: [Specifier; 10] = [
    Specifier::QuadrupleDiminished,
    Specifier::TripleDiminished,
    Specifier::DoubleDiminished,
    Specifier::Diminished,
    Specifier::Minor,
    Specifier::Major,
    Specifier::Augmented,
    Specifier::DoubleAugmented,
    Specifier::TripleAugmented,
    Specifier::QuadrupleAugmented,
];

/// The quality at a place in one of those tables.
///
/// music21 indexes the table with a plain Python subscript, so a note flatter
/// than the widest diminished it can spell does not raise — the index goes
/// negative and Python counts back from the end, which answers an augmented
/// interval for a flattened one. It is a strange answer and it is the one
/// music21 gives, and the interval's own cent shift still says how far off
/// the note really is. Only an index off the sharp end raises, as it does
/// upstream.
fn specifier_at(
    table: &[Specifier],
    index: IntegerType,
    from: &str,
    diff: IntegerType,
) -> Result<Specifier> {
    let length = table.len() as IntegerType;
    let wrapped = if index < 0 { index + length } else { index };
    if index >= length || wrapped < 0 {
        return Err(Error::Interval(format!(
            "cannot get a specifier for a note with this many semitones off of {from}: {diff}"
        )));
    }
    Ok(table[wrapped as usize])
}

/// Reads the quality off a generic and a chromatic interval together:
/// music21's `intervalsToDiatonic`, so a third of four semitones is major.
pub fn intervals_to_diatonic(
    g_int: &GenericInterval,
    c_int: &ChromaticInterval,
) -> Result<DiatonicInterval> {
    let specifier = specifier_from_generic_chromatic(g_int, c_int)?;
    Ok(DiatonicInterval::new(specifier, g_int))
}

/// The simplest quality and generic size for a semitone count: music21's
/// `convertSemitoneToSpecifierGeneric`, so `6` is a diminished fifth and
/// `-14` a descending major ninth.
pub fn convert_semitone_to_specifier_generic(count: FloatType) -> (Specifier, IntegerType) {
    let (specifier, generic, _) = convert_semitone_to_specifier_generic_microtone(count);
    (specifier, generic)
}

/// The quality and generic size of a whole number of semitones within one
/// octave, music21's `SEMITONES_TO_SPEC_GENERIC` table.
fn semitones_to_specifier_generic(size: IntegerType) -> (Specifier, IntegerType) {
    match size {
        0 => (Specifier::Perfect, 1),
        1 => (Specifier::Minor, 2),
        2 => (Specifier::Major, 2),
        3 => (Specifier::Minor, 3),
        4 => (Specifier::Major, 3),
        5 => (Specifier::Perfect, 4),
        6 => (Specifier::Diminished, 5),
        7 => (Specifier::Perfect, 5),
        8 => (Specifier::Minor, 6),
        9 => (Specifier::Major, 6),
        10 => (Specifier::Minor, 7),
        _ => (Specifier::Major, 7),
    }
}

/// Like [`convert_semitone_to_specifier_generic`] for a fractional semitone
/// count, returning the leftover in cents as well: music21's
/// `convertSemitoneToSpecifierGenericMicrotone`, so `2.5` is a major second
/// and fifty cents, and `-2.5` a descending minor third and fifty.
pub fn convert_semitone_to_specifier_generic_microtone(
    count: FloatType,
) -> (Specifier, IntegerType, FloatType) {
    let dir_scale = if count < 0.0 { -1 } else { 1 };
    let mut whole = count.floor();
    let mut cents = (count - whole) * 100.0;
    if cents > 50.0 {
        cents -= 100.0;
        whole += 1.0;
    }
    // Unsigned, as the least integer has no positive of its own.
    let whole = (whole as IntegerType).unsigned_abs();
    let size = (whole % 12) as IntegerType;
    let octave = (whole / 12) as IntegerType;
    let (specifier, generic) = semitones_to_specifier_generic(size);
    (specifier, (generic + octave * 7) * dir_scale, cents)
}

/// The step letter and octave of a diatonic note number, counting `C0` as
/// `1`: music21's `convertDiatonicNumberToStep`, so `15` is `C` in octave
/// `2`, `0` is `B` in octave `-1`, and `-19` is `D` in octave `-3`.
pub fn convert_diatonic_number_to_step(dn: IntegerType) -> (char, IntegerType) {
    let zero_based = dn - 1;
    let octave = zero_based.div_euclid(7);
    let step = StepName::ALL[zero_based.rem_euclid(7) as usize].as_char();
    (step, octave)
}

impl Interval {
    /// Builds an interval from its two halves as given, without checking
    /// that they agree: music21's `Interval(diatonic=..., chromatic=...)`.
    pub fn from_diatonic_and_chromatic(
        diatonic: DiatonicInterval,
        chromatic: ChromaticInterval,
    ) -> Result<Interval> {
        Ok(Self {
            implicit_diatonic: false,
            diatonic,
            chromatic,
        })
    }

    /// The generic half of the interval.
    pub fn generic(&self) -> &GenericInterval {
        &self.diatonic.generic
    }

    /// Builds an interval from a generic size and a semitone count: music21's
    /// `intervalFromGenericAndChromatic`, so a third of four semitones is a
    /// major third and a fifth of six a diminished fifth. Negative values
    /// give a descending interval.
    pub fn from_generic_and_chromatic(
        generic: IntegerType,
        semitones: IntegerType,
    ) -> Result<Self> {
        let generic = GenericInterval::from_int(generic)?;
        let chromatic = ChromaticInterval::from_int(semitones);
        let diatonic = intervals_to_diatonic(&generic, &chromatic)?;
        Self::from_diatonic_and_chromatic(diatonic, chromatic)
    }

    /// Parses an interval name such as `"M3"`, `"P5"`, or `"-m6"`.
    pub fn from_name(name: impl AsRef<str>) -> Result<Self> {
        let name = name.as_ref();
        let (specifier, number) = parse_plain_interval_name(name)
            .ok_or_else(|| Error::Interval(format!("invalid interval {name:?}")))?;
        let diatonic = GenericInterval::from_int(number)?.get_diatonic(specifier);
        let chromatic = diatonic.get_chromatic()?;
        Ok(Self {
            implicit_diatonic: false,
            diatonic,
            chromatic,
        })
    }

    /// Creates an implicit diatonic interval from a chromatic semitone count.
    pub fn from_semitones(semitones: IntegerType) -> Result<Self> {
        let chromatic = ChromaticInterval::from_int(semitones);
        let diatonic = chromatic.get_diatonic();
        Ok(Self {
            implicit_diatonic: true,
            diatonic,
            chromatic,
        })
    }

    /// Returns the directed chromatic size in semitones, fractional for a
    /// microtonal interval.
    pub fn semitones(&self) -> FloatType {
        self.chromatic.semitones
    }

    /// Returns the compact name with music21's direction sign, such as `"m-6"`.
    pub fn directed_name(&self) -> String {
        format!(
            "{}{}",
            self.diatonic.specifier.prefix(),
            self.generic().directed()
        )
    }

    /// How far the chromatic size runs past the diatonic spelling, in cents:
    /// music21's `_diatonicIntervalCentShift`, `-50.0` for the augmented
    /// unison between `C1` and a `C1` half-sharp.
    pub fn diatonic_interval_cent_shift(&self) -> FloatType {
        let diatonic_cents = self.diatonic.cents().unwrap_or(0.0);
        self.chromatic.cents() - diatonic_cents
    }

    /// Transpose the written pitch, respelling alterations beyond four semitones.
    pub fn transpose_pitch(&self, p: &Pitch) -> Result<Pitch> {
        if self.implicit_diatonic {
            return self.chromatic.transpose_pitch(p);
        }

        let use_implicit_octave = p.octave().is_none();
        // A true unison, or any whole number of octaves: the accidental of
        // what comes back is written the way the accidental it came from was.
        let whole_semitones = self.chromatic.semitones == self.chromatic.semitones.trunc();
        let inherit_accidental_display = self.diatonic.simple_name() == "P1" && whole_semitones;
        // A microtonal interval already says how many cents the answer sits
        // from its written value, so the cents the pitch came with are not
        // carried across on top of them — music21 says the same, and it is
        // what keeps a scale realized a quarter-tone at a time from piling
        // the whole walk into one note's microtone.
        let cents_origin = if p.is_twelve_tone() || !whole_semitones {
            0.0
        } else {
            p.microtone().map_or(0.0, crate::pitch::Microtone::cents)
        };
        let new_dnn = p
            .checked_diatonic_note_number()
            .and_then(|dnn| dnn.checked_add(self.diatonic.generic.staff_distance()))
            .ok_or_else(|| {
                Error::Interval(format!(
                    "cannot move {} past the last octave an integer counts",
                    p.name_with_octave()
                ))
            })?;
        let (new_step, new_octave) = convert_diatonic_number_to_step(new_dnn);
        let mut pitch2 = Pitch::from_step(new_step, new_octave)?;
        let origin_ps = p.ps() - cents_origin / 100.0;
        let mut half_steps_to_fix = self.chromatic.semitones - (pitch2.ps() - origin_ps);
        while half_steps_to_fix >= 12.0 {
            half_steps_to_fix -= 12.0;
            pitch2.octave_setter(Some(pitch2.octave().unwrap_or(4) - 1));
        }
        while half_steps_to_fix <= -12.0 {
            half_steps_to_fix += 12.0;
            pitch2.octave_setter(Some(pitch2.octave().unwrap_or(4) + 1));
        }
        if half_steps_to_fix != 0.0 {
            if half_steps_to_fix.abs() > 4.0 {
                pitch2.set_ps(pitch2.ps() + half_steps_to_fix);
            } else {
                pitch2.set_accidental_alter(half_steps_to_fix)?;
            }
            match (
                inherit_accidental_display,
                pitch2.written_accidental().is_some(),
                p.written_accidental(),
            ) {
                (false, true, Some(source)) => {
                    if let Some(target) = pitch2.written_accidental_mut() {
                        target.inherit_display(source);
                        target.set_display_status(None);
                    }
                }
                (true, false, Some(source)) => {
                    let mut natural = crate::pitch::Accidental::natural();
                    natural.inherit_display(source);
                    pitch2.set_accidental(natural);
                }
                (true, true, Some(source)) => {
                    if let Some(target) = pitch2.written_accidental_mut() {
                        target.inherit_display(source);
                    }
                }
                (true, true, None) => {
                    if let Some(target) = pitch2.written_accidental_mut() {
                        target.set_display_status(Some(false));
                    }
                }
                _ => {}
            }
        } else if inherit_accidental_display
            && p.written_accidental()
                .is_some_and(|accidental| accidental.name() == "natural")
        {
            pitch2.set_written_accidental(p.written_accidental().cloned());
        }
        if cents_origin != 0.0 {
            let cents = pitch2
                .microtone()
                .map_or(0.0, crate::pitch::Microtone::cents);
            pitch2.set_microtone_cents(cents + cents_origin);
        }
        if use_implicit_octave {
            pitch2.octave_setter(None);
        }
        Ok(pitch2)
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shift = self.diatonic_interval_cent_shift();
        if shift == 0.0 {
            write!(f, "{}", self.directed_name())
        } else {
            write!(
                f,
                "{} {}",
                self.directed_name(),
                crate::pitch::Microtone::from_cents(shift)
            )
        }
    }
}

/// Compact interval names from the instrument and chord tables. A minus
/// sign may precede the quality, the number, or follow the number.
fn parse_plain_interval_name(value: &str) -> Option<(Specifier, IntegerType)> {
    let mut number: IntegerType = 0;
    let mut digits = 0;
    let mut descending = false;
    let mut specifier: Option<(usize, usize)> = None;
    for (index, character) in value.char_indices() {
        if character == '-' {
            // Every hyphen is dropped and the direction flips once, wherever
            // in the name it stands -- which is music21's own reading.
            descending = true;
        } else if let Some(digit) = character.to_digit(10) {
            number = number * 10 + digit as IntegerType;
            digits += 1;
        } else if digits > 0 || !character.is_ascii_alphabetic() {
            // A letter after the number, or anything that is not a letter at
            // all: not a name this reads.
            return None;
        } else {
            let end = index + character.len_utf8();
            specifier = Some((specifier.map_or(index, |(start, _)| start), end));
        }
    }
    let (start, end) = specifier?;
    if digits == 0 {
        return None;
    }
    let specifier = Specifier::from_name(&value[start..end]).ok()?;
    Some((specifier, if descending { -number } else { number }))
}

#[cfg(test)]
#[path = "../../tests/interval/mod.rs"]
mod tests;
