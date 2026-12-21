//! Cross-process coordination between model users and removal of model files.
use fs2::FileExt;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::{Path, PathBuf},
};

fn lock_file(home: &Path, name: &str) -> io::Result<File> {
    let root = home.join("models/.locks");
    fs::create_dir_all(&root)?;
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(format!("{name}.lock")))
}

/// A managed file or directory belonging to an obsolete release.
pub enum Obsolete {
    File(PathBuf),
    Directory(PathBuf),
}

/// Locks held while managed model files are replaced or removed.
#[derive(Debug)]
pub struct Mutation {
    _library: Option<File>,
    _model: File,
}

fn contended(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::WouldBlock
        || (cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)))
}

/// Marker identifying a backend with the same model targets and worker interfaces.
pub fn capability_name() -> String {
    let beat = crate::beat_this::target();
    let piano = crate::mobimml_piano::target();
    let copisteria = crate::copisteria::target();
    let real = crate::realesrgan::target();
    let mut identity = format!(
        "{}:{:?}:{:?}:{:?}:{:?}:{}:{}:{}:{}:{}:{}:{}:{}",
        env!("CARGO_PKG_VERSION"),
        beat.files,
        copisteria.files,
        real.fp32,
        real.x4_fp32,
        beat.revision,
        piano.revision,
        piano.sha256,
        piano.adapter_version,
        copisteria.revision,
        copisteria.adapter_version,
        real.revision,
        crate::audiveris::TARGET_VERSION,
    );
    identity.push_str(&format!(
        "duet:{}:{:?}",
        crate::duet::REVISION,
        crate::duet::FILES
    ));
    identity.push_str(&format!(
        "dettato:{}:{:?}",
        crate::dettato::REVISION,
        crate::dettato::FILES
    ));
    identity.push_str(&format!(
        "scnet:{}:{:?}",
        crate::scnet::REVISION,
        crate::scnet::FILES
    ));
    identity.push_str(&format!(
        "transkun:{}:{:?}",
        crate::transkun::REVISION,
        crate::transkun::FILES
    ));
    identity.push_str(&format!(
        "basic-pitch:{}:{:?}",
        crate::basic_pitch::REVISION,
        crate::basic_pitch::FILES
    ));
    identity.push_str(&format!(
        "rosvot:{}:{:?}",
        crate::rosvot::REVISION,
        crate::rosvot::FILES
    ));
    for release in crate::homr::RELEASES {
        identity.push_str(&format!("homr:{}:{}", release.revision, release.version));
        for model in release.models {
            identity.push_str(&format!("{}:{}:{}", model.file, model.size, model.sha256));
        }
    }
    for release in crate::ocr_data::RELEASES {
        identity.push_str(&format!(
            "{}:{:?}:{:?}",
            release.version, release.english, release.chinese
        ));
    }
    identity.push_str(&format!(
        "{:?}:{:?}",
        crate::audiveris::VERSIONS,
        crate::audiveris::INSTALLERS
    ));
    for release in crate::beat_this::RELEASES {
        identity.push_str(&format!(
            "{}:{}:{:?}",
            release.repository, release.revision, release.files
        ));
    }
    for release in crate::mobimml_piano::RELEASES {
        identity.push_str(&format!(
            "{}:{}:{}:{}:{}",
            release.repository,
            release.revision,
            release.filename,
            release.sha256,
            release.adapter_version
        ));
    }
    for release in crate::copisteria::RELEASES {
        identity.push_str(&format!(
            "{}:{}:{}:{:?}",
            release.repository, release.revision, release.adapter_version, release.files
        ));
    }
    for release in crate::realesrgan::RELEASES {
        identity.push_str(&format!(
            "{}:{}:{:?}:{:?}",
            release.repository, release.revision, release.fp32, release.x4_fp32
        ));
    }
    for variant in crate::muscriptor::VARIANTS
        .into_iter()
        .chain(std::iter::once(ossia_types::MuscriptorVariant::MediumInt4))
    {
        for model in crate::muscriptor::releases(variant) {
            identity.push_str(&format!(
                "{}:{}:{}:{}:{:?}:{:?}:{}",
                variant.id(),
                model.repository,
                model.revision,
                model.adapter_version,
                model.worker,
                model.files,
                model.variant_directory
            ));
        }
    }
    let digest = Sha256::digest(identity.as_bytes());
    let suffix: String = digest[..12].iter().map(|b| format!("{b:02x}")).collect();
    format!("backend-capable-{suffix}")
}

/// Exclude model users and avoid altering files used by an older backend.
pub fn try_mutation(home: &Path, name: &str) -> io::Result<Option<Mutation>> {
    fs::create_dir_all(home)?;
    let path = home.join("library.lock");
    if fs::symlink_metadata(&path).is_ok_and(|m| !m.file_type().is_file()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid library lock",
        ));
    }
    let library = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    let library = match FileExt::try_lock_exclusive(&library) {
        Ok(()) => Some(library),
        Err(error) if contended(&error) => {
            // A backend without this marker predates model leases.
            if try_exclusive(home, &capability_name())?.is_some() {
                return Ok(None);
            }
            None
        }
        Err(error) => return Err(error),
    };
    let Some(model) = try_exclusive(home, name)? else {
        return Ok(None);
    };
    Ok(Some(Mutation {
        _library: library,
        _model: model,
    }))
}

/// Delete obsolete files after all jobs have released the model and the target verifies.
pub fn cleanup(
    home: &Path,
    name: &str,
    target_root: &Path,
    target_files: &[(&str, u64, &str)],
    obsolete: &[Obsolete],
) -> io::Result<bool> {
    let mut existing = Vec::new();
    for item in obsolete {
        let path = match item {
            Obsolete::File(path) | Obsolete::Directory(path) => path,
        };
        if path.try_exists()? {
            existing.push(item);
        }
    }
    if existing.is_empty() {
        return Ok(true);
    }
    let Some(_publisher) = try_exclusive(home, &format!("install-{name}"))? else {
        return Ok(false);
    };
    let Some(_lease) = try_mutation(home, name)? else {
        return Ok(false);
    };
    verify_files(target_root, target_files)?;
    for item in existing {
        let result = match item {
            Obsolete::File(path) => fs::remove_file(path),
            Obsolete::Directory(path) => fs::remove_dir_all(path),
        };
        match result {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

/// Verify an export before removing a previous compatible release.
pub fn verify_files(root: &Path, files: &[(&str, u64, &str)]) -> io::Result<()> {
    for &(name, expected_size, expected_hash) in files {
        let mut file = File::open(root.join(name))?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.len() != expected_size {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "model size mismatch",
            ));
        }
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
        }
        let actual: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if actual != expected_hash {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "model checksum mismatch",
            ));
        }
    }
    Ok(())
}

/// Hold a shared lease while a job uses a managed model.
pub fn shared(home: &Path, name: &str) -> io::Result<File> {
    let file = lock_file(home, name)?;
    FileExt::lock_shared(&file)?;
    Ok(file)
}

/// Acquire a cleanup lease only when no job is using the model.
pub fn try_exclusive(home: &Path, name: &str) -> io::Result<Option<File>> {
    let file = lock_file(home, name)?;
    match FileExt::try_lock_exclusive(&file) {
        Ok(()) => Ok(Some(file)),
        Err(error) if contended(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
#[path = "../../tests/models/model_lease.rs"]
mod tests;
