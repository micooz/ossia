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

/// A compatible managed export.
pub struct Release {
    pub repository: &'static str,
    pub revision: &'static str,
    pub files: &'static [(&'static str, u64, &'static str)],
}

/// Supported exports, oldest first.
pub const RELEASES: &[Release] = &[Release {
    repository: REPOSITORY,
    revision: REVISION,
    files: &FILES,
}];

/// Export selected for installation.
pub fn target() -> &'static Release {
    &RELEASES[RELEASES.len() - 1]
}

/// Installed compatible export.
pub fn installed_release(home: &Path) -> Option<&'static Release> {
    if !crate::audio_models::supported() {
        return None;
    }
    RELEASES.iter().rev().find(|release| {
        release.files.iter().all(|(name, size, _)| {
            std::fs::metadata(release_dir(home, release).join(name))
                .is_ok_and(|m| m.is_file() && m.len() == *size)
        })
    })
}

/// Directory of an export.
pub fn release_dir(home: &Path, release: &Release) -> PathBuf {
    crate::model_paths::audio(home, "duet").join(release.revision)
}

/// Path for the verified model files.
pub fn model_dir(home: &Path) -> PathBuf {
    release_dir(home, installed_release(home).unwrap_or_else(target))
}

/// Whether all DuET files are present on a supported platform.
pub fn installed(home: &Path) -> bool {
    installed_release(home).is_some()
}
