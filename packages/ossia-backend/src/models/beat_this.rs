//! Metadata for the optional local Beat This! beat detector.

use std::path::{Path, PathBuf};

pub const REPOSITORY: &str = "ossia-music/beat-this-onnx";
pub const REVISION: &str = "9279159bf762d06d5155e609c7b69d9cbc24c0ee";
pub const FILES: [(&str, u64, &str); 2] = [
    (
        ossia_types::BEAT_THIS_LOGMEL_FILE,
        4_468_053,
        "e81a3d5994942dbe6017cad26f7d2fcedcae6cecd8cddcd1c315c85ee8bc8474",
    ),
    (
        ossia_types::BEAT_THIS_MODEL_FILE,
        83_162_700,
        "965eb62562029092f13a49651f1de5b02a19076cf07bd257fcae82edf2def66f",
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
#[path = "../../tests/models/beat_this.rs"]
mod tests;
