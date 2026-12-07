//! Metadata for the optional Real-ESRGAN ONNX models.

use ossia_types::RealEsrganVariant as Variant;
use std::path::{Path, PathBuf};

/// Published model repository and fixed revision.
pub const REPOSITORY: &str = "ossia-music/realesrgan-onnx";
pub const REVISION: &str = "b87499df2d33499ec1af6e6478d803c09223a519";

/// File name, byte length and SHA-256 of the pinned export.
pub fn file(variant: Variant) -> (&'static str, u64, &'static str) {
    match variant {
        Variant::Fp32 => (
            "realesrgan_x2_fp32.onnx",
            67_075_989,
            "324915896310b5fe5e23b9a8e3c39eea7d2325ce7d47843dcf7bd70b2b7fc953",
        ),
        Variant::X4Fp32 => (
            "realesrgan_x4_fp32.onnx",
            67_051_650,
            "ec90f9f71386729be0d7ffb324ac4c61a55f3539c8e7ff42ab57984952005ce9",
        ),
    }
}

/// Location of a model variant.
pub fn model_path(home: &Path, variant: Variant) -> PathBuf {
    home.join("models/omr/realesrgan")
        .join(REVISION)
        .join(file(variant).0)
}

/// Check that a model file exists with the expected length.
pub fn installed(home: &Path, variant: Variant) -> bool {
    std::fs::metadata(model_path(home, variant))
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() == file(variant).1)
}
