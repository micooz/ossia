//! Metadata for the optional Real-ESRGAN x2 ONNX models.

use ossia_types::RealEsrganVariant as Variant;
use std::path::{Path, PathBuf};

/// Published model repository and fixed revision.
pub const REPOSITORY: &str = "skillsafe-ai/realesrgan-x2plus";
pub const REVISION: &str = "8166b63ed4baafea3c2867a01050c6af919527d7";

/// File name, byte length and SHA-256 of the pinned export.
pub fn file(variant: Variant) -> (&'static str, u64, &'static str) {
    match variant {
        Variant::Fp32 => (
            "model.onnx",
            67_076_136,
            "7eb5e9eb507df603c0c04b49b23c86a362e0a01575bfbbac891d970f9c331888",
        ),
        Variant::Fp16 => (
            "model_fp16.onnx",
            33_771_615,
            "382dc047b478d71200ff76e9fdb920953106a8ac63380ca7370aba357c44cc5f",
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
