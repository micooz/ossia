use crate::{
    defaults::{IntegerType, UnsignedIntegerType},
    error::{Error, Result},
    interval::Interval,
    pitch::{Accidental, Pitch},
    scale::{FIFTHS_ORDER_SHARP, Scale, ScaleType},
};

use super::Key;

use crate::interval::constants::{
    PERFECT_FIFTH_DOWN, PERFECT_FIFTH_UP, PERFECT_FIFTH_UP as PERFECT_FIFTH, PERFECT_FOURTH_UP,
    PERFECT_FOURTH_UP as PERFECT_FOURTH,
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

fn canonical_mode_for_offset(offset: IntegerType) -> Option<&'static str> {
    match offset {
        0 => Some("ionian"),
        -1 => Some("mixolydian"),
        -2 => Some("dorian"),
        -3 => Some("aeolian"),
        -4 => Some("phrygian"),
        -5 => Some("locrian"),
        1 => Some("lydian"),
        _ => None,
    }
}

/// Returns the circle-of-fifths sharp-count offset for a mode name.
pub fn mode_sharps_alter(mode: &str) -> Option<IntegerType> {
    MODE_SHARPS_ALTER
        .iter()
        .find_map(|(name, value)| (*name == mode.to_lowercase()).then_some(*value))
}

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

/// Returns the key-signature sharp count for a tonic pitch and optional mode.
pub fn pitch_to_sharps(pitch_value: &Pitch, mode: Option<&str>) -> Result<IntegerType> {
    let step_index = FIFTHS_ORDER_SHARP
        .iter()
        .position(|step| *step == pitch_value.step())
        .ok_or_else(|| Error::StepName("cannot map step to circle of fifths".to_string()))?;

    let mut sharps = step_index as IntegerType - 1;
    if !pitch_value.accidental().is_twelve_tone() {
        return Err(Error::Key(
            "Cannot determine sharps for quarter-tone keys! silly!".to_string(),
        ));
    }
    sharps += 7 * pitch_value.accidental().alter() as IntegerType;

    // A mode nobody has a signature alteration for leaves the signature
    // where the major key put it, which is what music21 does: `C
    // hypomixolydian` is written with no sharps and no flats.
    if let Some(offset) = mode.and_then(mode_sharps_alter) {
        sharps += offset;
    }

    Ok(sharps)
}

/// Returns the key-signature sharp count for a tonic pitch name and optional mode.
pub fn pitch_name_to_sharps(pitch_name: &str, mode: Option<&str>) -> Result<IntegerType> {
    let pitch = Pitch::from_name(pitch_name)?;
    pitch_to_sharps(&pitch, mode)
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(from = "SavedKeySignature"))]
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
    #[cfg_attr(feature = "serde", serde(default))]
    non_traditional: bool,
    /// Pitches written over the ones the count implies: music21's
    /// `_alteredPitches`, which a traditional signature may carry too.
    altered: Option<Vec<Pitch>>,
    accidentals_apply_only_to_octave: bool,
    #[cfg_attr(feature = "serde", serde(default))]
    color: Option<String>,
    /// A mode given the signature by hand, as music21 lets one be set on
    /// any of its signatures, which MusicXML writes beside the count.
    #[cfg_attr(feature = "serde", serde(default))]
    mode: Option<String>,
}

/// A key signature as it was saved before the count was always a count:
/// a missing count was a non-traditional signature.
#[cfg(feature = "serde")]
#[derive(serde::Deserialize)]
struct SavedKeySignature {
    sharps: Option<IntegerType>,
    #[serde(default)]
    non_traditional: bool,
    altered: Option<Vec<Pitch>>,
    accidentals_apply_only_to_octave: bool,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    mode: Option<String>,
}

#[cfg(feature = "serde")]
impl From<SavedKeySignature> for KeySignature {
    fn from(saved: SavedKeySignature) -> Self {
        Self {
            sharps: saved.sharps.unwrap_or(0),
            non_traditional: saved.non_traditional || saved.sharps.is_none(),
            altered: saved.altered,
            accidentals_apply_only_to_octave: saved.accidentals_apply_only_to_octave,
            color: saved.color,
            mode: saved.mode,
        }
    }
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
            accidentals_apply_only_to_octave: false,
            color: None,
            mode: None,
        }
    }

    /// The colour the signature is drawn in, if one was said.
    pub fn color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    /// Sets the colour the signature is drawn in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.color = color;
    }

    /// The mode given the signature by hand, if any: music21's `mode`,
    /// which a signature has only once it is set. A [`crate::Key`] has
    /// its own.
    pub fn mode(&self) -> Option<&str> {
        self.mode.as_deref()
    }

    /// Gives the signature a mode, which does not change its count.
    pub fn set_mode(&mut self, mode: Option<String>) {
        self.mode = mode;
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

    /// Returns the number of sharps, with flats as negative values.
    pub fn sharps(&self) -> IntegerType {
        self.sharps
    }

    /// Replaces the sharp count, leaving the flag and any pitches written
    /// over it as they are, as music21's `sharps` setter does.
    pub fn set_sharps(&mut self, sharps: IntegerType) {
        self.sharps = sharps;
    }

    /// Writes pitches over the ones the count implies, as music21's
    /// `alteredPitches` setter does. It does not make the signature
    /// non-traditional; [`Self::set_non_traditional`] does that.
    pub fn set_altered_pitches(&mut self, pitches: Vec<Pitch>) {
        self.altered = Some(pitches);
    }

    /// Whether the signature is a list of altered pitches rather than a
    /// count of sharps or flats: music21's `isNonTraditional`.
    pub fn is_non_traditional(&self) -> bool {
        self.non_traditional
    }

    /// Flags the signature non-traditional or traditional, its count and
    /// pitches left as they are.
    pub fn set_non_traditional(&mut self, non_traditional: bool) {
        self.non_traditional = non_traditional;
    }

    /// Whether the altered pitches of a non-traditional signature carry
    /// octaves that limit where they apply, as `F#4` altering only that
    /// octave. music21 records the flag; applying it is a stream's job.
    pub fn accidentals_apply_only_to_octave(&self) -> bool {
        self.accidentals_apply_only_to_octave
    }

    /// Sets whether the altered pitches apply only in their own octave.
    pub fn set_accidentals_apply_only_to_octave(&mut self, value: bool) {
        self.accidentals_apply_only_to_octave = value;
    }

    /// The description music21 prints after `of`: `3 sharps`, `1 flat`,
    /// `no sharps or flats`, or `pitches: [E-, G#]`.
    pub fn description(&self) -> String {
        if self.non_traditional {
            let names: Vec<String> = self
                .altered
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(Pitch::to_string)
                .collect();
            return format!("pitches: [{}]", names.join(", "));
        }
        match self.sharps {
            0 => "no sharps or flats".to_string(),
            1 => "1 sharp".to_string(),
            -1 => "1 flat".to_string(),
            n if n > 1 => format!("{n} sharps"),
            n => format!("{} flats", -n),
        }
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

    /// Returns the accidental this signature puts on a step letter, if any.
    pub fn accidental_by_step(&self, step: char) -> Result<Option<Accidental>> {
        let step = crate::stepname::StepName::try_from(step)?;
        Ok(self
            .altered_pitches()?
            .into_iter()
            .rev()
            .find(|pitch| pitch.step() == step)
            .and_then(|pitch| pitch.written_accidental().cloned()))
    }

    /// Returns the signature of the major key this one's major tonic moves
    /// to by the interval, drawn in the colour this one is.
    pub fn transpose(&self, interval: &Interval) -> Result<Self> {
        let tonic = self.try_as_key(Some("major"), None)?.tonic();
        let mut transposed = interval.transpose_pitch(&tonic)?;
        if interval.implicit_diatonic && pitch_to_sharps(&transposed, None)?.abs() > 6 {
            transposed = transposed.get_enharmonic()?;
        }
        // music21 transposes the object, so only the count moves: its colour,
        // its flag and any pitches written over it stay.
        let mut moved = self.clone();
        moved.sharps = pitch_to_sharps(&transposed, None)?;
        Ok(moved)
    }

    /// Transposes a pitch spelled in C into this key signature the way
    /// music21's `transposePitchFromC` does: up a fifth per sharp, or up a
    /// fourth per flat, keeping the pitch's own octave, so `E4` in two sharps
    /// is `F#4` and in three flats `G4`.
    pub fn transpose_pitch_from_c(&self, pitch: &Pitch) -> Result<Pitch> {
        let sharps = self.sharps;
        if sharps == 0 {
            return Ok(pitch.clone());
        }
        let step = if sharps < 0 {
            &*PERFECT_FOURTH_UP
        } else {
            &*PERFECT_FIFTH_UP
        };
        let walked = fifths_walked(sharps)?;
        let mut transposed = pitch.clone();
        for _ in 0..walked {
            transposed = step.transpose_pitch_with_options(&transposed, false, None)?;
        }
        transposed.octave_setter(pitch.octave());
        Ok(transposed)
    }

    /// Returns the major or minor scale this signature implies.
    pub fn scale(&self, mode: &str) -> Result<Scale> {
        let scale_type = match mode {
            "major" => ScaleType::Major,
            "minor" => ScaleType::Minor,
            other => {
                return Err(Error::Key(format!(
                    "no mapping to a scale exists for this mode yet: {other}"
                )));
            }
        };
        Ok(Scale::new(
            scale_type,
            self.try_as_key(Some(mode), None)?.tonic(),
        ))
    }

    /// Converts this signature to a key in the given mode.
    pub fn as_key(&self, mode: &str) -> Key {
        self.try_as_key(Some(mode), None).unwrap_or_else(|_| {
            Key::new(Pitch::from_name("C").expect("C is valid pitch"), "major", 0)
        })
    }

    /// Converts this signature to a key, optionally inferring mode from tonic.
    pub fn try_as_key(&self, mode: Option<&str>, tonic: Option<&str>) -> Result<Key> {
        let our_sharps = self.sharps;

        let resolved_mode = if mode.is_none() && tonic.is_none() {
            "major".to_string()
        } else if mode.is_none() && tonic.is_some() {
            let tonic_name = tonic.expect("checked is_some above");
            let major_sharps = pitch_name_to_sharps(tonic_name, None)?;
            canonical_mode_for_offset(our_sharps.saturating_sub(major_sharps))
                .ok_or_else(|| {
                    Error::Key(format!(
                        "Could not solve for mode from sharps={our_sharps}, tonic={tonic_name}"
                    ))
                })?
                .to_string()
        } else {
            mode.expect("checked is_some above").to_lowercase()
        };

        let sharp_alteration_from_major = mode_sharps_alter(&resolved_mode)
            .ok_or_else(|| Error::Key(format!("Mode {resolved_mode} is unknown")))?;

        let tonic_pitch = sharps_to_pitch(our_sharps.saturating_sub(sharp_alteration_from_major))?;
        Ok(Key::new(tonic_pitch, &resolved_mode, our_sharps))
    }
}

impl std::fmt::Display for KeySignature {
    /// `KeySignature of 3 sharps`, `KeySignature of pitches: [E-, G#]`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "KeySignature of {}", self.description())
    }
}
