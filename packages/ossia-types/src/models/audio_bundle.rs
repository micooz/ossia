use crate::*;

/// Local audio source separation model.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS,
)]
#[serde(rename_all = "kebab-case")]
pub enum AudioSeparationModel {
    Scnet,
}

/// Requested output stem for audio source separation.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS,
)]
#[serde(rename_all = "kebab-case")]
pub enum AudioStem {
    Vocals,
    Accompaniment,
    Drums,
    Bass,
    Other,
}

impl AudioStem {
    /// Canonical lowercase stem name used for filenames and worker protocols.
    pub fn id(self) -> &'static str {
        match self {
            Self::Vocals => "vocals",
            Self::Accompaniment => "accompaniment",
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Other => "other",
        }
    }
}

/// Local multi-file audio model installation state.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct AudioBundleStatus {
    pub description_key: crate::DependencyDescriptionKey,
    pub recommended: bool,
    pub supported: bool,
    pub enabled: bool,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub installed_source: Option<String>,
    pub size_bytes: u32,
    pub target_version: String,
    pub target_source: String,
    pub update_available: bool,
    pub downloading: bool,
    pub progress: u8,
    pub error: Option<String>,
    pub cleanup_error: Option<String>,
}
