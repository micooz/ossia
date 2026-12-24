use crate::{record, AppError, ErrorCode};
use std::{cell::RefCell, fs, io, path::PathBuf};

#[cfg(test)]
#[path = "../tests/transaction.rs"]
mod tests;

/// A snapshot with the desired contents. None represents an absent file.
pub(crate) struct File {
    pub path: PathBuf,
    pub link: Option<PathBuf>,
    pub before: Option<Vec<u8>>,
    pub after: Option<Vec<u8>>,
}

impl File {
    pub fn read(path: PathBuf) -> Result<Self, AppError> {
        let link = if path.is_symlink() {
            Some(fs::read_link(&path).map_err(record::storage)?)
        } else {
            None
        };
        let before = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(record::storage(format!("{}: {e}", path.display()))),
        };
        Ok(Self {
            path,
            link,
            after: before.clone(),
            before,
        })
    }

    fn replace(&self, undo: bool) -> Result<(), AppError> {
        // Atomic writes replace an existing link itself. Undo expects a regular
        // file or an absent path and must restore the original link verbatim.
        let (expected, link, bytes) = if undo {
            (&self.after, None, &self.before)
        } else {
            (&self.before, self.link.as_ref(), &self.after)
        };
        let current = Self::read(self.path.clone())?;
        if current.link.as_ref() != link || &current.before != expected {
            return Err(AppError::new(
                ErrorCode::Conflict,
                format!("{} changed during integration", self.path.display()),
            ));
        }
        if undo {
            if let Some(target) = &self.link {
                return self.restore_link(target).map_err(record::storage);
            }
        }
        match bytes {
            Some(bytes) => record::atomic_write(&self.path, bytes),
            None => fs::remove_file(&self.path).map_err(record::storage),
        }
        .map_err(|e| record::storage(format!("{}: {}", self.path.display(), e.message)))
    }
    fn restore_link(&self, target: &std::path::Path) -> io::Result<()> {
        let parent = self.path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let dir = tempfile::tempdir_in(parent)?;
        let link = dir.path().join("original");
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, &link)?;
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(target, &link)?;
        fs::rename(link, &self.path)
    }
}

/// Only successful writes participate in rollback. Keep their snapshots until
/// the ownership record has been saved, including during background sync.
#[derive(Default)]
pub(crate) struct FileTransaction(RefCell<Vec<File>>);

impl FileTransaction {
    pub fn apply(&self, files: impl IntoIterator<Item = File>) -> Result<(), AppError> {
        self.write(files, false)
    }

    /// Plugin installers republish even byte-identical files before activation.
    pub fn publish(&self, files: Vec<File>) -> Result<(), AppError> {
        self.write(files, true)
    }

    fn write(
        &self,
        files: impl IntoIterator<Item = File>,
        republish: bool,
    ) -> Result<(), AppError> {
        let mut written = self.0.borrow_mut();
        let start = written.len();
        for file in files {
            if !republish && file.before == file.after {
                continue;
            }
            if let Err(error) = file.replace(false) {
                return Err(rollback(written.drain(start..), error));
            }
            written.push(file);
        }
        Ok(())
    }

    pub fn append(&mut self, other: Self) {
        self.0.get_mut().extend(other.0.into_inner());
    }

    pub fn finish(&self, result: Result<(), AppError>) -> Result<(), AppError> {
        let written = self.0.take();
        result.map_err(|error| rollback(written.into_iter(), error))
    }
}

fn rollback(files: impl DoubleEndedIterator<Item = File>, mut error: AppError) -> AppError {
    for file in files.rev() {
        if let Err(failure) = file.replace(true) {
            error
                .message
                .push_str(&format!("; rollback failed: {}", failure.message));
        }
    }
    error
}
