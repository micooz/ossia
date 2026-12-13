use crate::*;

/// Supported local MuScriptor model exports.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Default,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
    ts_rs::TS,
)]
#[serde(rename_all = "kebab-case")]
pub enum MuscriptorVariant {
    SmallFp32,
    #[default]
    MediumInt4,
    MediumFp16,
    MediumFp8,
}

impl MuscriptorVariant {
    pub fn id(self) -> &'static str {
        match self {
            Self::SmallFp32 => "small-fp32",
            Self::MediumInt4 => "medium-int4",
            Self::MediumFp16 => "medium-fp16",
            Self::MediumFp8 => "medium-fp8",
        }
    }
}

/// State of the selected MuScriptor model.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct MuscriptorInstallStatus {
    pub description_key: crate::DependencyDescriptionKey,
    pub model: MuscriptorVariant,
    pub installed_models: Vec<MuscriptorVariant>,
    pub supported: bool,
    pub enabled: bool,
    pub installed: bool,
    pub downloading: bool,
    pub progress: u8,
    pub error: Option<String>,
    pub models: Vec<MuscriptorModelStatus>,
}

/// Installation state and user selection for one MuScriptor model.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct MuscriptorModelStatus {
    pub model: MuscriptorVariant,
    pub recommended: bool,
    pub enabled: bool,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub installed_source: Option<String>,
    pub target_version: String,
    pub target_source: String,
    pub update_available: bool,
    pub downloading: bool,
    pub waiting: bool,
    pub progress: u8,
    pub error: Option<String>,
    pub cleanup_error: Option<String>,
}

/// Canonical MuScriptor instrument group names and conditioning IDs.
pub const MUSCRIPTOR_INSTRUMENT_GROUPS: [(&str, u32); 35] = [
    ("acoustic_piano", 0),
    ("electric_piano", 1),
    ("chromatic_percussion", 2),
    ("organ", 3),
    ("acoustic_guitar", 4),
    ("clean_electric_guitar", 5),
    ("distorted_electric_guitar", 6),
    ("acoustic_bass", 7),
    ("electric_bass", 8),
    ("violin", 9),
    ("viola", 10),
    ("cello", 11),
    ("contrabass", 12),
    ("orchestral_harp", 13),
    ("timpani", 14),
    ("string_ensemble", 15),
    ("synth_strings", 16),
    ("voice", 17),
    ("orchestra_hit", 18),
    ("trumpet", 19),
    ("trombone", 20),
    ("tuba", 21),
    ("french_horn", 22),
    ("brass_section", 23),
    ("soprano_and_alto_sax", 24),
    ("tenor_sax", 25),
    ("baritone_sax", 26),
    ("oboe", 27),
    ("english_horn", 28),
    ("bassoon", 29),
    ("clarinet", 30),
    ("flutes", 31),
    ("synth_lead", 32),
    ("synth_pad", 33),
    ("drums", 36),
];

/// SMF text event carrying the count of unassignable melodic notes through the transcription cache.
pub const MUSCRIPTOR_OMITTED_NOTES: &str = "ossia:muscriptor:omitted-pitches=";
