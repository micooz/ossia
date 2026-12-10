use crate::*;

/// Local homr runtime and model installation state.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct HomrStatus {
    pub description_key: crate::DependencyDescriptionKey,
    pub supported: bool,
    pub enabled: bool,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub target_version: String,
    pub download_size: u64,
    pub installed_size: Option<u64>,
    pub update_available: bool,
    pub downloading: bool,
    pub progress: u8,
    pub error: Option<String>,
    pub cleanup_error: Option<String>,
}
