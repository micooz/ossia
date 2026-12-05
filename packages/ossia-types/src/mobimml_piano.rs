use crate::*;

/// Local MobiMML piano model installation state.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct MobimmlPianoStatus {
    pub supported: bool,
    pub enabled: bool,
    pub installed: bool,
    pub downloading: bool,
    pub progress: u8,
    pub error: Option<String>,
}
