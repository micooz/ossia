mod chromaticinterval;
mod genericinterval;
mod specifier;

pub(crate) mod constants;
pub(crate) use chromaticinterval::ChromaticInterval;
use genericinterval::GenericInterval;
use specifier::Specifier;

use crate::error::{Error, Result};
use crate::{
    defaults::{FloatType, IntegerType},
    pitch::Pitch,
    stepname::StepName,
};

/// MusicXML transposition keeps both the staff distance and the sounding size.
/// Fractional pitch bends are stored separately as chromatic intervals.
#[derive(Clone, Debug)]
pub struct Interval {
    pub(crate) implicit_diatonic: bool,
    generic: GenericInterval,
    specifier: Specifier,
    semitones: IntegerType,
}

impl PartialEq for Interval {
    fn eq(&self, other: &Self) -> bool {
        self.generic == other.generic
            && self.specifier == other.specifier
            && self.semitones == other.semitones
    }
}

fn specifier_from_generic_chromatic(
    g_int: &GenericInterval,
    semitones: IntegerType,
) -> Result<Specifier> {
    // A descending unison always measures a downward alteration.
    let directed = match g_int.directed() {
        -1 => -i64::from(semitones).abs(),
        n if n < 0 => -i64::from(semitones),
        _ => i64::from(semitones),
    };
    let diff = directed - i64::from(g_int.base_semitones()?);
    let diff = IntegerType::try_from(diff)
        .map_err(|_| Error::Interval("interval alteration is too large".into()))?;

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

/// Negative indices count back from the end of the quality table, as
/// in music21. Reject indices outside either end of the table.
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

/// The step letter and octave of a diatonic note number, counting `C0` as
/// `1`: music21's `convertDiatonicNumberToStep`, so `15` is `C` in octave
/// `2`, `0` is `B` in octave `-1`, and `-19` is `D` in octave `-3`.
fn convert_diatonic_number_to_step(dn: IntegerType) -> (char, IntegerType) {
    let zero_based = i64::from(dn) - 1;
    let octave = zero_based.div_euclid(7) as IntegerType;
    let step = StepName::ALL[zero_based.rem_euclid(7) as usize].as_char();
    (step, octave)
}

impl Interval {
    /// Builds an interval from a generic size and a semitone count: music21's
    /// `intervalFromGenericAndChromatic`, so a third of four semitones is a
    /// major third and a fifth of six a diminished fifth. Negative values
    /// give a descending interval.
    pub fn from_generic_and_chromatic(
        generic: IntegerType,
        semitones: IntegerType,
    ) -> Result<Self> {
        let generic = GenericInterval::from_int(generic)?;
        let specifier = specifier_from_generic_chromatic(&generic, semitones)?;
        Ok(Self {
            implicit_diatonic: false,
            generic,
            specifier,
            semitones,
        })
    }

    /// Parses an interval name such as `"M3"`, `"P5"`, or `"-m6"`.
    pub fn from_name(name: impl AsRef<str>) -> Result<Self> {
        let name = name.as_ref();
        let (specifier, number) = parse_plain_interval_name(name)
            .ok_or_else(|| Error::Interval(format!("invalid interval {name:?}")))?;
        let generic = GenericInterval::from_int(number)?;
        let adjustment = if generic.is_perfectable() {
            specifier.semitones_above_perfect()?
        } else {
            specifier.semitones_above_major()?
        };
        let size = generic
            .base_semitones()?
            .checked_add(adjustment)
            .ok_or_else(|| Error::Interval(format!("interval {name} is too large")))?;
        let semitones = if number < 0 { -size } else { size };
        Ok(Self {
            implicit_diatonic: false,
            generic,
            specifier,
            semitones,
        })
    }

    /// Infer a conventional spelling when only the chromatic size is written.
    pub fn from_semitones(semitones: IntegerType) -> Result<Self> {
        let size = semitones.unsigned_abs();
        let (specifier, simple) = semitones_to_specifier_generic((size % 12) as IntegerType);
        let steps = simple + (size / 12) as IntegerType * 7;
        let generic = GenericInterval::from_int(if semitones < 0 { -steps } else { steps })?;
        Ok(Self {
            implicit_diatonic: true,
            generic,
            specifier,
            semitones,
        })
    }

    pub fn semitones(&self) -> FloatType {
        FloatType::from(self.semitones)
    }

    /// Returns the compact name with music21's direction sign, such as `"m-6"`.
    pub fn directed_name(&self) -> String {
        format!("{}{}", self.specifier.prefix(), self.generic.directed())
    }

    /// Transpose the written pitch, respelling alterations beyond four semitones.
    pub fn transpose_pitch(&self, p: &Pitch) -> Result<Pitch> {
        if self.implicit_diatonic {
            let mut moved = p.clone();
            moved.set_ps(p.ps() + self.semitones());
            if p.octave().is_none() {
                moved.octave_setter(None);
            }
            return Ok(moved);
        }

        let use_implicit_octave = p.octave().is_none();
        let inherit_accidental_display =
            self.specifier == Specifier::Perfect && self.generic.simple_undirected() == 1;
        let cents_origin = if p.is_twelve_tone() {
            0.0
        } else {
            p.microtone().map_or(0.0, crate::pitch::Microtone::cents)
        };
        let new_dnn = p
            .checked_diatonic_note_number()
            .and_then(|dnn| dnn.checked_add(self.generic.staff_distance()))
            .ok_or_else(|| {
                Error::Interval(format!(
                    "cannot move {} past the last octave an integer counts",
                    p.name_with_octave()
                ))
            })?;
        let (new_step, new_octave) = convert_diatonic_number_to_step(new_dnn);
        let mut pitch2 = Pitch::from_step(new_step, new_octave)?;
        let origin_ps = p.ps() - cents_origin / 100.0;
        let mut half_steps_to_fix = self.semitones() - (pitch2.ps() - origin_ps);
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
            number = number.checked_mul(10)?.checked_add(digit as IntegerType)?;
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
