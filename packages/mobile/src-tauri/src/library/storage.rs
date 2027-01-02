//! Explicit local removal and collection of unreferenced downloads.
use super::*;
use std::collections::HashSet;

impl Library {
    /// A stale confirmation must never remove a replacement or newly edited score.
    pub fn clean(&self, target: Option<(ContentHash, u64)>) -> Result<u64, Error> {
        // Imports can prepare audio too. Never collect between a cache write
        // and its publication, or wait for a LAN timeout in a modal dialog.
        let _import = self.imports.try_lock().map_err(|_| Error::Busy)?;
        let _download = self.downloads.try_lock().map_err(|_| Error::Busy)?;
        let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
        if self.reader.is_open()? {
            return Err(Error::Busy);
        }
        let mut records = self.records()?;
        if !self.root.try_exists()? && target.is_none() {
            return Ok(0);
        }
        let mut removed = None;
        if let Some((id, saved_at)) = target {
            let i = records
                .iter()
                .position(|r| r.entry.id == id && r.entry.saved_at == saved_at)
                .ok_or(Error::VersionChanged)?;
            let record = records.remove(i);
            if self
                .syncing
                .lock()
                .map_err(|_| Error::Storage)?
                .contains(record.key())
            {
                return Err(Error::Busy);
            }
            if self
                .marks
                .load(record.key())?
                .blocks_removal(record.syncable())
            {
                return Err(Error::Protected);
            }
            self.persist(&records)?;
            let path = self.marks.mark_path(record.key());
            if path.try_exists()? {
                fs::remove_file(path)?;
            }
            removed = Some(record);
        }
        self.collect(&records, removed.as_ref().map(std::slice::from_ref))
    }

    pub(super) fn collect(
        &self,
        records: &[Record],
        removed: Option<&[Record]>,
    ) -> Result<u64, Error> {
        let mut freed = 0;
        let mut folders = HashSet::new();
        let mut keep = HashSet::new();
        // Single-score removal must leave unrelated resumable downloads intact.
        let audio = |record: &Record| -> Option<Audio> {
            let hash = record.audio.as_ref()?;
            let path = record.audio_file(&self.root, hash);
            let bytes = edition::read_checked(&path, hash).ok()?;
            serde_json::from_slice(&bytes).ok()
        };
        let candidates = removed.map(|group| {
            let mut hashes = HashSet::new();
            for bank in group.iter().filter_map(audio) {
                hashes.extend(bank.hashes().cloned());
            }
            hashes
        });
        let mut audio_known = true;
        for record in records {
            folders.insert(record.folder);
            if record.audio.is_some() {
                if let Some(audio) = audio(record) {
                    keep.extend(audio.hashes().cloned());
                } else {
                    // A broken reference list does not authorize deleting shared samples.
                    audio_known = false;
                }
            }
        }

        for item in fs::read_dir(&self.root)? {
            let item = item?;
            let name = item.file_name();
            let Some(name) = name.to_str() else { continue };
            if !item.file_type()?.is_dir() {
                continue;
            }
            if name == "audio" && audio_known {
                for file in fs::read_dir(item.path())? {
                    let file = file?;
                    if file.file_type()?.is_file()
                        && let Ok(hash) =
                            ContentHash::try_from(file.file_name().to_string_lossy().into_owned())
                        && !keep.contains(&hash)
                        && candidates.as_ref().is_none_or(|set| set.contains(&hash))
                    {
                        let size = file.metadata()?.len();
                        fs::remove_file(file.path())?;
                        freed += size;
                    }
                }
            } else {
                let disposable = match removed {
                    Some(group) => group.iter().any(|record| name == record.folder.to_string()),
                    None => {
                        name.strip_prefix(".partial-")
                            .is_some_and(|s| ContentHash::try_from(s.to_owned()).is_ok())
                            || Uuid::parse_str(name)
                                .is_ok_and(|id| !folders.contains(&id) && id.to_string() == name)
                    }
                };
                if !disposable {
                    continue;
                }
                for file in fs::read_dir(item.path())? {
                    freed += file?.metadata()?.len();
                }
                fs::remove_dir_all(item.path())?;
            }
        }
        Ok(freed)
    }
}

#[cfg(test)]
#[path = "../../tests/library/storage.rs"]
mod tests;
