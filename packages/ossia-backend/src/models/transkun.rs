//! Installed Transkun v2 ONNX release metadata.
use std::path::{Path, PathBuf};

pub const REVISION: &str = "adc369fe4e717eccd03c6ccae3d1a178c1a75bc3";
pub const REPOSITORY: &str = "ossia-music/transkun-onnx";
pub const ADAPTER_VERSION: &str = "1";
pub const FILES: [(&str, u64, &str); 5] = [
    (
        "freq2mels.f32",
        1_876_884,
        "449f2a5269cde41f6705cfde7157240ce7c8930f20b50909d57e633395bbf0f4",
    ),
    (
        "symbols.i32",
        360,
        "cd2920adac71c7495a8fbf9586d04c2737a9440d280fdc4a619f636837b98fee",
    ),
    (
        "transkun-heads.onnx",
        3_439_338,
        "4b661adf86a0cc6c8016f14c6f3db6700aac039e7d19dce0a1370803d03aa3e1",
    ),
    (
        "transkun.onnx",
        52_751_470,
        "0432dad85ef3fb043f01fbdafd270c0185df20bb0c5c68b5a750cabc76f5cd7d",
    ),
    (
        "windows.f32",
        98_304,
        "b059ebf1e5550a8186b120ddf3f068dd9075e72338051bcd0349c1f436ddb14f",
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
    id: "transkun",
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
