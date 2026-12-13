//! Spell the pitches needed to infer the bass of a MusicXML inversion.

use crate::{
    defaults::IntegerType,
    error::{Error, Result},
    interval::Interval,
    pitch::Pitch,
};

/// What a [`ChordStepModification`] does to the chord: music21's `modType`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ChordStepModificationType {
    /// A degree sounded beside those the kind has, or in place of one of
    /// them with the same number.
    Add,
    /// A degree the kind has, taken out.
    Subtract,
    /// A degree the kind has, raised or lowered.
    Alter,
}

impl ChordStepModificationType {
    /// Parses a MusicXML degree action, ignoring case.
    pub fn from_name(name: &str) -> Result<Self> {
        match name.to_ascii_lowercase().as_str() {
            "add" => Ok(Self::Add),
            "subtract" => Ok(Self::Subtract),
            "alter" => Ok(Self::Alter),
            _ => Err(Error::Chord(format!(
                "not a valid degree modification type: {name}"
            ))),
        }
    }
}

/// One degree added to, taken from or altered in a chord symbol: music21's
/// `ChordStepModification`, and MusicXML's `<degree>`.
///
/// The interval is how far the degree is moved, usually an augmented unison
/// one way or the other. An alteration given as a number of semitones is
/// spelled as music21 spells it — up to three as that many augmentations of
/// the unison, beyond that as the interval that many semitones make.
#[derive(Clone, Debug, PartialEq)]
pub struct ChordStepModification {
    modification_type: ChordStepModificationType,
    degree: u8,
    interval: Interval,
}

impl ChordStepModification {
    /// A modification of a degree by a number of semitones.
    pub fn new(
        modification_type: ChordStepModificationType,
        degree: u8,
        alter: IntegerType,
    ) -> Result<Self> {
        Ok(Self {
            modification_type,
            degree,
            interval: interval_of_alteration(alter)?,
        })
    }

    /// What the modification does.
    #[must_use]
    pub fn modification_type(&self) -> ChordStepModificationType {
        self.modification_type
    }

    /// The degree it does it to, counted from the root as one.
    #[must_use]
    pub fn degree(&self) -> u8 {
        self.degree
    }

    /// How far the degree is moved.
    pub fn interval(&self) -> &Interval {
        &self.interval
    }
}

/// music21's reading of an alteration in semitones as an interval: a
/// perfect unison for none, augmented unisons up to three, and the interval
/// the semitones make past that.
fn interval_of_alteration(alter: IntegerType) -> Result<Interval> {
    Interval::from_name(match alter {
        -3 => "AAA-1",
        -2 => "AA-1",
        -1 => "A-1",
        0 => "P1",
        1 => "A1",
        2 => "AA1",
        3 => "AAA1",
        _ => return Interval::from_semitones(alter),
    })
}

/// A pitch named `name` in `octave`.
fn named(name: &str, octave: IntegerType) -> Result<Pitch> {
    let mut pitch = Pitch::from_name(name)?;
    pitch.set_octave(Some(octave));
    Ok(pitch)
}

fn octave_of(pitch: &Pitch) -> IntegerType {
    pitch
        .octave()
        .unwrap_or(crate::defaults::PITCH_OCTAVE as IntegerType)
}

fn shift_octave(pitch: &mut Pitch, by: IntegerType) {
    let octave = octave_of(pitch);
    pitch.set_octave(Some(octave + by));
}

/// music21's `sortDiatonicAscending`: by staff position, then by pitch
/// space, so `B#3` comes before `C4`.
fn sort_diatonic(pitches: &mut [Pitch]) {
    pitches.sort_by(|left, right| {
        left.diatonic_note_number()
            .cmp(&right.diatonic_note_number())
            .then(left.ps().total_cmp(&right.ps()))
    });
}

/// music21's `FiguredBassScale.getSamplePitches` over the kind's notation,
/// with the duplicated root taken off the front: every note the notation
/// names, placed from the root upward to a diminished octave above it.
///
/// The names are the bass's and then the notation's own, last first, which
/// is the order music21 builds them in; the sort that follows is stable, so
/// notes that sound alike keep it.
fn sample_pitches(root: &Pitch, names: &[String]) -> Result<Vec<Pitch>> {
    let top = root.transpose(&Interval::from_name("d8")?)?;
    let highest_octave = octave_of(&top);
    let root_name = root.name();
    let mut placed = Vec::new();
    for name in std::iter::once(&root_name).chain(names.iter().rev()) {
        let mut candidate = Pitch::from_name(name)?;
        for octave in 0..=highest_octave {
            candidate.set_octave(Some(octave));
            if candidate.ps() >= root.ps() && candidate.ps() <= top.ps() {
                placed.push(candidate.clone());
            }
        }
    }
    placed.sort_by(|left, right| left.ps().total_cmp(&right.ps()));
    if !placed.is_empty() {
        let _ = placed.remove(0);
    }
    Ok(placed)
}

/// Build the kind in root position. Lift extensions before applying the
/// written degrees because subtractions index the resulting list.
pub(super) fn root_position(
    root: &Pitch,
    kind: &str,
    modifications: &[ChordStepModification],
) -> Result<Vec<Pitch>> {
    let root = named(&root.name(), 3)?;
    let (mut degrees, mut pitches) = if let Some(entry) = super::tables::chord_type_named(kind) {
        let names = entry
            .intervals
            .iter()
            .map(|name| Ok(Interval::from_name(name)?.transpose_pitch(&root)?.name()))
            .collect::<Result<Vec<_>>>()?;
        (entry.intervals.to_vec(), sample_pitches(&root, &names)?)
    } else {
        (Vec::new(), vec![root.clone()])
    };

    // music21's `_adjustOctaves`: the upper notes of the stacked kinds go up
    // an octave, which is what spaces a ninth as a ninth. It builds new
    // pitches as it does.
    let lifted: &[usize] = match kind {
        "dominant-ninth" | "major-ninth" | "minor-ninth" => &[1],
        "dominant-11th" | "major-11th" | "minor-11th" => &[1, 3],
        "dominant-13th" | "major-13th" | "minor-13th" => &[1, 3, 5],
        _ => &[],
    };
    if !lifted.is_empty() {
        for &index in lifted {
            if let Some(pitch) = pitches.get_mut(index) {
                shift_octave(pitch, 1);
            }
        }
        sort_diatonic(&mut pitches);
    }
    apply_modifications(&root, kind, &mut pitches, &mut degrees, modifications)?;

    // Keep the same register limits and restore the bass if a modification
    // removed it. This final ordering determines the MusicXML inversion.
    while pitches.iter().any(|p| p.diatonic_note_number() > 30) {
        for pitch in &mut pitches {
            shift_octave(pitch, -1);
        }
    }
    while pitches.iter().any(|p| p.diatonic_note_number() < 13) {
        for pitch in &mut pitches {
            shift_octave(pitch, 1);
        }
    }
    sort_diatonic(&mut pitches);
    if !pitches.iter().any(|p| p.name() == root.name()) {
        pitches.insert(0, root);
    }
    Ok(pitches)
}

/// The scale degree of a written interval, including extended and altered tones.
fn degree_number(interval: &str) -> Option<u8> {
    interval
        .trim_start_matches(|c: char| c.is_ascii_alphabetic())
        .parse()
        .ok()
}

/// music21's `_adjustPitchesForChordStepModifications`, over the list as the
/// steps before it left it.
///
/// Its loops remove from the lists they are walking, which in Python skips
/// the element that moves into the removed one's place; the walks here are
/// written to do the same, since which note a subtraction takes depends on
/// it.
fn apply_modifications(
    root: &Pitch,
    kind: &str,
    pitches: &mut Vec<Pitch>,
    degrees: &mut Vec<&str>,
    modifications: &[ChordStepModification],
) -> Result<()> {
    for modification in modifications {
        match modification.modification_type {
            ChordStepModificationType::Add => {
                add_degree(root, kind, pitches, degrees, modification)?;
            }
            ChordStepModificationType::Subtract => {
                if degrees.is_empty() {
                    continue;
                }
                let mut found = false;
                let mut index = 0;
                while index < pitches.len() && index < degrees.len() {
                    if degree_number(degrees[index]) == Some(modification.degree) {
                        let taken = pitches[index].clone();
                        if let Some(at) = pitches.iter().position(|pitch| *pitch == taken) {
                            let _ = pitches.remove(at);
                        }
                        found = true;
                        let written = modification.degree.to_string();
                        if let Some(at) = degrees.iter().position(|token| token.contains(&written))
                        {
                            let _ = degrees.remove(at);
                        }
                    }
                    index += 1;
                }
                if !found {
                    return Err(Error::Chord(format!(
                        "Degree not in specified chord: {}",
                        modification.degree
                    )));
                }
            }
            ChordStepModificationType::Alter => {
                let mut found = false;
                for index in 0..pitches.len().min(degrees.len()) {
                    if degree_number(degrees[index]) == Some(modification.degree) {
                        pitches[index] = pitches[index].transpose(&modification.interval)?;
                        found = true;
                    }
                }
                // A degree the chord has not got is added instead, as
                // music21 turns the modification into an addition.
                if !found {
                    add_degree(root, kind, pitches, degrees, modification)?;
                }
            }
        }
    }
    Ok(())
}

/// music21's `typeAdd`: the degree of the major scale on the root, placed at
/// or above the root, moved by the modification's interval and put an
/// octave higher from the seventh up; in place of a note on the same degree
/// where the kind has one, and beside the others where it has not.
fn add_degree(
    root: &Pitch,
    kind: &str,
    pitches: &mut Vec<Pitch>,
    degrees: &[&str],
    modification: &ChordStepModification,
) -> Result<()> {
    let folded = usize::from((modification.degree.max(1) - 1) % 7);
    let mut added = major_scale(root, folded)?
        .pop()
        .expect("scale includes the root");
    added.set_octave(Some(octave_of(root)));
    if added.ps() < root.ps() {
        shift_octave(&mut added, 1);
    }
    let semitones = modification.interval.semitones();
    if semitones != 0.0 {
        // Added degrees are measured from a dominant chord, whose seventh is
        // minor, so a raised seventh is raised from there: a semitone down
        // first, spelled from its number as music21's integer transposition
        // spells it.
        if modification.degree == 7 && semitones > 0.0 && !kind.is_empty() {
            let mut lowered = Pitch::from_number(added.ps() - 1.0)?;
            lowered.set_octave(Some(octave_of(&lowered)));
            added = lowered;
        }
        added = added.transpose(&modification.interval)?;
    }
    if modification.degree >= 7 {
        shift_octave(&mut added, 1);
    }
    // Only an unaltered degree is replaced by an addition. An altered
    // chord tone with the same degree remains alongside the new pitch.
    if degrees.iter().any(|interval| {
        interval.starts_with(['P', 'M']) && degree_number(interval) == Some(modification.degree)
    }) {
        let scale = major_scale(root, 6)?;
        let mut index = 0;
        while index < pitches.len() {
            let name = pitches[index].name();
            let on_degree = scale
                .iter()
                .position(|pitch| pitch.name() == name)
                .map(|i| i + 1);
            if on_degree == Some(usize::from(modification.degree)) {
                let _ = pitches.remove(index);
                pitches.push(added.clone());
            }
            index += 1;
        }
    } else {
        pitches.push(added);
    }
    Ok(())
}

/// Chord extensions use the major scale on the root. Walk successive
/// seconds to preserve the spelling of altered roots and the accidental cap.
fn major_scale(root: &Pitch, steps: usize) -> Result<Vec<Pitch>> {
    let mut pitch = root.clone();
    if pitch.octave().is_none() {
        pitch.octave_setter(Some(crate::defaults::PITCH_OCTAVE as IntegerType));
    }
    let mut pitches = vec![pitch.clone()];
    for step in ["M2", "M2", "m2", "M2", "M2", "M2"].into_iter().take(steps) {
        pitch = Interval::from_name(step)?.transpose_pitch(&pitch)?;
        pitches.push(pitch.clone());
    }
    Ok(pitches)
}

#[cfg(test)]
#[path = "../../tests/chordsymbol/realize.rs"]
mod tests;
