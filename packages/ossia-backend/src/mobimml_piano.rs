//! Pinned local piano transcription model.
use std::path::{Path, PathBuf};

pub const REPOSITORY: &str = "ossia-music/piano-transcription-onnx";
pub const REVISION: &str = "909c172ce0fc045c2953644aa7b9c85a7d428447";
pub const FILENAME: &str = "piano_transcription.onnx";
pub const SIZE: u64 = 154_214_202;
pub const SHA256: &str = "0e451a3dc04c4eba1b7ba980264ccaeafe45b115252d3d5892bbc5764c45356e";
pub const ADAPTER_VERSION: &str = "1";

pub fn model_dir(home: &Path) -> PathBuf {
    crate::model_paths::audio(home, "mobimml-piano").join(REVISION)
}

pub fn installed(home: &Path) -> bool {
    crate::audio_models::supported()
        && std::fs::metadata(model_dir(home).join(FILENAME))
            .is_ok_and(|m| m.is_file() && m.len() == SIZE)
}
