pub(crate) use keysignature::{KeySignature, pitch_to_sharps};

use crate::{
    chord::Chord,
    defaults::IntegerType,
    error::{Error, Result},
    interval::Interval,
    pitch::Pitch,
    scale::{Scale, ScaleType},
};
use std::str::FromStr;

/// Key-signature conversion and spelling helpers.
pub(crate) mod keysignature;

/// The modes a [`Key`] can be in, as music21 names them: the ones its
/// diatonic scale builds.
pub const MODES: [&str; 15] = [
    "major",
    "minor",
    "ionian",
    "dorian",
    "phrygian",
    "lydian",
    "mixolydian",
    "aeolian",
    "locrian",
    "hypodorian",
    "hypophrygian",
    "hypolydian",
    "hypomixolydian",
    "hypoaeolian",
    "hypolocrian",
];

#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A tonal key with a tonic pitch and mode.
#[must_use]
pub struct Key {
    tonic_pitch: Pitch,
    mode: String,
    sharps: IntegerType,
    #[cfg_attr(feature = "serde", serde(default))]
    color: Option<String>,
}

impl Key {
    pub(crate) fn new(tonic_pitch: Pitch, mode: &str, sharps: IntegerType) -> Self {
        Self {
            tonic_pitch,
            mode: mode.to_string(),
            sharps,
            color: None,
        }
    }

    /// The colour the key's signature is drawn in, if one was said.
    pub fn color(&self) -> Option<&str> {
        self.color.as_deref()
    }

    /// Sets the colour the key's signature is drawn in.
    pub fn set_color(&mut self, color: Option<String>) {
        self.color = color;
    }

    /// Builds a key from a tonic name and a mode. Without a mode the name
    /// decides, as music21's `Key` reads it: a trailing `m` is minor and a
    /// trailing `M` major (`F#m`, `EM`), otherwise a lower-case name is minor
    /// and an upper-case one major.
    ///
    /// The mode is one of [`MODES`], in any case. Any other mode is an
    /// error, as music21's `Key` raises for a mode it builds no scale for.
    pub fn from_tonic_mode<'a, M>(tonic: &str, mode: M) -> Result<Self>
    where
        M: Into<Option<&'a str>>,
    {
        let mode = mode.into();
        let (tonic, resolved_mode) = match mode {
            Some(mode) => (tonic.to_string(), mode.to_lowercase()),
            None if tonic.contains('m') => (tonic.replace('m', ""), "minor".to_string()),
            None if tonic.contains('M') => (tonic.replace('M', ""), "major".to_string()),
            None if tonic.chars().all(|ch| !ch.is_ascii_uppercase()) => {
                (tonic.to_string(), "minor".to_string())
            }
            None => (tonic.to_string(), "major".to_string()),
        };
        if !MODES.contains(&resolved_mode.as_str()) {
            return Err(Error::Key(format!(
                "Cannot create a scale of the following mode: {resolved_mode:?}"
            )));
        }
        let tonic_pitch = Pitch::from_name(tonic.as_str())?;

        let sharps = pitch_to_sharps(&tonic_pitch, Some(&resolved_mode))?;
        Ok(Self::new(tonic_pitch, &resolved_mode, sharps))
    }

    /// Builds a key and infers major/minor from tonic case.
    pub fn from_tonic(tonic: &str) -> Result<Self> {
        Self::from_tonic_mode(tonic, None::<&str>)
    }

    /// Returns a cloned tonic pitch.
    pub fn tonic(&self) -> Pitch {
        self.tonic_pitch.clone()
    }

    /// Returns a borrowed tonic pitch.
    pub fn tonic_pitch(&self) -> &Pitch {
        &self.tonic_pitch
    }

    /// Returns the key mode.
    pub fn mode(&self) -> &str {
        &self.mode
    }

    /// Returns this key moved by the interval, keeping its mode and the
    /// colour it is drawn in.
    pub fn transpose(&self, interval: &Interval) -> Result<Self> {
        let mut moved = self
            .key_signature()
            .transpose(interval)?
            .try_as_key(Some(&self.mode), None)?;
        moved.color = self.color.clone();
        Ok(moved)
    }

    /// The scale this key is written in: its tonic, and the diatonic mode
    /// that tonic stands on within the key's own signature.
    ///
    /// The mode is read off the signature rather than the mode's name, so
    /// every key has one. The church modes come out as themselves, D dorian
    /// as `ScaleType::Dorian` on D, and a mode music21 keeps no signature for
    /// takes the major signature on its tonic, as music21 gives it, and so
    /// reads as major.
    ///
    /// music21's own `Key.getScale` answers the relative major for a church
    /// mode, a C major scale for D dorian. The crate answers the mode.
    pub fn scale(&self) -> Scale {
        Scale::new(self.scale_type(), self.tonic_pitch.clone())
    }

    /// Which of the seven diatonic modes the tonic stands on in the key's
    /// signature: how many letters it sits above the signature's major tonic,
    /// which is four letters on for every sharp.
    fn scale_type(&self) -> ScaleType {
        const MODES: [ScaleType; 7] = [
            ScaleType::Major,
            ScaleType::Dorian,
            ScaleType::Phrygian,
            ScaleType::Lydian,
            ScaleType::Mixolydian,
            ScaleType::Minor,
            ScaleType::Locrian,
        ];
        let major_step = (4 * self.sharps).rem_euclid(7);
        let tonic_step = self.tonic_pitch.step_index();
        MODES[(tonic_step - major_step).rem_euclid(7) as usize]
    }

    /// Returns the tonic name in music21's case convention: upper case for
    /// major, lower case for minor, unchanged for other modes.
    pub fn tonic_pitch_name_with_case(&self) -> String {
        // Only the step takes the case: B-flat minor is `bb`, not `BB`.
        let name = self.tonic_pitch.name();
        let mut letters = name.chars();
        let step = letters.next().unwrap_or_default();
        let step = match self.mode.as_str() {
            "major" => step.to_ascii_uppercase(),
            "minor" => step.to_ascii_lowercase(),
            _ => step,
        };
        format!("{step}{}", letters.as_str())
    }

    /// Returns the number of sharps in the key signature.
    pub fn sharps(&self) -> IntegerType {
        self.sharps
    }

    /// Returns the matching key signature.
    pub fn key_signature(&self) -> KeySignature {
        KeySignature::new(self.sharps)
    }

    /// This key written under another signature, its tonic and mode kept.
    ///
    /// music21 keeps a key's tonic and its sharps apart, so a tonic moved by
    /// hand leaves the signature behind; this is such a key.
    ///
    /// ```
    /// use music21::key::Key;
    ///
    /// let key = Key::from_tonic("B").unwrap().with_sharps(0);
    /// assert_eq!(key.tonic().name(), "B");
    /// assert_eq!(key.sharps(), 0);
    /// ```
    pub fn with_sharps(mut self, sharps: IntegerType) -> Self {
        self.sharps = sharps;
        self
    }

    /// The pitch on a one-based scale degree, counting on up past the
    /// octave: in C major the ninth degree is `D5`, which is what stacking
    /// thirds on the upper degrees needs. A tonic given with no octave is
    /// read in octave 4.
    ///
    /// [`Scale::pitch_at_degree`] is music21's `pitchFromDegree`, which reads
    /// the eighth degree as the tonic again.
    pub fn pitch_from_degree(&self, degree: usize) -> Result<Pitch> {
        if degree == 0 {
            return Err(Error::Key("scale degrees start at 1".to_string()));
        }
        let within = (degree - 1) % 7;
        let octaves_up = IntegerType::try_from((degree - 1) / 7)
            .map_err(|_| Error::Key(format!("degree {degree} is out of range")))?;
        let mut pitch = self.scale().pitch_at_degree(within as IntegerType + 1)?;
        let octave = pitch.octave().unwrap_or(4) + octaves_up;
        pitch.set_octave(Some(octave));
        Ok(pitch)
    }

    /// The scale's pitches from the tonic up to its octave, eight in all.
    pub fn pitches(&self) -> Result<Vec<Pitch>> {
        (1..=8)
            .map(|degree| self.pitch_from_degree(degree))
            .collect()
    }

    /// The diatonic triad on a one-based degree.
    pub fn triad_from_degree(&self, degree: usize) -> Result<Chord> {
        self.chord_of_thirds(degree, 3)
    }

    /// The diatonic seventh chord on a one-based degree.
    pub fn seventh_chord_from_degree(&self, degree: usize) -> Result<Chord> {
        self.chord_of_thirds(degree, 4)
    }

    fn chord_of_thirds(&self, degree: usize, notes: usize) -> Result<Chord> {
        let pitches = (0..notes)
            .map(|third| self.pitch_from_degree(degree + 2 * third))
            .collect::<Result<Vec<_>>>()?;
        Chord::new(pitches.as_slice())
    }

    /// Returns all seven diatonic triads.
    pub fn harmonized_triads(&self) -> Result<Vec<Chord>> {
        (1..=7)
            .map(|degree| self.triad_from_degree(degree))
            .collect()
    }

    /// Returns all seven diatonic seventh chords.
    pub fn harmonized_sevenths(&self) -> Result<Vec<Chord>> {
        (1..=7)
            .map(|degree| self.seventh_chord_from_degree(degree))
            .collect()
    }

    /// Returns the relative major or minor key when applicable.
    /// Returns the key of the same mode in which `pitch` is the given scale
    /// degree: music21's `deriveByDegree`, so C major with `E` as degree 5 is
    /// A major and A minor with `C` as degree 3 is A minor again.
    pub fn derive_by_degree(&self, degree: usize, pitch: &Pitch) -> Result<Self> {
        self.derive_by_degree_of(self.scale_type(), degree, pitch)
    }

    /// The same, reading the degree off a scale pattern the caller chooses
    /// rather than the key's own.
    ///
    /// music21 spells this as a settable `.abstract` on the key: the seventh
    /// degree of a minor key is a whole tone below the tonic in the natural
    /// form and a semitone below it in the harmonic form, so the key that has
    /// `E` as its seventh is F-sharp minor by one reading and F minor by the
    /// other. The key that comes back keeps this one's mode either way.
    pub fn derive_by_degree_of(
        &self,
        scale_type: ScaleType,
        degree: usize,
        pitch: &Pitch,
    ) -> Result<Self> {
        let scale =
            Scale::new(scale_type, self.tonic_pitch.clone()).derive_by_degree(degree, pitch)?;
        let tonic = scale.tonic().clone();
        let sharps = pitch_to_sharps(&tonic, Some(&self.mode))?;
        Ok(Self::new(tonic, &self.mode, sharps))
    }

    /// Returns the relative major or minor key -- the one sharing this key's
    /// signature. A mode that is neither answers with itself.
    pub fn relative(&self) -> Result<Self> {
        match self.mode.as_str() {
            "major" => self.key_signature().try_as_key(Some("minor"), None),
            "minor" => self.key_signature().try_as_key(Some("major"), None),
            _ => Ok(self.clone()),
        }
    }

    /// Returns the parallel major or minor key when applicable.
    pub fn parallel(&self) -> Result<Self> {
        match self.mode.as_str() {
            "major" => Self::from_tonic_mode(&self.tonic_pitch.name(), "minor"),
            "minor" => Self::from_tonic_mode(&self.tonic_pitch.name(), "major"),
            _ => Ok(self.clone()),
        }
    }
}

impl FromStr for Key {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        parse_key(value)
    }
}

impl TryFrom<&str> for Key {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self> {
        value.parse()
    }
}

impl TryFrom<String> for Key {
    type Error = Error;

    fn try_from(value: String) -> Result<Self> {
        value.parse()
    }
}

fn parse_key(value: &str) -> Result<Key> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(Error::Analysis("key cannot be empty".to_string()));
    }

    let parts = trimmed.split_whitespace().collect::<Vec<_>>();
    match parts.as_slice() {
        [tonic] => {
            if let Some((tonic, mode)) = split_compact_key_token(tonic) {
                Key::from_tonic_mode(tonic, Some(mode.as_str()))
            } else {
                Key::from_tonic(tonic)
            }
        }
        [tonic, mode] => {
            let mode = canonical_key_mode(mode);
            Key::from_tonic_mode(tonic, Some(mode.as_str()))
        }
        _ => Err(Error::Analysis(format!(
            "invalid key {value:?}; use a tonic and optional mode, such as \"C\", \"C major\", or \"Am\""
        ))),
    }
}

fn split_compact_key_token(token: &str) -> Option<(&str, String)> {
    let lower = token.to_ascii_lowercase();
    for suffix in ["major", "minor", "maj", "min", "m"] {
        if lower.ends_with(suffix) && lower.len() > suffix.len() {
            let tonic_end = token.len() - suffix.len();
            return Some((&token[..tonic_end], canonical_key_mode(suffix)));
        }
    }
    None
}

fn canonical_key_mode(mode: &str) -> String {
    match mode.to_ascii_lowercase().as_str() {
        "maj" | "major" => "major".to_string(),
        "m" | "min" | "minor" => "minor".to_string(),
        other => other.to_string(),
    }
}
