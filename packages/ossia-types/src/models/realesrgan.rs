use crate::*;

/// Real-ESRGAN x2 model precision.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS,
)]
#[serde(rename_all = "kebab-case")]
pub enum RealEsrganVariant {
    Fp32,
    Fp16,
}

/// Download and selection state for one Real-ESRGAN model.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RealEsrganModelStatus {
    pub model: RealEsrganVariant,
    pub enabled: bool,
    pub installed: bool,
    pub downloading: bool,
    pub waiting: bool,
    pub progress: u8,
    pub error: Option<String>,
}

/// Download and selection state for the Real-ESRGAN models.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct RealEsrganInstallStatus {
    pub supported: bool,
    pub enabled: bool,
    pub models: Vec<RealEsrganModelStatus>,
}
