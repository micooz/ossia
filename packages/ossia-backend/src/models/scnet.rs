//! Installed SCNet ONNX release metadata.
use std::path::{Path, PathBuf};

pub const REVISION: &str = "71f2e6075190fa6649ed64452e02a0806ca986e7";
pub const REPOSITORY: &str = "ossia-music/scnet-onnx";
pub const FILENAME: &str = "scnet.onnx";
pub const ADAPTER_VERSION: &str = "1";
pub const FILES: [(&str, u64, &str); 1] = [(
    FILENAME,
    42_826_832,
    "e4f1dfaa55ff228381e1d6278488c00683d5268efbda2bf4f084c88ffb9f3656",
)];

pub use super::audio_models::Release;

/// Supported exports, oldest first.
pub const RELEASES: &[Release] = &[Release {
    repository: REPOSITORY,
    revision: REVISION,
    files: &FILES,
}];

pub const BUNDLE: super::audio_models::Bundle = super::audio_models::Bundle {
    id: "scnet",
    releases: RELEASES,
};

pub fn target() -> &'static Release {
    BUNDLE.target()
}

pub fn installed_release(home: &Path) -> Option<&'static Release> {
    BUNDLE.installed_release(home)
}

pub fn release_dir(home: &Path, release: &Release) -> PathBuf {
    BUNDLE.release_dir(home, release)
}

pub fn model_path(home: &Path, release: &Release) -> PathBuf {
    release_dir(home, release).join(release.files[0].0)
}

pub fn installed(home: &Path) -> bool {
    installed_release(home).is_some()
}
