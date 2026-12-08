use crate::*;

/// Local Beat This! model installation state.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct BeatThisStatus {
    pub description_key: crate::DependencyDescriptionKey,
    pub recommended: bool,
    pub supported: bool,
    pub enabled: bool,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub installed_source: Option<String>,
    pub target_version: String,
    pub target_source: String,
    pub update_available: bool,
    pub downloading: bool,
    pub progress: u8,
    pub error: Option<String>,
    pub cleanup_error: Option<String>,
}

/// Model files required for local Beat This! inference.
pub const BEAT_THIS_LOGMEL_FILE: &str = "logmel.onnx";
pub const BEAT_THIS_MODEL_FILE: &str = "beat_this_final0.onnx";
/// Time scaling of the activation views, in serialized order.
pub const BEAT_THIS_SCALES: [f64; 7] = [0.5, 2.0 / 3.0, 0.8, 1.0, 1.25, 1.5, 2.0];
/// Activation frames per second after alignment to the input audio.
pub const BEAT_THIS_FPS: f64 = 50.0;
/// Index of the unscaled activation view.
pub const BEAT_THIS_NORMAL_VIEW: usize = 3;

/// Time-aligned beat and downbeat logits for each time-scaled view.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeatThisActivations {
    pub frames: usize,
    pub views: Vec<Vec<[f32; 2]>>,
}

/// Output exchanged between the beat worker and notation engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeatThisOutput {
    pub activations: BeatThisActivations,
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
}
