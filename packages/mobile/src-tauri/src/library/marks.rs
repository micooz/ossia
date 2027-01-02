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
        let previous = file.visible().clone();
        if record.entry.archived {
            file.edit_drawing(edit)?;
        } else {
            file.edit(edit)?;
        }
        self.marks.save(&key, &mut file)?;
        if &previous != file.visible() {
            self.mark_modified(&mut records, &record.entry)?;
        }
        Ok(file.view(record.syncable()))
    }

    fn mark_modified(&self, records: &mut [Record], entry: &Entry) -> Result<(), Error> {
        let now = super::history::now()?;
        for record in records.iter_mut().filter(|r| {
            r.entry.score_id == entry.score_id && (!r.entry.archived || r.entry.id == entry.id)
        }) {
            record.entry.modified_at = record.entry.modified_at.max(now);
        }
        self.persist(records)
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
        if mark_key(
            record.entry.score_id.as_ref().ok_or(Error::Unverified)?,
            &render.render_key,
            record.head,
        ) != *key
        {
            return Err(Error::VersionChanged);
        }
        let link = record.connect()?;
        let (client, existing) = {
            let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
            let mut file = self.marks.load(key)?;
            let existing = file.generation() != 0;
            (file.client(&self.marks, key)?, existing)
        };
        if record.entry.archived {
            let version = record.entry.version_id.ok_or(Error::VersionChanged)?;
            let remote = link
                .version_marks(&render.render_key, version, client)?
                .ok_or(Error::VersionChanged)?;
            let mut drawing = link.historical_drawing(&render.render_key, version, None)?;
            for attempt in 0..=2 {
                {
                    let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
                    lookup()?;
                    let mut file = self.marks.load(key)?;
                    let changed = file.merge_drawing(&self.marks, key, &remote, &drawing)?;
                    if changed && existing {
                        let mut records = self.records()?;
                        self.mark_modified(&mut records, &record.entry)?;
                    }
                    if attempt == 2 || !file.stage_drawing(&mut drawing) {
                        return Ok(file.view(true));
                    }
                }
                drawing = match link.historical_drawing(&render.render_key, version, Some(&drawing))
                {
                    Ok(saved) => saved,
                    Err(Error::VersionChanged) => {
                        link.historical_drawing(&render.render_key, version, None)?
                    }
                    Err(error) => return Err(error),
                };
            }
            unreachable!()
        }
        let mut snapshot = link.marks(&render.render_key, client, None)?;
        for attempt in 0..=2 {
            if snapshot.head_version_id != record.head {
                return Err(Error::VersionChanged);
            }

            let write = {
                let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
                lookup()?;
                let mut file = self.marks.load(key)?;
                let previous = file.visible().clone();
                let write = file.reconcile(&self.marks, key, snapshot, attempt < 2)?;
                if existing && &previous != file.visible() {
                    self.mark_modified(&mut self.records()?, &record.entry)?;
                }
                let Some(write) = write else {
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
