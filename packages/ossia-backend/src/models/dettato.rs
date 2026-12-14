//! Installed Dettato ONNX release metadata.
use std::path::{Path, PathBuf};

pub const REVISION: &str = "2fccf1bf9e2532fc44fcf69f7bda63e921dde6c1";
pub const REPOSITORY: &str = "ossia-music/dettato-onnx";
pub const ADAPTER_VERSION: &str = "1";
pub const FILES: [(&str, u64, &str); 5] = [
    (
        "drums.onnx",
        47_609_699,
        "09b071954caea74a42cbab470bb2118aa62f4ec593e1a509fcd396c76b58d10b",
    ),
    (
        "evidence.onnx",
        19_960_297,
        "a57abdf549e0eaac0ccc1b1d3673c2713ae0987fe3ae0a4bfa529fa99b4ec6e9",
    ),
    (
        "grouper-head.json",
        795_828,
        "89d783a59489856770544181af8ba4dbbbd6cf4c903c19c9a7c973d25c9e66f1",
    ),
    (
        "grouper.onnx",
        32_131_428,
        "730c6ccd899afb9ea1060d4b9903b481dde8b5536d73f6f1d8ef9a4243499c86",
    ),
    (
        "transcriber-taps.onnx",
        81_872_415,
        "e15f791010bec6c420508cbd5db2c14ff6282a1dcf0c54db9d909bff6292c73c",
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
    id: "dettato",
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
