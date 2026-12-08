use crate::*;

/// Real-ESRGAN model variant.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS,
)]
#[serde(rename_all = "kebab-case")]
pub enum RealEsrganVariant {
    Fp32,
    #[serde(rename = "x4-fp32")]
    X4Fp32,
}

/// Download and selection state for one Real-ESRGAN model.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RealEsrganModelStatus {
    pub model: RealEsrganVariant,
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

/// Download and selection state for the Real-ESRGAN models.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RealEsrganInstallStatus {
    pub description_key: crate::DependencyDescriptionKey,
    pub supported: bool,
    pub enabled: bool,
    pub models: Vec<RealEsrganModelStatus>,
}
