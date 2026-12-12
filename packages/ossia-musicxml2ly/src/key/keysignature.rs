use crate::{
    defaults::{IntegerType, UnsignedIntegerType},
    error::{Error, Result},
    pitch::Pitch,
};

use super::Key;

use crate::interval::constants::{
    PERFECT_FIFTH_DOWN, PERFECT_FIFTH_UP as PERFECT_FIFTH, PERFECT_FOURTH_UP as PERFECT_FOURTH,
};

const MODE_SHARPS_ALTER: [(&str, IntegerType); 9] = [
    ("major", 0),
    ("ionian", 0),
    ("minor", -3),
    ("aeolian", -3),
    ("dorian", -2),
    ("phrygian", -4),
    ("lydian", 1),
    ("mixolydian", -1),
    ("locrian", -5),
];

/// The most sharps or flats a signature is read with. music21 sets no
/// limit, but every count is a walk round the circle of fifths, and past
/// quadruple sharps its spellings only repeat.
const MOST_SHARPS: IntegerType = 1000;

/// How many fifths a count of sharps walks, refusing one past
/// [`MOST_SHARPS`].
fn fifths_walked(sharps: IntegerType) -> Result<UnsignedIntegerType> {
    let walked = sharps.unsigned_abs();
    if walked > MOST_SHARPS.unsigned_abs() {
        return Err(Error::Key(format!(
            "a signature of {sharps} sharps is more than {MOST_SHARPS} either way"
        )));
    }
    Ok(walked)
}

/// Returns the major-key tonic pitch for a key-signature sharp count.
pub fn sharps_to_pitch(sharp_count: IntegerType) -> Result<Pitch> {
    if sharp_count == 0 {
        return Pitch::from_name("C");
    }

    let walked = fifths_walked(sharp_count)?;
    let mut pitch = Pitch::from_name("C")?;
    pitch.octave_setter(None);

    let interval = if sharp_count > 0 {
        &*PERFECT_FIFTH
    } else {
        &*PERFECT_FIFTH_DOWN
    };

    for _ in 0..walked {
        pitch = interval.transpose_pitch(&pitch)?;
        pitch.octave_setter(None);
    }
    Ok(pitch)
}

#[derive(Clone, Debug)]
/// A key signature represented by the number of sharps.
///
/// Flats are represented as negative sharps, so B-flat major has `-2`.
/// A non-traditional signature, `E-` and `G#` together, is flagged as one
/// and lists its pitches; it keeps a count as well, as music21's does
/// since 14acfa0f2.
#[must_use]
pub struct KeySignature {
    sharps: IntegerType,
    /// music21's `isNonTraditional`, set on its own.
    non_traditional: bool,
    /// Pitches written over the ones the count implies: music21's
    /// `_alteredPitches`, which a traditional signature may carry too.
    altered: Option<Vec<Pitch>>,

    color: Option<String>,
}

impl PartialEq for KeySignature {
    /// music21's `equalityAttributes`: the count and the flag.
    fn eq(&self, other: &Self) -> bool {
        self.sharps == other.sharps && self.non_traditional == other.non_traditional
    }
}

impl KeySignature {
    /// Creates a key signature from a sharp count.
    pub fn new(sharps: IntegerType) -> Self {
        Self {
            sharps,
            non_traditional: false,
            altered: None,
            color: None,
        }
    }

    /// Sets the colour the signature is drawn in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.color = color;
    }

    /// Creates a non-traditional key signature from the pitches it alters:
    /// `E-` and `G#` together, say, which no count of sharps can express.
    /// Its count is nought.
    pub fn from_altered_pitches(pitches: Vec<Pitch>) -> Self {
        let mut signature = Self::new(0);
        signature.non_traditional = true;
        signature.altered = Some(pitches);
        signature
    }

    /// Writes pitches over the ones the count implies, as music21's
    /// `alteredPitches` setter does. It does not make the signature
    /// non-traditional.
    pub fn set_altered_pitches(&mut self, pitches: Vec<Pitch>) {
        self.altered = Some(pitches);
    }

    /// Returns the pitches this signature alters, in circle-of-fifths order
    /// and without octaves: `F# C# G#` for three sharps, `B- E- A-` for three
    /// flats; a non-traditional signature answers the pitches it was given.
    pub fn altered_pitches(&self) -> Result<Vec<Pitch>> {
        if let Some(altered) = &self.altered {
            return Ok(altered.clone());
        }
        if self.non_traditional {
            return Ok(Vec::new());
        }
        let sharps = self.sharps;
        let (start, interval) = if sharps > 0 {
            ("B", &*PERFECT_FIFTH)
        } else {
            ("F", &*PERFECT_FOURTH)
        };
        let walked = fifths_walked(sharps)?;
        let mut current = Pitch::from_name(start)?;
        let mut altered = Vec::with_capacity(walked as usize);
        for _ in 0..walked {
            current = interval.transpose_pitch(&current)?;
            current.octave_setter(None);
            altered.push(current.clone());
        }
        Ok(altered)
    }

    /// An unqualified signature is engraved as major. Preserve the
    /// neutral C major fallback for counts beyond the supported range.
    pub fn major_key(&self) -> Key {
        self.try_as_key("major").unwrap_or_else(|_| Key {
            tonic_pitch: Pitch::from_name("C").expect("C is a valid pitch"),
            mode: "major",
            color: None,
        })
    }

    /// Resolve the written mode against the signature's circle-of-fifths offset.
    pub fn try_as_key(&self, written: &str) -> Result<Key> {
        let normalized = written.to_lowercase();
        let &(mode, offset) = MODE_SHARPS_ALTER
            .iter()
            .find(|(mode, _)| *mode == normalized)
            .ok_or_else(|| Error::Key(format!("Mode {normalized} is unknown")))?;
        Ok(Key {
            tonic_pitch: sharps_to_pitch(self.sharps.saturating_sub(offset))?,
            mode,
            color: None,
        })
    }
}

#[cfg(test)]
#[path = "../../tests/key/keysignature.rs"]
mod tests;
