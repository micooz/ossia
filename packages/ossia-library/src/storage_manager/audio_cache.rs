use super::{
    files::{directory_size, read_dir_optional},
    *,
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

pub(super) struct AudioEntry {
    pub path: PathBuf,
    pub bytes: u64,
    pub last_used_at: i64,
    pub protected: bool,
}

pub(super) fn entries(home: &Path) -> Result<Vec<AudioEntry>> {
    let mut result = Vec::new();
    for provider in ["muscriptor", "mobimml-piano"] {
        let root = home.join("imports/audio").join(provider);
        for entry in read_dir_optional(&root)? {
            if !entry.file_type().map_err(storage_error)?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let parts: Vec<_> = name.split('-').collect();
            if !(parts.len() == 3 || parts.len() == 4)
                || parts[0].len() != 64
                || parts[1].len() != 40
                || !parts[0]
                    .bytes()
                    .chain(parts[1].bytes())
                    .all(|b| b.is_ascii_hexdigit())
                || parts[2].is_empty()
                || !parts[2].bytes().all(|b| b.is_ascii_digit())
                || (parts.len() == 4
                    && (parts[3].len() != 64 || !parts[3].bytes().all(|b| b.is_ascii_hexdigit())))
            {
                continue;
            }
            let path = entry.path();
            let output = path.join("output.mid");
            let metadata = match fs::symlink_metadata(&output) {
                Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
                    metadata
                }
                Ok(_) => continue,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    entry.metadata().map_err(storage_error)?
                }
                Err(error) => return Err(storage_error(error)),
            };
            let last_used_at = metadata
                .modified()
                .map_err(storage_error)?
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .min(i64::MAX as u128) as i64;
            let protected = read_dir_optional(&path)?.iter().any(|item| {
                item.file_name()
                    .to_string_lossy()
                    .starts_with("confirmation-")
            });
            result.push(AudioEntry {
                bytes: directory_size(&path)?,
                path,
                last_used_at,
                protected,
            });
        }
    }
    Ok(result)
}

pub(super) fn evict(entry: &AudioEntry, report: &mut StorageCleanupReport) -> Result<()> {
    match fs::remove_dir_all(&entry.path) {
        Ok(()) => report.removed_cache_files += 1,
        Err(error) => report
            .warnings
            .push(format!("cannot remove {}: {error}", entry.path.display())),
    }
    Ok(())
}
