//! Resolve instrument names, transpositions and MIDI assignments from MusicXML parts.

mod tables;

use std::fmt;

use crate::{
    error::{Error, Result},
    interval::Interval,
};

use tables::{KINDS, Kind};

/// An instrument of one of music21's kinds: music21's `Instrument`.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Instrument {
    kind: String,
    name: Option<String>,
    abbreviation: Option<String>,
    part_name: Option<String>,
    part_abbreviation: Option<String>,
    sound: Option<String>,
    midi_program: Option<u8>,
    midi_channel: Option<u8>,
    transposition: Option<Interval>,
    percussion_pitch: Option<u8>,
}

impl Default for Instrument {
    /// music21's bare `Instrument`, which says nothing about itself.
    fn default() -> Self {
        Self::of_kind("Instrument").expect("music21's base class is in the table")
    }
}

fn kind_named(class: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|kind| kind.class == class)
}

impl Instrument {
    /// music21's bare `Instrument`, which says nothing about itself.
    pub fn new() -> Self {
        Self::default()
    }

    /// An instrument of the kind music21 names by that class, as a new one of
    /// that class starts out: `"Piano"`, `"BassClarinet"`, `"Triangle"`.
    pub fn of_kind(class: &str) -> Result<Self> {
        let kind = kind_named(class)
            .ok_or_else(|| Error::Instrument(format!("no instrument class {class}")))?;
        Ok(Self {
            kind: kind.class.to_string(),
            name: kind.name.map(String::from),
            abbreviation: kind.abbreviation.map(String::from),
            part_name: None,
            part_abbreviation: None,
            sound: kind.sound.map(String::from),
            midi_program: kind.midi_program,
            midi_channel: kind.midi_channel,
            transposition: kind.transposition.map(Interval::from_name).transpose()?,
            percussion_pitch: kind.percussion_pitch,
        })
    }

    /// The instrument music21 makes of a General MIDI program, 0 to 127,
    /// with its program set to that number: music21's
    /// `instrumentFromMidiProgram`.
    pub fn from_midi_program(program: u8) -> Result<Self> {
        let class = tables::MIDI_PROGRAMS
            .iter()
            .find(|(number, _)| *number == program)
            .map(|(_, class)| *class)
            .ok_or_else(|| {
                Error::Instrument(format!("No instrument found for MIDI program {program}"))
            })?;
        let mut made = Self::of_kind(class)?;
        made.midi_program = Some(program);
        Ok(made)
    }

    /// The instrument a score's name for one means, read the way music21's
    /// `fromString` reads it.
    ///
    /// The name is taken apart into every run of its words, and the longest
    /// run naming an instrument wins, a later one breaking a tie unless the
    /// one found is already of its kind -- so `"Bb Piccolo Trumpet"` is a
    /// trumpet, not a piccolo. The instrument is named with the text as
    /// given. For an instrument that comes in several keys, a run
    /// naming a pitch sets its transposition: `"Horn in F"`, `"Klarinette in
    /// B."`.
    pub fn from_name(text: &str) -> Result<Self> {
        let table = &tables::ALL;
        let cleaned: String = text
            .replace('.', " ")
            .to_lowercase()
            .chars()
            .filter(|c| !c.is_ascii_punctuation())
            .collect();
        let runs = word_runs(&cleaned);

        let mut best: Option<(Self, String)> = None;
        for run in &runs {
            let Some((_, class)) = table.iter().find(|(name, _)| name == run) else {
                continue;
            };
            let candidate = Self::of_kind(class)?;
            let Some(candidate_name) = candidate.best_name().map(str::to_lowercase) else {
                continue;
            };
            let replaces = match &best {
                None => true,
                Some((found, found_name)) => {
                    candidate_name.split_whitespace().count()
                        >= found_name.split_whitespace().count()
                        && !found.is_a(class)
                }
            };
            if replaces {
                let mut named = candidate;
                named.name = Some(text.to_string());
                best = Some((named, candidate_name));
            }
        }
        let Some((mut found, found_name)) = best else {
            return Err(Error::Instrument(format!(
                "Could not match string with instrument: {text}"
            )));
        };
        let Some((_, keys)) = tables::TRANSPOSITIONS
            .iter()
            .find(|(name, _)| *name == found_name)
        else {
            return Ok(found);
        };
        for run in &runs {
            let Some((_, pitch)) = tables::PITCH_NAMES.iter().find(|(name, _)| name == run) else {
                continue;
            };
            if let Some((_, interval)) = keys.iter().find(|(key, _)| key == pitch) {
                found.transposition = Some(Interval::from_name(interval)?);
                break;
            }
        }
        Ok(found)
    }

    /// The families this kind belongs to, nearest first and ending with
    /// `Instrument`: a clarinet is a `WoodwindInstrument`.
    pub fn families(&self) -> &'static [&'static str] {
        kind_named(&self.kind).map_or(&[], |kind| kind.parents)
    }

    /// Whether this is an instrument of that kind or of a kind in that
    /// family, as music21's `isinstance` answers.
    pub fn is_a(&self, class: &str) -> bool {
        self.kind == class || self.families().contains(&class)
    }

    /// Sets the instrument's name, or takes it away.
    pub fn set_name(&mut self, name: Option<String>) {
        self.name = name;
    }

    /// Sets the abbreviation, or takes it away.
    pub fn set_abbreviation(&mut self, abbreviation: Option<String>) {
        self.abbreviation = abbreviation;
    }

    /// Sets what the part is called.
    pub fn set_part_name(&mut self, name: Option<String>) {
        self.part_name = name;
    }

    /// Sets the part's abbreviation.
    pub fn set_part_abbreviation(&mut self, abbreviation: Option<String>) {
        self.part_abbreviation = abbreviation;
    }

    /// The best name there is for this instrument: the part's name, the
    /// part's abbreviation, the instrument's name or its abbreviation, the
    /// first of those given. music21's `bestName`.
    pub fn best_name(&self) -> Option<&str> {
        self.part_name
            .as_deref()
            .or(self.part_abbreviation.as_deref())
            .or(self.name.as_deref())
            .or(self.abbreviation.as_deref())
    }

    /// Sets the sound's id.
    pub fn set_sound(&mut self, sound: Option<String>) {
        self.sound = sound;
    }

    /// The General MIDI program, counted from nought: music21's `midiProgram`.
    pub fn midi_program(&self) -> Option<u8> {
        self.midi_program
    }

    /// The MIDI channel, counted from nought, 9 being the drums: music21's
    /// `midiChannel`.
    pub fn midi_channel(&self) -> Option<u8> {
        self.midi_channel
    }

    /// Sets the MIDI channel.
    pub fn set_midi_channel(&mut self, channel: Option<u8>) {
        self.midi_channel = channel;
    }

    /// The interval from what is written for the instrument to what sounds:
    /// a B-flat clarinet sounds a major second below, `M-2`. music21's
    /// `transposition`.
    pub fn transposition(&self) -> Option<&Interval> {
        self.transposition.as_ref()
    }

    /// Sets the transposition, or takes it away.
    pub fn set_transposition(&mut self, interval: Option<Interval>) {
        self.transposition = interval;
    }

    /// Sets the General MIDI drum the instrument plays.
    pub fn set_percussion_pitch(&mut self, pitch: Option<u8>) {
        self.percussion_pitch = pitch;
    }
}

impl fmt::Display for Instrument {
    /// music21's `str` of an instrument, less the part id a score gives it:
    /// the part's name where it differs from the instrument's, then the
    /// instrument's name.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(part) = &self.part_name
            && self.name.as_ref() != Some(part)
        {
            write!(f, "{part}: ")?;
        }
        if let Some(name) = &self.name {
            f.write_str(name)?;
        }
        Ok(())
    }
}

/// Every run of consecutive words in `text`, shortest first and left to
/// right within a length: music21's `_combinations`.
fn word_runs(text: &str) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut runs = Vec::new();
    for size in 1..=words.len() {
        for start in 0..=words.len() - size {
            runs.push(words[start..start + size].join(" "));
        }
    }
    runs
}

/// Resolve a General MIDI percussion key, preserving the specific drum
/// even when several keys map to the same instrument class.
pub fn for_percussion_key(key: u8) -> Result<Instrument> {
    percussion_key_instrument(key)
        .ok_or_else(|| Error::Instrument(format!("{key} does not map to a valid instrument!")))?
}

/// The instrument a key of the General MIDI percussion map plays, and a
/// bare unpitched percussion instrument carrying the key where the map
/// names nothing at all: music21's `midiPitchToInstrument` asked with
/// `raiseIfUnmapped=False`, which is how its MIDI reader asks.
pub fn for_percussion_key_or_unmapped(key: u8) -> Instrument {
    percussion_key_instrument(key)
        .unwrap_or_else(|| {
            Instrument::of_kind("UnpitchedPercussion").map(|mut bare| {
                bare.set_percussion_pitch(Some(key));
                bare
            })
        })
        .unwrap_or_default()
}

/// The instrument or the named sound a key plays, and nothing for a key
/// the map says nothing of. The inner result is the class lookup, which
/// cannot fail for a class in the table.
fn percussion_key_instrument(key: u8) -> Option<Result<Instrument>> {
    if let Some((_, kind)) = tables::PERCUSSION_KEYS
        .iter()
        .find(|(named, _)| *named == key)
    {
        return Some(Instrument::of_kind(kind).map(|mut made| {
            made.set_percussion_pitch(Some(key));
            made
        }));
    }
    let (_, sound) = tables::NAMED_SOUNDS
        .iter()
        .find(|(named, _)| *named == key)?;
    Some(Instrument::of_kind("UnpitchedPercussion").map(|mut made| {
        made.set_name(Some((*sound).to_string()));
        made.set_percussion_pitch(Some(key));
        made
    }))
}

#[cfg(test)]
#[path = "../../tests/instrument/mod.rs"]
mod tests;
