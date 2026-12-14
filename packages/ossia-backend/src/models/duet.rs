//! Installed DuET ONNX release metadata.
use std::path::{Path, PathBuf};

/// Revision of the verified DuET ONNX export.
pub const REVISION: &str = "epoch83-v1";
/// Intended upstream repository for this export.
pub const REPOSITORY: &str = "ossia-music/duet-onnx";
/// Required files, sizes and SHA-256 digests.
pub const FILES: [(&str, u64, &str); 3] = [
    (
        "encoder.onnx",
        283_330_094,
        "122f12d10248f1b33e969484a25ea67fd84fe6a4e713c0b79f89f31463dd9ac6",
    ),
    (
        "cross-cache.onnx",
        16_868_870,
        "d2d0afca2ce6a5dad7e7f44c30330fec83fc49ca0bc6869ce20257e6b952fcf9",
    ),
    (
        "decoder-cached.onnx",
        125_778_030,
        "f4b78ec9c80aa8775be39a9dfc1d63a12a02f93f118262abcd2975f45dcb86f4",
    ),
];

pub use super::audio_models::Release;

/// Supported exports, oldest first.
pub const RELEASES: &[Release] = &[Release {
    repository: REPOSITORY,
    revision: REVISION,
    files: &FILES,
}];

pub const BUNDLE: super::audio_models::Bundle = super::audio_models::Bundle {
    id: "duet",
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

/// Path for the verified model files.
pub fn model_dir(home: &Path) -> PathBuf {
    release_dir(home, installed_release(home).unwrap_or_else(target))
}

/// Whether all DuET files are present on a supported platform.
pub fn installed(home: &Path) -> bool {
    installed_release(home).is_some()
}
