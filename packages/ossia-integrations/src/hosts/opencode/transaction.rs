use crate::*;
use std::{fs, io, path::PathBuf};

#[cfg(test)]
#[path = "../../../tests/hosts/opencode/transaction.rs"]
mod tests;

pub(super) struct File {
    pub path: PathBuf,
    pub before: Option<Vec<u8>>,
    pub after: Option<Vec<u8>>,
}

impl File {
    pub fn read(path: PathBuf) -> Result<Self, AppError> {
        let before = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(record::storage(format!("{}: {e}", path.display()))),
        };
        Ok(Self {
            path,
            after: before.clone(),
            before,
        })
    }

    fn write(&self, content: Option<&[u8]>) -> Result<(), AppError> {
        match content {
            Some(bytes) => record::atomic_write(&self.path, bytes),
            None => fs::remove_file(&self.path).map_err(record::storage),
        }
    }
}

// Recheck the read snapshots before replacing files shared with OpenCode.
// A failed atomic write hasn't changed its own target, only earlier writes need undoing.
pub(super) fn commit(files: Vec<File>) -> Result<(), AppError> {
    let mut written: Vec<File> = vec![];
    for file in files.into_iter().filter(|file| file.before != file.after) {
        let result = File::read(file.path.clone()).and_then(|current| {
            if current.before != file.before {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    format!("{} changed during integration", file.path.display()),
                ));
            }
            file.write(file.after.as_deref())
        });
        if let Err(mut error) = result {
            for saved in written.into_iter().rev() {
                if let Err(rollback) = saved.write(saved.before.as_deref()) {
                    error = record::storage(format!(
                        "{}; rollback failed: {}",
                        error.message, rollback.message
                    ));
                }
            }
            return Err(error);
        }
        written.push(file);
    }
    Ok(())
}
