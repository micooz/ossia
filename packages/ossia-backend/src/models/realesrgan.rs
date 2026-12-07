//! Metadata for the optional Real-ESRGAN ONNX models.

use ossia_types::RealEsrganVariant as Variant;
use std::path::{Path, PathBuf};

/// Published model repository and fixed revision.
pub const REPOSITORY: &str = "ossia-music/realesrgan-onnx";
pub const REVISION: &str = "b87499df2d33499ec1af6e6478d803c09223a519";

/// A compatible export of both image enhancement variants.
pub struct Release {
    pub repository: &'static str,
    pub revision: &'static str,
    pub fp32: (&'static str, u64, &'static str),
    pub x4_fp32: Option<(&'static str, u64, &'static str)>,
}

impl Release {
    pub fn file(&self, variant: Variant) -> Option<(&'static str, u64, &'static str)> {
        match variant {
            Variant::Fp32 => Some(self.fp32),
            Variant::X4Fp32 => self.x4_fp32,
        }
    }
}

/// Compatible exports, oldest first; the last entry is the download target.
pub const RELEASES: &[Release] = &[
    Release {
        repository: "skillsafe-ai/realesrgan-x2plus",
        revision: "8166b63ed4baafea3c2867a01050c6af919527d7",
        fp32: (
            "model.onnx",
            67_076_136,
            "7eb5e9eb507df603c0c04b49b23c86a362e0a01575bfbbac891d970f9c331888",
        ),
        x4_fp32: None,
    },
    Release {
        repository: REPOSITORY,
        revision: REVISION,
        fp32: (
            "realesrgan_x2_fp32.onnx",
            67_075_989,
            "324915896310b5fe5e23b9a8e3c39eea7d2325ce7d47843dcf7bd70b2b7fc953",
        ),
        x4_fp32: Some((
            "realesrgan_x4_fp32.onnx",
            67_051_650,
            "ec90f9f71386729be0d7ffb324ac4c61a55f3539c8e7ff42ab57984952005ce9",
        )),
    },
];

/// Export installed by a new download or an explicit update.
pub fn target() -> &'static Release {
    &RELEASES[RELEASES.len() - 1]
}

/// File name, byte length and SHA-256 of the pinned export.
pub fn file(variant: Variant) -> (&'static str, u64, &'static str) {
    target()
        .file(variant)
        .expect("target contains every supported variant")
}

/// Location of a model variant from a specific release.
pub fn release_path(home: &Path, release: &Release, variant: Variant) -> Option<PathBuf> {
    Some(
        home.join("models/omr/realesrgan")
            .join(release.revision)
            .join(release.file(variant)?.0),
    )
}

/// Newest complete compatible export for one variant.
pub fn installed_release(home: &Path, variant: Variant) -> Option<&'static Release> {
    RELEASES.iter().rev().find(|release| {
        let Some((_, size, _)) = release.file(variant) else {
            return false;
        };
        let Some(path) = release_path(home, release, variant) else {
            return false;
        };
        std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() == size)
    })
}

/// Stable lock name for a variant.
pub fn lease_name(variant: Variant) -> &'static str {
    match variant {
        Variant::Fp32 => "realesrgan-fp32",
        Variant::X4Fp32 => "realesrgan-x4-fp32",
    }
}

/// Location of the currently usable model variant.
pub fn model_path(home: &Path, variant: Variant) -> PathBuf {
    release_path(
        home,
        installed_release(home, variant).unwrap_or_else(target),
        variant,
    )
    .expect("active release supports the selected variant")
}

/// Check that a model file exists with the expected length.
pub fn installed(home: &Path, variant: Variant) -> bool {
    installed_release(home, variant).is_some()
}
