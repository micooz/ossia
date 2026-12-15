//! General MIDI identities, written staff conventions and playback sounds.
use crate::{AppError, DrumSound, UnpitchedSound};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Zero-based MIDI channel reserved for General MIDI percussion (channel 10).
pub const GM_PERCUSSION_CHANNEL: u8 = 9;

/// Whether a zero-based channel uses GM percussion keys instead of melodic pitches.
pub fn is_percussion_channel(channel: u8) -> bool {
    channel == GM_PERCUSSION_CHANNEL
}

// Zero-based GM programs, using LilyPond's midiInstrument spellings.
const GM_PROGRAM_NAMES: [&str; 128] = [
    "acoustic grand",
    "bright acoustic",
    "electric grand",
    "honky-tonk",
    "electric piano 1",
    "electric piano 2",
    "harpsichord",
    "clav",
    "celesta",
    "glockenspiel",
    "music box",
    "vibraphone",
    "marimba",
    "xylophone",
    "tubular bells",
    "dulcimer",
    "drawbar organ",
    "percussive organ",
    "rock organ",
    "church organ",
    "reed organ",
    "accordion",
    "harmonica",
    "concertina",
    "acoustic guitar (nylon)",
    "acoustic guitar (steel)",
    "electric guitar (jazz)",
    "electric guitar (clean)",
    "electric guitar (muted)",
    "overdriven guitar",
    "distorted guitar",
    "guitar harmonics",
    "acoustic bass",
    "electric bass (finger)",
    "electric bass (pick)",
    "fretless bass",
    "slap bass 1",
    "slap bass 2",
    "synth bass 1",
    "synth bass 2",
    "violin",
    "viola",
    "cello",
    "contrabass",
    "tremolo strings",
    "pizzicato strings",
    "orchestral harp",
    "timpani",
    "string ensemble 1",
    "string ensemble 2",
    "synthstrings 1",
    "synthstrings 2",
    "choir aahs",
    "voice oohs",
    "synth voice",
    "orchestra hit",
    "trumpet",
    "trombone",
    "tuba",
    "muted trumpet",
    "french horn",
    "brass section",
    "synthbrass 1",
    "synthbrass 2",
    "soprano sax",
    "alto sax",
    "tenor sax",
    "baritone sax",
    "oboe",
    "english horn",
    "bassoon",
    "clarinet",
    "piccolo",
    "flute",
    "recorder",
    "pan flute",
    "blown bottle",
    "shakuhachi",
    "whistle",
    "ocarina",
    "lead 1 (square)",
    "lead 2 (sawtooth)",
    "lead 3 (calliope)",
    "lead 4 (chiff)",
    "lead 5 (charang)",
    "lead 6 (voice)",
    "lead 7 (fifths)",
    "lead 8 (bass+lead)",
    "pad 1 (new age)",
    "pad 2 (warm)",
    "pad 3 (polysynth)",
    "pad 4 (choir)",
    "pad 5 (bowed)",
    "pad 6 (metallic)",
    "pad 7 (halo)",
    "pad 8 (sweep)",
    "fx 1 (rain)",
    "fx 2 (soundtrack)",
    "fx 3 (crystal)",
    "fx 4 (atmosphere)",
    "fx 5 (brightness)",
    "fx 6 (goblins)",
    "fx 7 (echoes)",
    "fx 8 (sci-fi)",
    "sitar",
    "banjo",
    "shamisen",
    "koto",
    "kalimba",
    "bagpipe",
    "fiddle",
    "shanai",
    "tinkle bell",
    "agogo",
    "steel drums",
    "woodblock",
    "taiko drum",
    "melodic tom",
    "synth drum",
    "reverse cymbal",
    "guitar fret noise",
    "breath noise",
    "seashore",
    "bird tweet",
    "telephone ring",
    "helicopter",
    "applause",
    "gunshot",
];

/// LilyPond MIDI instrument name for a zero-based melodic GM program.
pub fn gm_program_name(program: u8) -> Option<&'static str> {
    GM_PROGRAM_NAMES.get(usize::from(program)).copied()
}

/// Look up a zero-based melodic GM program by its exact LilyPond
/// `midiInstrument` name, ignoring ASCII case. Sample aliases do not match.
pub fn gm_program_by_name(name: &str) -> Option<u8> {
    GM_PROGRAM_NAMES
        .iter()
        .position(|candidate| candidate.eq_ignore_ascii_case(name))
        .map(|index| index as u8)
}

/// One of the sample banks used for score playback.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum SampleInstrument {
    #[default]
    Piano,
    Guitar,
    Violin,
    Cello,
    Flute,
    Ukulele,
    Drums,
}

impl SampleInstrument {
    /// Available banks in menu order.
    pub const ALL: &'static [Self] = &[
        Self::Piano,
        Self::Guitar,
        Self::Violin,
        Self::Cello,
        Self::Flute,
        Self::Ukulele,
        Self::Drums,
    ];

    /// Fixed keys select distinct sounds rather than pitches of one sound.
    pub fn is_keyed(self) -> bool {
        matches!(self, Self::Drums)
    }

    /// A saved override must preserve the key mapping of the original bank.
    pub fn compatible_with(self, other: Self) -> bool {
        self == other || (!self.is_keyed() && !other.is_keyed())
    }

    /// The instrument's key in the bundled sample catalog.
    pub fn catalog_key(self) -> &'static str {
        match self {
            Self::Piano => "piano",
            Self::Guitar => "guitar",
            Self::Violin => "violin",
            Self::Cello => "cello",
            Self::Flute => "flute",
            Self::Ukulele => "ukulele",
            Self::Drums => "drums",
        }
    }
}

/// Resolve an explicit instrument name without guessing from musical content.
pub fn sample_for_name(name: &str) -> Option<SampleInstrument> {
    match name.trim().to_lowercase().as_str() {
        "ukulele" | "uke" | "尤克里里" => Some(SampleInstrument::Ukulele),
        "guitar"
        | "acoustic guitar"
        | "acoustic guitar (nylon)"
        | "acoustic guitar (steel)"
        | "吉他"
        | "古典吉他"
        | "木吉他" => Some(SampleInstrument::Guitar),
        "violin" | "小提琴" => Some(SampleInstrument::Violin),
        "cello" | "violoncello" | "大提琴" => Some(SampleInstrument::Cello),
        "flute" | "长笛" => Some(SampleInstrument::Flute),
        "piano" | "acoustic grand" | "acoustic grand piano" | "钢琴" => {
            Some(SampleInstrument::Piano)
        }
        _ => None,
    }
}

/// Resolve a General MIDI program to a supported sample bank.
pub fn sample_for_program(program: u8) -> Option<SampleInstrument> {
    match program {
        0..=7 => Some(SampleInstrument::Piano),
        24 | 25 => Some(SampleInstrument::Guitar),
        40 => Some(SampleInstrument::Violin),
        42 => Some(SampleInstrument::Cello),
        73 => Some(SampleInstrument::Flute),
        _ => None,
    }
}

/// GM program families, plus the separate percussion channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "kebab-case")]
pub enum InstrumentFamily {
    Piano,
    ChromaticPercussion,
    Organ,
    Guitar,
    Bass,
    Strings,
    Ensemble,
    Brass,
    Reed,
    Pipe,
    SynthLead,
    SynthPad,
    SynthEffects,
    Ethnic,
    Percussive,
    SoundEffects,
    Percussion,
}

impl InstrumentFamily {
    /// Resolve the GM program group or the percussion channel.
    pub fn from_midi(channel: u8, program: Option<u8>) -> Option<Self> {
        use InstrumentFamily::*;
        if is_percussion_channel(channel) {
            return Some(Percussion);
        }
        [
            Piano,
            ChromaticPercussion,
            Organ,
            Guitar,
            Bass,
            Strings,
            Ensemble,
            Brass,
            Reed,
            Pipe,
            SynthLead,
            SynthPad,
            SynthEffects,
            Ethnic,
            Percussive,
            SoundEffects,
        ]
        .get(usize::from(program.unwrap_or(0) / 8))
        .copied()
    }
}

/// A written part's instrument, independent of its playback sample bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotationInstrument {
    Piano,
    Drums,
    Violin,
    Cello,
    Flute,
    Piccolo,
    /// A GM guitar program (24–31).
    Guitar(u8),
    /// A melodic GM program without specialized notation rules.
    GeneralMidi(u8),
}

/// Default written staff layout for a notation instrument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotationStaff {
    Grand,
    Treble,
    Bass,
    /// Treble clef sounding one octave below written pitch.
    Guitar,
    Percussion,
}

impl NotationInstrument {
    /// GM channel 10 selects a percussion map regardless of the kit program.
    /// Melodic channels start at program zero until a program change.
    pub fn from_midi(channel: u8, program: Option<u8>) -> Result<Self, AppError> {
        if is_percussion_channel(channel) {
            Ok(Self::Drums)
        } else {
            Self::from_program(program.unwrap_or(0))
        }
    }

    /// Resolve a zero-based melodic GM program. A missing program is
    /// handled by the MIDI reader separately from an invalid program.
    pub fn from_program(program: u8) -> Result<Self, AppError> {
        Ok(match program {
            0 => Self::Piano,
            24..=31 => Self::Guitar(program),
            40 => Self::Violin,
            42 => Self::Cello,
            72 => Self::Piccolo,
            73 => Self::Flute,
            128.. => return Err(AppError::invalid("invalid General MIDI program")),
            _ => Self::GeneralMidi(program),
        })
    }

    /// Zero-based melodic program. The percussion channel uses kit keys.
    pub fn program(self) -> Option<u8> {
        Some(match self {
            Self::Piano => 0,
            Self::Guitar(program) | Self::GeneralMidi(program) => program,
            Self::Violin => 40,
            Self::Cello => 42,
            Self::Piccolo => 72,
            Self::Flute => 73,
            Self::Drums => return None,
        })
    }

    /// LilyPond midiInstrument value. Reject inconsistent manual variants.
    pub fn midi_instrument(self) -> Result<&'static str, AppError> {
        let Some(program) = self.program() else {
            return Ok("drums");
        };
        if Self::from_program(program)? != self {
            return Err(AppError::invalid(
                "inconsistent notation instrument and MIDI program",
            ));
        }
        gm_program_name(program).ok_or_else(|| AppError::invalid("invalid General MIDI program"))
    }

    /// Part label shared by MusicXML and LilyPond staff settings.
    pub fn name(self) -> Result<&'static str, AppError> {
        let midi = self.midi_instrument()?;
        Ok(match self {
            Self::Piano => "Piano",
            Self::Drums => "Drums",
            Self::Violin => "Violin",
            Self::Cello => "Cello",
            Self::Flute => "Flute",
            Self::Piccolo => "Piccolo",
            Self::Guitar(_) => "Guitar",
            Self::GeneralMidi(_) => midi,
        })
    }

    /// Written clefs and staff grouping. Generic programs use concert pitch.
    pub fn staff(self) -> NotationStaff {
        match self {
            Self::Piano => NotationStaff::Grand,
            Self::Drums => NotationStaff::Percussion,
            Self::Guitar(_) => NotationStaff::Guitar,
            Self::Cello | Self::GeneralMidi(32..=39 | 43 | 58 | 70) => NotationStaff::Bass,
            _ => NotationStaff::Treble,
        }
    }

    /// Number of staves used by this part.
    pub fn staff_count(self) -> usize {
        if self.staff() == NotationStaff::Grand {
            2
        } else {
            1
        }
    }

    /// MusicXML instrument-sound when the mapping is known.
    pub fn musicxml_sound(self) -> Option<&'static str> {
        match self {
            Self::Piano => Some("keyboard.piano"),
            Self::Guitar(_) => Some("pluck.guitar"),
            Self::Violin => Some("strings.violin"),
            Self::Cello => Some("strings.cello"),
            Self::Flute => Some("wind.flutes.flute"),
            Self::Piccolo => Some("wind.flutes.piccolo"),
            Self::GeneralMidi(_) | Self::Drums => None,
        }
    }

    /// Resolve an unpitched MIDI key, returning `None` for melodic instruments.
    /// A key outside the supported kit is an error.
    pub fn unpitched(self, key: u8) -> Result<Option<UnpitchedSound>, AppError> {
        match self {
            Self::Drums => DrumSound::from_midi(key)
                .map(|sound| Some(sound.into()))
                .ok_or_else(|| AppError::unsupported(format!("unmapped drum MIDI key {key}"))),
            _ => Ok(None),
        }
    }

    /// Bundled bank if available. Callers decide how to present missing sounds.
    pub fn sample(self) -> Option<SampleInstrument> {
        match self {
            Self::Drums => Some(SampleInstrument::Drums),
            _ => self.program().and_then(sample_for_program),
        }
    }
}

/// Management view of a built-in or independently installed sample library.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SoundStatus {
    pub instrument: SampleInstrument,
    pub name: String,
    pub sources: Vec<String>,
    pub license: String,
    pub license_url: String,
    pub download_bytes: u32,
    /// Uncompressed size of the currently installed optional sound.
    pub installed_bytes: u64,
    pub installed: bool,
    pub enabled: bool,
    pub damaged: bool,
    pub update_available: bool,
    pub downloading: bool,
    pub progress: u8,
    pub error: Option<String>,
}

/// Local action on a single optional sample bank.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SoundAction {
    Enable,
    Disable,
    Update,
    Cancel,
    Delete,
}
