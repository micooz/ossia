//! Locations and migration of managed model dependencies.
use crate::{AppError, ErrorCode, Result};
use fs2::FileExt;
use std::{
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
};

/// Directory for a managed audio model.
pub fn audio(home: &Path, name: &str) -> PathBuf {
    home.join("models/audio").join(name)
}
/// Directory for managed Audiveris releases.
pub fn audiveris(home: &Path) -> PathBuf {
    home.join("models/omr/audiveris")
}
/// Directory for managed OCR language data.
pub fn tessdata(home: &Path) -> PathBuf {
    home.join("models/omr/tessdata")
}

fn pairs(home: &Path) -> [(PathBuf, PathBuf); 3] {
    [
        (home.join("audio"), home.join("models/audio")),
        (home.join("omr/audiveris"), audiveris(home)),
        (home.join("omr/tessdata"), tessdata(home)),
    ]
}

fn failure(source: &Path, target: &Path, error: impl std::fmt::Display) -> AppError {
    AppError::new(
        ErrorCode::StorageError,
        format!(
            "Model migration {} -> {} failed: {error}",
            source.display(),
            target.display()
        ),
    )
}

fn metadata(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(any(
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios"
))]
fn rename_without_replacing(source: &Path, target: &Path) -> io::Result<()> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, source, CWD, target, RenameFlags::NOREPLACE).map_err(Into::into)
}

#[cfg(windows)]
fn rename_without_replacing(source: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;
    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let target: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe { MoveFileW(source.as_ptr(), target.as_ptr()) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios"
)))]
fn rename_without_replacing(_source: &Path, _target: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "safe model migration is unsupported on this platform",
    ))
}

fn move_entry(source: &Path, target: &Path) -> Result<()> {
    let source_meta = metadata(source).map_err(|e| failure(source, target, e))?;
    let Some(source_meta) = source_meta else {
        return Ok(());
    };
    let target_meta = metadata(target).map_err(|e| failure(source, target, e))?;
    if target_meta.is_none() {
        let parent = target.parent().expect("model path has a parent");
        fs::create_dir_all(parent).map_err(|e| failure(source, target, e))?;
        return rename_without_replacing(source, target).map_err(|e| failure(source, target, e));
    }
    if !source_meta.file_type().is_dir() || !target_meta.unwrap().file_type().is_dir() {
        return Err(failure(
            source,
            target,
            "destination already exists; resolve the conflict before restarting",
        ));
    }
    for entry in fs::read_dir(source).map_err(|e| failure(source, target, e))? {
        let entry = entry.map_err(|e| failure(source, target, e))?;
        move_entry(&entry.path(), &target.join(entry.file_name()))?;
    }
    fs::remove_dir(source).map_err(|e| failure(source, target, e))
}

fn has_legacy(home: &Path) -> Result<bool> {
    for (source, target) in pairs(home) {
        if metadata(&source)
            .map_err(|e| failure(&source, &target, e))?
            .is_some()
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn validate_directory(path: &Path) -> Result<()> {
    if let Some(meta) = metadata(path).map_err(crate::storage)? {
        if !meta.file_type().is_dir() {
            return Err(crate::storage(format!(
                "Model migration directory {} is not a directory or is a symbolic link",
                path.display()
            )));
        }
    }
    Ok(())
}

fn validate_paths(home: &Path) -> Result<()> {
    for path in [
        home.join("audio"),
        home.join("omr"),
        home.join("omr/audiveris"),
        home.join("omr/tessdata"),
        home.join("models"),
        home.join("models/audio"),
        home.join("models/omr"),
        audiveris(home),
        tessdata(home),
    ] {
        validate_directory(&path)?;
    }
    Ok(())
}

fn validate_lock(path: &Path) -> Result<()> {
    if metadata(path)
        .map_err(crate::storage)?
        .is_some_and(|meta| !meta.file_type().is_file())
    {
        return Err(crate::storage(format!(
            "Model migration lock {} is not a regular file",
            path.display()
        )));
    }
    Ok(())
}

/// Check whether the backend has released the library lock.
pub fn library_lock_available(home: &Path) -> Result<bool> {
    let path = home.join("library.lock");
    validate_lock(&path)?;
    let lock = match OpenOptions::new().read(true).write(true).open(&path) {
        Ok(lock) => lock,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(error) => return Err(crate::storage(error)),
    };
    match lock.try_lock_exclusive() {
        Ok(()) => Ok(true),
        Err(error)
            if error.kind() == io::ErrorKind::WouldBlock
                || (cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33))) =>
        {
            Ok(false)
        }
        Err(error) => Err(crate::storage(error)),
    }
}

/// Migrate before desktop model checks, while excluding an existing backend.
pub fn migrate_desktop(home: &Path) -> Result<()> {
    if !has_legacy(home)? {
        return Ok(());
    }
    fs::create_dir_all(home).map_err(crate::storage)?;
    validate_paths(home)?;
    validate_lock(&home.join("library.lock"))?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(home.join("library.lock"))
        .map_err(crate::storage)?;
    lock.try_lock_exclusive().map_err(|e| {
        let busy = e.kind() == io::ErrorKind::WouldBlock
            || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)));
        if busy {
            AppError::new(ErrorCode::LibraryBusy, format!("Cannot migrate model dependencies in {}: {e}. Exit the running Ossia backend and retry.", home.display()))
        } else {
            crate::storage(format!("Cannot lock model dependencies in {}: {e}", home.display()))
        }
    })?;
    migrate_backend(home)
}

/// Migrate while the caller owns the library lock.
pub fn migrate_backend(home: &Path) -> Result<()> {
    if !has_legacy(home)? {
        return Ok(());
    }
    validate_paths(home)?;
    validate_lock(&home.join("models-migration.lock"))?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(home.join("models-migration.lock"))
        .map_err(crate::storage)?;
    lock.lock_exclusive().map_err(crate::storage)?;
    for (source, target) in pairs(home) {
        move_entry(&source, &target)?;
    }
    let old_omr = home.join("omr");
    match fs::remove_dir(&old_omr) {
        Ok(()) => {}
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
            ) => {}
        Err(e) => return Err(failure(&old_omr, &home.join("models/omr"), e)),
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/models/model_paths.rs"]
mod tests;
