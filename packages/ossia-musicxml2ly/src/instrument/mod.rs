//! Resolve instrument names, transpositions and MIDI assignments from MusicXML parts.

mod tables;

use crate::{
    error::{Error, Result},
    interval::Interval,
};

use tables::{KINDS, Kind};

/// An instrument of one of music21's kinds: music21's `Instrument`.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub struct Instrument {
    kind: &'static Kind,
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
        Self::of_kind("Instrument").expect("instrument table includes the generic instrument")
    }
}

fn kind_named(class: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|kind| kind.class == class)
}

impl Instrument {
    /// An instrument of the kind music21 names by that class, as a new one of
    /// that class starts out: `"Piano"`, `"BassClarinet"`, `"Triangle"`.
    pub fn of_kind(class: &str) -> Result<Self> {
        let kind = kind_named(class)
            .ok_or_else(|| Error::Instrument(format!("no instrument class {class}")))?;
        Self::from_kind(kind)
    }

    fn from_kind(kind: &'static Kind) -> Result<Self> {
        Ok(Self {
            kind,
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
            .get(usize::from(program))
            .ok_or_else(|| {
                Error::Instrument(format!("No instrument found for MIDI program {program}"))
            })?;
        let mut made = Self::of_kind(class)?;
        made.midi_program = Some(program);
        Ok(made)
    }

    /// Prefer the longest canonical instrument name. Later ties win unless
    /// the existing match is already a more specific member of that family.
    pub fn from_name(text: &str) -> Result<Self> {
        let cleaned: String = text
            .replace('.', " ")
            .to_lowercase()
            .chars()
            .filter(|c| !c.is_ascii_punctuation())
            .collect();
        let words: Vec<_> = cleaned.split_whitespace().collect();
        let mut best: Option<(&Kind, usize)> = None;
        for size in 1..=words.len().min(tables::MAX_ALIAS_WORDS) {
            for phrase in words.windows(size) {
                let name = phrase.join(" ");
                let Ok(index) = tables::ALIASES.binary_search_by(|entry| entry.0.cmp(&name)) else {
                    continue;
                };
                let class = tables::ALIASES[index].1;
                let candidate = kind_named(class)
                    .ok_or_else(|| Error::Instrument(format!("no instrument class {class}")))?;
                let length = candidate
                    .name
                    .unwrap_or_default()
                    .split_whitespace()
                    .count();
                if best.is_none_or(|(held, count)| {
                    length >= count && held.class != class && !held.parents.contains(&class)
                }) {
                    best = Some((candidate, length));
                }
            }
        }
        let Some((kind, _)) = best else {
            return Err(Error::Instrument(format!(
                "Could not match string with instrument: {text}"
            )));
        };
        let mut found = Self::from_kind(kind)?;
        found.name = Some(text.to_owned());
        // Only single pitch words survive name normalization and participate
        // in these three instruments' transposition tables.
        if let Some(interval) = words.iter().find_map(|word| match (kind.class, *word) {
            ("Clarinet" | "Horn" | "Trumpet", "a") => Some("m-3"),
            ("Clarinet", "ab") => Some("m7"),
            ("Clarinet" | "Trumpet", "b" | "bb") => Some("M-2"),
            ("Clarinet" | "Trumpet", "d") => Some("M2"),
            ("Clarinet" | "Trumpet", "eb") => Some("m3"),
            ("Horn", "c") => Some("P-8"),
            ("Horn", "d") => Some("m-7"),
            ("Horn", "e") => Some("m-6"),
            ("Horn", "eb") => Some("M-6"),
            ("Horn", "f") => Some("P-5"),
            ("Horn", "g") => Some("P-4"),
            ("Trumpet", "c") => Some("P1"),
            ("Trumpet", "f") => Some("P4"),
            _ => None,
        }) {
            found.transposition = Some(Interval::from_name(interval)?);
        }
        Ok(found)
    }

    pub fn is_a(&self, class: &str) -> bool {
        self.kind.class == class || self.kind.parents.contains(&class)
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

/// A percussion key can select a drum class or a named sound. Keep the
/// actual key even when multiple sounds belong to the same class.
pub fn for_percussion_key(key: u8) -> Result<Instrument> {
    let mut instrument =
        if let Some((_, class)) = tables::PERCUSSION_KEYS.iter().find(|(n, _)| *n == key) {
            Instrument::of_kind(class)?
        } else if let Some((_, name)) = tables::NAMED_SOUNDS.iter().find(|(n, _)| *n == key) {
            let mut drum = Instrument::of_kind("UnpitchedPercussion")?;
            drum.set_name(Some((*name).to_owned()));
            drum
        } else {
            return Err(Error::Instrument(format!(
                "{key} does not map to a valid instrument!"
            )));
        };
    instrument.set_percussion_pitch(Some(key));
    Ok(instrument)
}

#[cfg(test)]
#[path = "../../tests/instrument/mod.rs"]
mod tests;
