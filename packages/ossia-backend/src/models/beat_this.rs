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

/// An export whose worker interface is supported by this application.
pub struct Release {
    pub repository: &'static str,
    pub revision: &'static str,
    pub files: &'static [(&'static str, u64, &'static str)],
}

/// Compatible exports, oldest first; append the target when publishing an update.
pub const RELEASES: &[Release] = &[
    Release {
        repository: "nilsbc/beat-this-onnx",
        revision: "0d66b58ee1b3b42ec5e82334949626295f3ed82b",
        files: &[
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
        ],
    },
    Release {
        repository: REPOSITORY,
        revision: REVISION,
        files: &FILES,
    },
];

/// Export installed by a new download or an explicit update.
pub fn target() -> &'static Release {
    &RELEASES[RELEASES.len() - 1]
}

fn installed_from<'a>(home: &Path, releases: &'a [Release]) -> Option<&'a Release> {
    releases.iter().rev().find(|release| {
        let dir = crate::model_paths::audio(home, "beat-this").join(release.revision);
        release.files.iter().all(|(name, size, _)| {
            std::fs::metadata(dir.join(name))
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() == *size)
        })
    })
}

/// Newest compatible export currently present on disk.
pub fn installed_release(home: &Path) -> Option<&'static Release> {
    crate::audio_models::supported()
        .then(|| installed_from(home, RELEASES))
        .flatten()
}

/// Directory for a specific compatible export.
pub fn release_dir(home: &Path, release: &Release) -> PathBuf {
    crate::model_paths::audio(home, "beat-this").join(release.revision)
}

pub fn model_dir(home: &Path) -> PathBuf {
    release_dir(home, installed_release(home).unwrap_or_else(target))
}

pub fn installed(home: &Path) -> bool {
    installed_release(home).is_some()
}

#[cfg(test)]
#[path = "../../tests/models/beat_this.rs"]
mod tests;
