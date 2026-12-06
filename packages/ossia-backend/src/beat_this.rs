//! Metadata for the optional local Beat This! beat detector.

use std::path::{Path, PathBuf};

pub const REPOSITORY: &str = "nilsbc/beat-this-onnx";
pub const REVISION: &str = "0d66b58ee1b3b42ec5e82334949626295f3ed82b";
pub const FILES: [(&str, u64, &str); 2] = [
    (
        ossia_types::BEAT_THIS_LOGMEL_FILE,
        4_468_830,
        "f5afa499f5a42b05ea89a214561170cd4b76f92d67d3227f7c9833e8d79bbb43",
    ),
    (
        ossia_types::BEAT_THIS_MODEL_FILE,
        83_162_700,
        "a7e2c68b27f9db6a73416017f784ea8551a01373f4955a98db018827760c4a14",
    ),
];

pub fn model_dir(home: &Path) -> PathBuf {
    crate::model_paths::audio(home, "beat-this").join(REVISION)
}

pub fn installed(home: &Path) -> bool {
    crate::audio_models::supported()
        && FILES.iter().all(|(name, size, _)| {
            std::fs::metadata(model_dir(home).join(name))
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() == *size)
        })
}

#[cfg(test)]
#[path = "../tests/beat_this.rs"]
mod tests;
