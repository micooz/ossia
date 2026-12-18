//! Rotation and cross-process access to dated JSON Lines files.
use fs2::FileExt;
use serde_json::Value;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};

pub(super) const MAX_SIZE: u64 = 5 * 1024 * 1024;
pub(super) const MAX_TOTAL: u64 = 5 * MAX_SIZE;
const DAYS: i64 = 14;

pub(super) fn open_file(path: &Path) -> io::Result<fs::File> {
    open_file_with_write_access(path, false)
}

pub(super) fn open_file_with_write_access(path: &Path, write: bool) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.create(true);
    if write {
        options.write(true);
    } else {
        options.append(true);
    }
    let file = checked_open(path, options)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

// The export reader must not create files or change their permissions.
pub(super) fn checked_open(path: &Path, mut options: OpenOptions) -> io::Result<fs::File> {
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() || fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(io::Error::other("invalid diagnostic file"));
    }
    Ok(file)
}

pub(super) fn append(directory: &Path, event: &Value) -> io::Result<()> {
    let lock = open_file(&directory.join(".ossia.lock"))?;
    lock.lock_exclusive()?;
    let result = append_locked(directory, event);
    let _ = FileExt::unlock(&lock);
    result
}

fn append_locked(directory: &Path, event: &Value) -> io::Result<()> {
    append_locked_at(directory, event, chrono::Utc::now().date_naive())
}

pub(super) fn append_locked_at(
    directory: &Path,
    event: &Value,
    date: chrono::NaiveDate,
) -> io::Result<()> {
    let mut data = serde_json::to_vec(event)?;
    data.push(b'\n');
    let incoming = data.len() as u64;
    if incoming > MAX_SIZE {
        return Err(io::Error::other("diagnostic event exceeds file budget"));
    }
    let files = dated_files(directory)?;
    let mut number = files
        .iter()
        .filter(|(day, ..)| *day == date)
        .map(|(_, number, ..)| *number)
        .max()
        .unwrap_or(0);
    let mut path = directory.join(format!("ossia-{date}.{number:04}.jsonl"));
    let mut file = open_file(&path)?;
    if file.metadata()?.len().saturating_add(incoming) > MAX_SIZE {
        number = number
            .checked_add(1)
            .ok_or_else(|| io::Error::other("log sequence overflow"))?;
        path = directory.join(format!("ossia-{date}.{number:04}.jsonl"));
        file = open_file(&path)?;
    }
    let mut total = files
        .iter()
        .fold(incoming, |sum, item| sum.saturating_add(item.3));
    for (day, _, candidate, size) in files {
        if candidate != path && ((date - day).num_days() >= DAYS || total > MAX_TOTAL) {
            fs::remove_file(candidate)?;
            total = total.saturating_sub(size);
        }
    }
    file.write_all(&data)
}

pub(super) type DatedFile = (chrono::NaiveDate, u32, std::path::PathBuf, u64);
pub(super) fn dated_files(directory: &Path) -> io::Result<Vec<DatedFile>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some(stem) = name
            .strip_prefix("ossia-")
            .and_then(|s| s.strip_suffix(".jsonl"))
        else {
            continue;
        };
        let Some((day, sequence)) = stem.rsplit_once('.') else {
            continue;
        };
        let (Ok(day), Ok(number)) = (
            chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d"),
            sequence.parse::<u32>(),
        ) else {
            continue;
        };
        if format!("ossia-{day}.{number:04}.jsonl") != name {
            continue;
        }
        files.push((day, number, entry.path(), entry.metadata()?.len()));
    }
    files.sort_unstable();
    Ok(files)
}
