//! Pinned local Copisteria optical music recognition models.
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};

pub const REPOSITORY: &str = "ossia-music/copisteria-onnx";
pub const REVISION: &str = "935a273ac188f733af745639a741adaaa180b118";
pub const ADAPTER_VERSION: &str = "8";
/// Model files, exact byte sizes and SHA-256 checksums.
pub const FILES: [(&str, u64, &str); 4] = [
    (
        "copista-28m-trunk.onnx",
        106_113_024,
        "28a60e3d85b15679ebc2cbd854db289a5525887ad2e843ed52f1cd624f238f92",
    ),
    (
        "copista-28m-verifier.onnx",
        8_679_468,
        "ead2cc870293504ebd2a3de9ba64b598b285306cae6fae84163c60a71d4d6ba5",
    ),
    (
        "copista-evidence.onnx",
        8_205_355,
        "37257aacbfab45243fe47fd24d22cee4d0e24e69c78e06e2736fb9e55fcac847",
    ),
    (
        "copista-meta.json",
        5_929,
        "4a378ecf378b3a90f4885b56af6c661c87cada5b5384ab65dacd74ff308de3e4",
    ),
];

/// Platform support for the bundled ONNX runtime.
pub fn supported() -> bool {
    cfg!(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))
}

/// Root under which model revisions are installed.
pub fn model_root(home: &Path) -> PathBuf {
    home.join("models/omr/copisteria")
}

/// Directory of the pinned model revision.
pub fn model_dir(home: &Path) -> PathBuf {
    model_root(home).join(REVISION)
}

/// Whether all expected files of the pinned revision are present.
pub fn installed(home: &Path) -> bool {
    supported()
        && FILES.iter().all(|(name, size, _)| {
            std::fs::metadata(model_dir(home).join(name))
                .is_ok_and(|m| m.is_file() && m.len() == *size)
        })
}

fn verify_file(
    path: &Path,
    size: u64,
    hash: &str,
    check: &dyn Fn() -> io::Result<()>,
) -> io::Result<()> {
    let mut file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() != size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Copisteria model size mismatch",
        ));
    }
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        check()?;
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    let actual = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if actual != hash {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Copisteria model checksum mismatch",
        ));
    }
    Ok(())
}

/// Revalidate all model files immediately before starting an OMR worker.
pub fn verify(home: &Path) -> io::Result<()> {
    verify_with(home, &|| Ok(()))
}

/// Revalidate the model with a caller-provided cancellation check.
pub fn verify_with(home: &Path, check: &dyn Fn() -> io::Result<()>) -> io::Result<()> {
    for (name, size, hash) in FILES {
        verify_file(&model_dir(home).join(name), size, hash, check)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/models/copisteria.rs"]
mod tests;
