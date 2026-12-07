//! Pinned local piano transcription model.
use std::path::{Path, PathBuf};

pub const REPOSITORY: &str = "ossia-music/piano-transcription-onnx";
pub const REVISION: &str = "909c172ce0fc045c2953644aa7b9c85a7d428447";
pub const FILENAME: &str = "piano_transcription.onnx";
pub const SIZE: u64 = 154_214_202;
pub const SHA256: &str = "0e451a3dc04c4eba1b7ba980264ccaeafe45b115252d3d5892bbc5764c45356e";
pub const ADAPTER_VERSION: &str = "1";

/// A compatible piano model export and the worker interface it expects.
pub struct Release {
    pub repository: &'static str,
    pub revision: &'static str,
    pub filename: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub adapter_version: &'static str,
}

/// Compatible releases, oldest first; the last release is the download target.
pub const RELEASES: &[Release] = &[
    Release {
        repository: "LanOss/mobimml-piano-transcription",
        revision: "7dff58faf160d4c0bf13be48e30e614faecdba72",
        filename: FILENAME,
        size: 154_214_201,
        sha256: "6ec4f07640837df2fcd2cede9c540865acff341def93fbd6432548dee169195a",
        adapter_version: "1",
    },
    Release {
        repository: REPOSITORY,
        revision: REVISION,
        filename: FILENAME,
        size: SIZE,
        sha256: SHA256,
        adapter_version: ADAPTER_VERSION,
    },
];

pub fn target() -> &'static Release {
    &RELEASES[RELEASES.len() - 1]
}

pub fn release_dir(home: &Path, release: &Release) -> PathBuf {
    crate::model_paths::audio(home, "mobimml-piano").join(release.revision)
}

pub fn installed_release(home: &Path) -> Option<&'static Release> {
    if !crate::audio_models::supported() {
        return None;
    }
    RELEASES.iter().rev().find(|release| {
        std::fs::metadata(release_dir(home, release).join(release.filename))
            .is_ok_and(|m| m.is_file() && m.len() == release.size)
    })
}

pub fn active(home: &Path) -> &'static Release {
    installed_release(home).unwrap_or_else(target)
}

pub fn model_dir(home: &Path) -> PathBuf {
    release_dir(home, active(home))
}

pub fn installed(home: &Path) -> bool {
    installed_release(home).is_some()
}
