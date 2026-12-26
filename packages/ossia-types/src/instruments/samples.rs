use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One of the sample banks used for score playback.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum SampleInstrument {
    #[default]
    Piano,
    Guitar,
    Ukulele,
    Harp,
    Violin,
    Viola,
    Cello,
    Contrabass,
    Strings,
    Piccolo,
    Flute,
    Oboe,
    Clarinet,
    Bassoon,
    Horn,
    Trumpet,
    Trombone,
    Tuba,
    Celesta,
    Timpani,
    Glockenspiel,
    Xylophone,
    Marimba,
    Vibraphone,
    TubularBells,
    Drums,
    Erhu,
    Guzheng,
}

impl SampleInstrument {
    /// Gate overlap for connected pitches. Winds rearticulate faster than bowed strings.
    /// Zero also excludes decaying and one-shot samples from continuous dynamics.
    pub fn legato_seconds(self) -> f64 {
        use SampleInstrument::*;
        match self {
            Violin | Viola | Cello | Contrabass | Strings | Erhu => 0.038,
            Piccolo | Flute | Oboe | Clarinet | Bassoon => 0.018,
            Horn | Trumpet | Trombone | Tuba => 0.026,
            _ => 0.,
        }
    }

    /// Available banks in menu order.
    pub const ALL: &'static [Self] = &[
        Self::Piano,
        Self::Guitar,
        Self::Ukulele,
        Self::Harp,
        Self::Violin,
        Self::Viola,
        Self::Cello,
        Self::Contrabass,
        Self::Strings,
        Self::Piccolo,
        Self::Flute,
        Self::Oboe,
        Self::Clarinet,
        Self::Bassoon,
        Self::Horn,
        Self::Trumpet,
        Self::Trombone,
        Self::Tuba,
        Self::Celesta,
        Self::Timpani,
        Self::Glockenspiel,
        Self::Xylophone,
        Self::Marimba,
        Self::Vibraphone,
        Self::TubularBells,
        Self::Drums,
        Self::Erhu,
        Self::Guzheng,
    ];

    /// GM programs a non-GM sample bank commonly uses in LilyPond MIDI output.
    pub fn midi_fallback_programs(self) -> &'static [u8] {
        match self {
            Self::Ukulele => &[24, 25],
            Self::Erhu => &[40, 110],
            Self::Guzheng => &[46, 107],
            _ => &[],
        }
    }

    /// Representative GM-backed sample bank when matching MIDI clusters for a non-GM instrument.
    pub fn midi_fallback_sample(self) -> Self {
        match self {
            Self::Ukulele => Self::Guitar,
            Self::Erhu => Self::Violin,
            Self::Guzheng => Self::Harp,
            other => other,
        }
    }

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
            Self::Ukulele => "ukulele",
            Self::Harp => "harp",
            Self::Violin => "violin",
            Self::Viola => "viola",
            Self::Cello => "cello",
            Self::Contrabass => "contrabass",
            Self::Strings => "strings",
            Self::Piccolo => "piccolo",
            Self::Flute => "flute",
            Self::Oboe => "oboe",
            Self::Clarinet => "clarinet",
            Self::Bassoon => "bassoon",
            Self::Horn => "horn",
            Self::Trumpet => "trumpet",
            Self::Trombone => "trombone",
            Self::Tuba => "tuba",
            Self::Celesta => "celesta",
            Self::Timpani => "timpani",
            Self::Glockenspiel => "glockenspiel",
            Self::Xylophone => "xylophone",
            Self::Marimba => "marimba",
            Self::Vibraphone => "vibraphone",
            Self::TubularBells => "tubularbells",
            Self::Drums => "drums",
            Self::Erhu => "erhu",
            Self::Guzheng => "guzheng",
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
        "harp" | "orchestral harp" | "竖琴" => Some(SampleInstrument::Harp),
        "viola" | "中提琴" => Some(SampleInstrument::Viola),
        "contrabass" | "double bass" | "低音提琴" | "低音大提琴" => {
            Some(SampleInstrument::Contrabass)
        }
        "strings" | "string ensemble" | "string ensemble 1" | "string ensemble 2" | "弦乐"
        | "弦乐合奏" => Some(SampleInstrument::Strings),
        "piccolo" | "短笛" => Some(SampleInstrument::Piccolo),
        "oboe" | "双簧管" => Some(SampleInstrument::Oboe),
        "clarinet" | "单簧管" | "黑管" => Some(SampleInstrument::Clarinet),
        "bassoon" | "巴松" | "巴松管" | "大管" => Some(SampleInstrument::Bassoon),
        "horn" | "french horn" | "圆号" | "法国号" => Some(SampleInstrument::Horn),
        "trumpet" | "小号" => Some(SampleInstrument::Trumpet),
        "trombone" | "tenor trombone" | "长号" => Some(SampleInstrument::Trombone),
        "tuba" | "大号" => Some(SampleInstrument::Tuba),
        "celesta" | "celeste" | "钢片琴" => Some(SampleInstrument::Celesta),
        "timpani" | "kettledrums" | "定音鼓" => Some(SampleInstrument::Timpani),
        "glockenspiel" | "钟琴" => Some(SampleInstrument::Glockenspiel),
        "xylophone" | "木琴" => Some(SampleInstrument::Xylophone),
        "marimba" | "马林巴" | "马林巴琴" => Some(SampleInstrument::Marimba),
        "vibraphone" | "颤音铁琴" | "颤音琴" => Some(SampleInstrument::Vibraphone),
        "tubular bells" | "tubularbells" | "管钟琴" | "管钟" => {
            Some(SampleInstrument::TubularBells)
        }
        "piano" | "acoustic grand" | "acoustic grand piano" | "钢琴" => {
            Some(SampleInstrument::Piano)
        }
        "erhu" | "二胡" => Some(SampleInstrument::Erhu),
        "guzheng" | "zheng" | "古筝" => Some(SampleInstrument::Guzheng),
        _ => None,
    }
}

/// Resolve a General MIDI program to a supported sample bank.
pub fn sample_for_program(program: u8) -> Option<SampleInstrument> {
    match program {
        0..=7 => Some(SampleInstrument::Piano),
        8 => Some(SampleInstrument::Celesta),
        9 => Some(SampleInstrument::Glockenspiel),
        11 => Some(SampleInstrument::Vibraphone),
        12 => Some(SampleInstrument::Marimba),
        13 => Some(SampleInstrument::Xylophone),
        14 => Some(SampleInstrument::TubularBells),
        24 | 25 => Some(SampleInstrument::Guitar),
        40 => Some(SampleInstrument::Violin),
        41 => Some(SampleInstrument::Viola),
        42 => Some(SampleInstrument::Cello),
        43 => Some(SampleInstrument::Contrabass),
        46 => Some(SampleInstrument::Harp),
        47 => Some(SampleInstrument::Timpani),
        48 | 49 => Some(SampleInstrument::Strings),
        56 => Some(SampleInstrument::Trumpet),
        57 => Some(SampleInstrument::Trombone),
        58 => Some(SampleInstrument::Tuba),
        60 => Some(SampleInstrument::Horn),
        68 => Some(SampleInstrument::Oboe),
        70 => Some(SampleInstrument::Bassoon),
        71 => Some(SampleInstrument::Clarinet),
        72 => Some(SampleInstrument::Piccolo),
        73 => Some(SampleInstrument::Flute),
        _ => None,
    }
}
