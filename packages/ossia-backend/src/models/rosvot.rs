//! Installed ROSVOT singing voice transcription ONNX release metadata.
use std::path::{Path, PathBuf};

pub const REVISION: &str = "f7f68d1b669c660fb47834dbbdb17f84312f25eb";
pub const REPOSITORY: &str = "ossia-music/rosvot-onnx";
pub const ADAPTER_VERSION: &str = "1";
pub const FILES: [(&str, u64, &str); 6] = [
    (
        "rmvpe-mel.f32",
        262_656,
        "c55a3144718abe0533df9badf907af51cf2d9100321b3412874e49ad57e07282",
    ),
    (
        "rmvpe.onnx",
        180_956_901,
        "2cdd44d3fa2a963bd6ae4a7c681f132e5fc6310cf61091e6d134393777946cd9",
    ),
    (
        "rosvot-encoder.onnx",
        51_511_057,
        "5ff663d6d711de773c1c938e9bcf29bf06c630407dd64b96c042db9ab4e90942",
    ),
    (
        "rosvot-mel.f32",
        41_120,
        "8491f3a1610a4f04f906a6997ffc5e75610af446541be0def7595aa72ea14e4a",
    ),
    (
        "rosvot-pitch.onnx",
        1_938_730,
        "0a01304c2ece4eca25b5aac7952d8cbab8bb7230487c2c9061be38e15832502c",
    ),
    (
        "rwbd.onnx",
        45_178_773,
        "f1ed10ea6bce17b30d24742a868e69cc147115256a3957806fa630bf6168eee5",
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
    id: "rosvot",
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
