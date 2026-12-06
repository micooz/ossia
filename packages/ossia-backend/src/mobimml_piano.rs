//! Pinned local piano transcription model.
use std::path::{Path, PathBuf};

pub const REPOSITORY: &str = "LanOss/mobimml-piano-transcription";
pub const REVISION: &str = "7dff58faf160d4c0bf13be48e30e614faecdba72";
pub const FILENAME: &str = "piano_transcription.onnx";
pub const SIZE: u64 = 154_214_201;
pub const SHA256: &str = "6ec4f07640837df2fcd2cede9c540865acff341def93fbd6432548dee169195a";
pub const ADAPTER_VERSION: &str = "1";

pub fn model_dir(home: &Path) -> PathBuf {
    crate::model_paths::audio(home, "mobimml-piano").join(REVISION)
}

pub fn installed(home: &Path) -> bool {
    crate::audio_models::supported()
        && std::fs::metadata(model_dir(home).join(FILENAME))
            .is_ok_and(|m| m.is_file() && m.len() == SIZE)
}
