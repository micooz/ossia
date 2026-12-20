//! Installed SCNet ONNX release metadata.
use std::path::{Path, PathBuf};

pub const REVISION: &str = "2ae8b2eb35e442bafc84b5d0eb5121e2d0557107";
pub const REPOSITORY: &str = "ossia-music/scnet-onnx";
pub const FILENAME: &str = "scnet.int8.onnx";
pub const ADAPTER_VERSION: &str = "1";
pub const FILES: [(&str, u64, &str); 1] = [(
    FILENAME,
    12_900_277,
    "98228931494151762a1c4ab1ec7899a894b1f81fd4a509921a9d2f9bacc50845",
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
