//! Installed Spotify Basic Pitch ONNX release metadata.
use std::path::{Path, PathBuf};

pub const REVISION: &str = "0de5dd089af67bde792eb9d5a6683b4eca4d8647";
pub const REPOSITORY: &str = "ossia-music/basic-pitch-onnx";
pub const ADAPTER_VERSION: &str = "1";
pub const FILES: [(&str, u64, &str); 1] = [(
    "nmp.onnx",
    230_444,
    "2c3c1d144bfa61ad236e92e169c13535c880469a12a047d4e73451f2c059a0ec",
)];

pub use super::audio_models::Release;

/// Supported exports, oldest first.
pub const RELEASES: &[Release] = &[Release {
    repository: REPOSITORY,
    revision: REVISION,
    files: &FILES,
}];

pub const BUNDLE: super::audio_models::Bundle = super::audio_models::Bundle {
    id: "basic-pitch",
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

pub fn active(home: &Path) -> &'static Release {
    installed_release(home).unwrap_or_else(target)
}

pub fn installed(home: &Path) -> bool {
    installed_release(home).is_some()
}

pub fn fingerprint(release: &Release) -> ossia_types::ContentHash {
    ossia_types::ContentHash::of(
        format!(
            "{}:{}:{}:{:?}",
            release.repository, release.revision, ADAPTER_VERSION, release.files
        )
        .as_bytes(),
    )
}
