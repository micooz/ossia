//! LilyPond's default drums-style, independent of playback sample availability.
//! Positions count diatonic steps from the middle line.
use crate::*;

// Declaration order chooses the canonical spelling when MIDI loses a distinction.
macro_rules! kit {
    ($($variant:ident $short:literal $long:literal $key:literal $position:expr, $head:literal $en:literal $zh:literal),+ $(,)?) => {
        /// A written drum stroke. Several strokes may trigger the same MIDI key.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
        pub enum DrumSound {
            $(#[serde(rename = $short)] $variant),+
        }

        impl DrumSound {
            /// All supported spellings, in canonical order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Parse a LilyPond drum pitch in drum mode.
            pub fn from_lily(value: &str) -> Option<Self> {
                match value {
                    $($short | $long => Some(Self::$variant),)+
                    _ => None,
                }
            }
            /// Canonical short LilyPond spelling.
            pub fn lily(self) -> &'static str { match self { $(Self::$variant => $short),+ } }
            fn long_name(self) -> &'static str { match self { $(Self::$variant => $long),+ } }
            /// MIDI key (zero based).
            pub fn midi(self) -> u8 { match self { $(Self::$variant => $key),+ } }
            /// Staff position in LilyPond's default drum style.
            pub fn position(self) -> i8 { match self { $(Self::$variant => $position),+ } }
            /// Corresponding MusicXML notehead.
            pub fn notehead(self) -> &'static str { match self { $(Self::$variant => $head),+ } }
            /// English display name.
            pub fn name(self) -> &'static str { match self { $(Self::$variant => $en),+ } }
            /// Simplified Chinese display name.
            pub fn name_zh(self) -> &'static str { match self { $(Self::$variant => $zh),+ } }
        }
    }
}

kit! {
    AcousticKick "bda" "acousticbassdrum" 35 -3, "normal" "Acoustic Bass Drum" "原声底鼓",
    Kick "bd" "bassdrum" 36 -3, "normal" "Bass Drum" "底鼓",
    SideStick "ss" "sidestick" 37 1, "x" "Side Stick" "军鼓边击",
    Snare "sn" "snare" 38 1, "normal" "Snare" "军鼓",
    AcousticSnare "sna" "acousticsnare" 38 1, "normal" "Acoustic Snare" "原声军鼓",
    HandClap "hc" "handclap" 39 1, "triangle" "Hand Clap" "拍手",
    ElectricSnare "sne" "electricsnare" 40 1, "normal" "Electric Snare" "电子军鼓",
    LowFloorTom "tomfl" "lowfloortom" 41 -4, "normal" "Low Floor Tom" "低音落地通鼓",
    HiHat "hh" "hihat" 42 3, "x" "Hi-Hat" "踩镲",
    ClosedHiHat "hhc" "closedhihat" 42 3, "x" "Closed Hi-Hat" "闭合踩镲",
    HighFloorTom "tomfh" "highfloortom" 43 -2, "normal" "High Floor Tom" "高音落地通鼓",
    PedalHiHat "hhp" "pedalhihat" 44 -5, "x" "Pedal Hi-Hat" "脚踩镲",
    SplashHiHat "hhs" "splashhihat" 44 -5, "x" "Splash Hi-Hat" "脚开镲",
    LowTom "toml" "lowtom" 45 -1, "normal" "Low Tom" "低音通鼓",
    OpenHiHat "hho" "openhihat" 46 3, "x" "Open Hi-Hat" "开放踩镲",
    HalfOpenHiHat "hhho" "halfopenhihat" 46 3, "circle-x" "Half-Open Hi-Hat" "半开踩镲",
    LowMidTom "tomml" "lowmidtom" 47 0, "normal" "Low-Mid Tom" "中低音通鼓",
    HighMidTom "tommh" "himidtom" 48 2, "normal" "Hi-Mid Tom" "中高音通鼓",
    Crash "cymc" "crashcymbal" 49 5, "circle-x" "Crash Cymbal 1" "强音镲 1",
    CrashA "cymca" "crashcymbala" 49 5, "circle-x" "Crash Cymbal A" "强音镲 A",
    HighTom "tomh" "hightom" 50 4, "normal" "High Tom" "高音通鼓",
    Ride "cymr" "ridecymbal" 51 5, "x" "Ride Cymbal 1" "叮叮镲 1",
    RideA "cymra" "ridecymbala" 51 5, "x" "Ride Cymbal A" "叮叮镲 A",
    China "cymch" "chinesecymbal" 52 5, "normal" "Chinese Cymbal" "中国镲",
    RideBell "rb" "ridebell" 53 5, "normal" "Ride Bell" "镲帽",
    Splash "cyms" "splashcymbal" 55 5, "diamond" "Splash Cymbal" "水镲",
    Cowbell "cb" "cowbell" 56 5, "triangle" "Cowbell" "牛铃",
    CrashB "cymcb" "crashcymbalb" 57 5, "x" "Crash Cymbal 2" "强音镲 2",
    Vibraslap "vibs" "vibraslap" 58 4, "diamond" "Vibraslap" "振颚器",
    RideB "cymrb" "ridecymbalb" 59 5, "x" "Ride Cymbal 2" "叮叮镲 2",
}

impl DrumSound {
    /// MusicXML technical marking and placement for this written stroke.
    pub fn musicxml_technique(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::ClosedHiHat => Some(("stopped", "above")),
            Self::OpenHiHat => Some(("open-string", "above")),
            Self::SplashHiHat => Some(("open-string", "below")),
            _ => None,
        }
    }

    /// Canonical drum spelling for a General MIDI percussion key.
    pub fn from_midi(key: u8) -> Option<Self> {
        Self::ALL.iter().copied().find(|d| d.midi() == key)
    }

    /// All recognized spellings, including the ones used by external score writers.
    pub fn aliases(self) -> impl Iterator<Item = &'static str> {
        let extra: &[&str] = match self {
            Self::Kick => &["kick", "kickdrum", "bassdrum1"],
            Self::Snare => &["snaredrum"],
            Self::Ride => &["ride"],
            Self::Crash => &["crash"],
            _ => &[],
        };
        [self.lily(), self.long_name(), self.name(), self.name_zh()]
            .into_iter()
            .chain(extra.iter().copied())
    }

    /// Resolve explicit sound names independently of staff position.
    pub fn from_name(name: &str) -> Option<Self> {
        let compact = |s: &str| s.to_ascii_lowercase().replace([' ', '-', '_'], "");
        let key = compact(name.trim());
        Self::from_lily(&key).or_else(|| {
            Self::ALL
                .iter()
                .copied()
                .find(|sound| sound.aliases().any(|alias| compact(alias) == key))
        })
    }

    /// Default lower voice for pedal strokes.
    pub fn foot(self) -> bool {
        matches!(self.midi(), 35 | 36 | 44)
    }
}

impl From<DrumSound> for UnpitchedSound {
    fn from(sound: DrumSound) -> Self {
        Self {
            id: sound.lily().into(),
            name: sound.name().into(),
            name_zh: Some(sound.name_zh().into()),
        }
    }
}
