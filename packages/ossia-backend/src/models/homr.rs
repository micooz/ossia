//! Pinned homr ONNX models and integrity metadata.

use sha2::{Digest, Sha256};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};

pub const VERSION: &str = "509";
pub const REVISION: &str = "509-v1";
pub const MODEL_BASE: &str = "https://github.com/liebharc/homr/releases/download/onnx_checkpoints";

/// Mirror object path for an upstream model archive.
pub fn archive_path(model: &Model) -> String {
    format!("homr/{}/{}", target().revision, model.archive)
}

/// Official download URL for a model archive.
pub fn archive_url(model: &Model) -> String {
    format!("{MODEL_BASE}/{}", model.archive)
}

/// An upstream compressed model and its extracted ONNX file.
pub struct Model {
    pub archive: &'static str,
    pub archive_size: u64,
    pub archive_sha256: &'static str,
    pub file: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// A compatible model set: segmentation, encoder, then decoder.
pub struct Release {
    pub revision: &'static str,
    pub version: &'static str,
    pub models: &'static [Model],
}

pub const MODELS: &[Model] = &[
    Model {
        archive: "segnet_308-3296ccd40960f90ca6ab9c035cca945675d30a0f.zip",
        archive_size: 53_214_519,
        archive_sha256: "1d4277354a8397a6830ef1279232e6d989c2d254b7451525e53ff3d3754b1f70",
        file: "segnet_308-3296ccd40960f90ca6ab9c035cca945675d30a0f.onnx",
        size: 57_311_361,
        sha256: "6ed36640db4ef5d223098b6d5efe4eda97c66b24a2c72faab8a018c749003a8d",
    },
    Model {
        archive: "encoder_pytorch_model_509-2293bba14bfea47d9d28411339362af15fce4c31.zip",
        archive_size: 48_281_161,
        archive_sha256: "d1c89a93a83a85a7a6980da624b60eb58c18ad453e7d72714b87d1265ea17d5b",
        file: "encoder_pytorch_model_509-2293bba14bfea47d9d28411339362af15fce4c31.onnx",
        size: 52_861_122,
        sha256: "ee5767286c60dc3d567fe72b6560e7285261ede1535b4215153c199ab3057559",
    },
    Model {
        archive: "decoder_pytorch_model_509-2293bba14bfea47d9d28411339362af15fce4c31.zip",
        archive_size: 37_824_782,
        archive_sha256: "3875da31b68c8f4a8a0c875760a6476bf96a7b5bc25d3c020a05610c709dcf64",
        file: "decoder_pytorch_model_509-2293bba14bfea47d9d28411339362af15fce4c31.onnx",
        size: 47_356_003,
        sha256: "99a6ac39770616bc1a20d6c409bb85fbbe21ba47f972984f9ef834fb5741b96f",
    },
];

/// Compatible releases in ascending order; retain old entries when adding a target.
/// Each model must satisfy the bundled recognizer's input, output and vocabulary contract.
pub const RELEASES: &[Release] = &[Release {
    revision: REVISION,
    version: VERSION,
    models: MODELS,
}];

pub fn target() -> &'static Release {
    &RELEASES[RELEASES.len() - 1]
}

pub fn models() -> &'static [Model] {
    target().models
}

pub fn supported() -> bool {
    crate::copisteria::supported()
}

pub fn model_root(home: &Path) -> PathBuf {
    home.join("models/omr/homr")
}

pub fn release_dir(home: &Path) -> PathBuf {
    release_path(home, target())
}

pub fn release_path(home: &Path, release: &Release) -> PathBuf {
    model_root(home).join(release.revision)
}

fn installed_from<'a>(home: &Path, releases: &'a [Release]) -> Option<&'a Release> {
    releases.iter().rev().find(|release| {
        release.models.iter().all(|model| {
            std::fs::metadata(release_path(home, release).join(model.file))
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() == model.size)
        })
    })
}

pub fn installed_release(home: &Path) -> Option<&'static Release> {
    if !supported() {
        return None;
    }
    installed_from(home, RELEASES)
}

pub fn active(home: &Path) -> &'static Release {
    installed_release(home).unwrap_or_else(target)
}

/// Check that every expected model file is present.
pub fn installed(home: &Path) -> bool {
    installed_release(home).is_some()
}

/// Verify the installed model files with cancellation checks.
pub fn verify_with(home: &Path, check: &dyn Fn() -> io::Result<()>) -> io::Result<()> {
    let release = active(home);
    verify_release(&release_path(home, release), release, check)
}

/// Verify model files in a staged directory.
pub fn verify_directory(root: &Path, check: &dyn Fn() -> io::Result<()>) -> io::Result<()> {
    verify_release(root, target(), check)
}

pub fn verify_release(
    root: &Path,
    release: &Release,
    check: &dyn Fn() -> io::Result<()>,
) -> io::Result<()> {
    for model in release.models {
        verify_file(&root.join(model.file), model.size, model.sha256, check)?;
    }
    Ok(())
}

fn verify_file(
    path: &Path,
    size: u64,
    expected: &str,
    check: &dyn Fn() -> io::Result<()>,
) -> io::Result<()> {
    let mut file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() != size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "homr model size mismatch",
        ));
    }
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        check()?;
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    let actual: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if actual != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "homr model checksum mismatch",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/models/homr.rs"]
mod tests;
