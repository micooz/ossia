//! Bind local edits and network responses to the indexed edition under the writer lock.
use super::*;
use crate::marks::{Status, mark_key};

impl Library {
    pub(super) fn with_mark_status(&self, mut record: Record) -> Entry {
        if self.marks.exists(record.key()) {
            record.entry.mark_status = Some(match self.marks.load(record.key()) {
                Ok(journal) => {
                    record.entry.protected = journal.blocks_removal(record.syncable());
                    let view = journal.view(record.syncable());
                    record.entry.marks_pending = view.pending;
                    view.status
                }
                Err(_) => {
                    record.entry.protected = true;
                    Status::Failed
                }
            });
        }
        record.entry
    }

    /// Persist the edit before attempting any upload, including late edits on
    /// a still-open edition after a replacement has already been published.
    pub fn save_marks(&self, key: ContentHash, edit: MarkEdit) -> Result<MarkView, Error> {
        let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
        let mut records = self.records()?;
        let record = if let Some(r) = records.iter().find(|r| r.key() == &key) {
            r.clone()
        } else {
            self.reader.retain(&key, |copy| {
                records.push(copy.clone());
                self.persist(&records)
            })?
        };
        let mut file = self.marks.load(&key)?;
        file.edit(edit)?;
        self.marks.save(&key, &mut file)?;
        Ok(file.view(record.syncable()))
    }

    fn write_failure(
        &self,
        key: &ContentHash,
        record: &Record,
        error: Error,
    ) -> Result<MarkView, Error> {
        let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
        let mut file = self.marks.load(key)?;
        file.failed(&self.marks, key, error)?;
        let mut view = file.view(record.syncable());
        view.error = Some(error);
        Ok(view)
    }

    /// Fetch the last state of the outgoing edition after the workspace has
    /// moved on. The imports lock keeps its index entry stable during the GET.
    pub(super) fn final_marks(
        &self,
        link: &Link,
        next: &Record,
    ) -> Result<Option<ossia_types::MarkSnapshot>, Error> {
        let Some(old) = self
            .records()?
            .into_iter()
            .find(|r| r.entry.id == next.entry.id && r.key() != next.key() && r.syncable())
        else {
            return Ok(None);
        };
        let Some(head) = old.head else {
            return Ok(None);
        };
        let Ok(render) = old.render(&self.root) else {
            // A corrupt local manifest must remain repairable.
            return Ok(None);
        };
        if old.library_id != link.library_id()
            || mark_key(&old.entry.id, &render.render_key, old.head) != *old.key()
        {
            return Err(Error::SourceChanged);
        }
        let client = {
            let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
            self.marks.load(old.key())?.client(&self.marks, old.key())?
        };
        link.version_marks(&render.render_key, head, client)
    }

    /// One flight per layout. Re-read the journal after every network wait.
    pub fn sync_marks(&self, key: ContentHash) -> Result<MarkView, Error> {
        if !self
            .syncing
            .lock()
            .map_err(|_| Error::Storage)?
            .insert(key.clone())
        {
            return Err(Error::Interrupted);
        }
        let result = self.exchange(&key);
        self.syncing
            .lock()
            .map_err(|_| Error::Storage)?
            .remove(&key);
        result
    }

    fn exchange(&self, key: &ContentHash) -> Result<MarkView, Error> {
        let lookup = || {
            self.records()?
                .into_iter()
                .find(|r| r.key() == key && r.syncable())
                .ok_or(Error::VersionChanged)
        };
        let record = lookup()?;
        let render = record.render(&self.root)?;
        if mark_key(&record.entry.id, &render.render_key, record.head) != *key {
            return Err(Error::VersionChanged);
        }
        let link = record.connect()?;
        let client = {
            let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
            let mut file = self.marks.load(key)?;
            file.client(&self.marks, key)?
        };
        let mut snapshot = link.marks(&render.render_key, client, None)?;
        for attempt in 0..=2 {
            if snapshot.head_version_id != record.head {
                return Err(Error::VersionChanged);
            }

            let write = {
                let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
                lookup()?;
                let mut file = self.marks.load(key)?;
                let Some(write) = file.reconcile(&self.marks, key, snapshot, attempt < 2)? else {
                    return Ok(file.view(record.syncable()));
                };
                write
            };
            snapshot = match link.marks(&render.render_key, client, Some(&write)) {
                Ok(value) => value,
                Err(error) => return self.write_failure(key, &record, error),
            };
        }
        unreachable!()
    }
}

#[cfg(test)]
#[path = "../../tests/library/marks.rs"]
mod tests;
