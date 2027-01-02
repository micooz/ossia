//! Import without selecting a reader and hydrate missing editions incrementally.
use super::*;
use ossia_types::Version;
use std::collections::HashSet;

pub(super) fn now() -> Result<u64, Error> {
    Ok(SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|_| Error::Storage)?
        .as_millis() as u64)
}

impl Entry {
    fn describe(&mut self, version: &Version) {
        self.version_id = Some(version.version_id);
        self.sequence = Some(version.seq);
        self.version_summary = Some(version.summary.clone());
        self.version_created_at = Some(version.created_at.clone());
    }
}

impl Library {
    /// A user-confirmed import is the only operation allowed to add a new group.
    pub fn import_score(&self, url: &str, library: Option<Uuid>) -> Result<Entry, Error> {
        let _imports = self.imports.lock().map_err(|_| Error::Storage)?;
        let mut link = Link::parse(url)?;
        if !link.is_public() && library.is_none() {
            return Err(Error::Unverified);
        }
        link.resolve(library)?;
        let id = updates::score_id(&link)?;
        let old = self.records()?.into_iter().find(|r| r.entry.id == id);
        Ok(self.current(&link, old)?.entry)
    }

    // The caller holds the imports mutex. No reader switch or selection
    // change is permitted even when repairing the currently pinned layout.
    fn current(&self, link: &Link, old: Option<Record>) -> Result<Record, Error> {
        let snapshot = link.snapshot()?;
        if let Some(mut prior) = old
            && prior.head == snapshot.head
            && prior.entry.title == snapshot.title
            && prior.revision.as_ref() == Some(&snapshot.revision)
            && prior.pages(&self.root).is_ok()
        {
            if prior.entry.draft != snapshot.draft
                || prior.entry.version_id != snapshot.head.filter(|_| !snapshot.draft)
            {
                let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
                let mut records = self.records()?;
                let item = records
                    .iter_mut()
                    .find(|r| r.folder == prior.folder)
                    .ok_or(Error::VersionChanged)?;
                item.entry.draft = snapshot.draft;
                item.entry.version_id = snapshot.head.filter(|_| !snapshot.draft);
                prior = item.clone();
                self.persist(&records)?;
            }
            return Ok(prior);
        }
        let mut next = self.stage(link, &snapshot)?;
        let final_marks = self.final_marks(link, &next)?;
        let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
        self.publish(link, &mut next, final_marks)?;
        Ok(next)
    }

    /// Pull the workspace first and render missing history one item at a
    /// time. A failed download cannot invalidate already published pages.
    pub fn sync_score(
        &self,
        id: ContentHash,
        progress: impl Fn(usize, usize),
    ) -> Result<(), Error> {
        let (link, current) = {
            let _guard = self.imports.lock().map_err(|_| Error::Storage)?;
            let record = self.lookup(&id)?;
            if record.entry.archived {
                return Err(Error::VersionChanged);
            }
            let link = record.connect()?;
            let current = self.current(&link, Some(record))?;
            (link, current)
        };
        progress(0, 0);
        let mut failure = None;
        self.prepare_edition(&current, &mut failure)?;
        if link.is_public() {
            progress(1, 1);
            return failure.map_or(Ok(()), Err);
        }
        let mut history = link.versions()?;
        history.sort_by_key(|v| std::cmp::Reverse(v.seq));
        if let Some(head) = current.head
            && !history.iter().any(|v| v.version_id == head)
        {
            return Err(Error::VersionChanged);
        }
        let total = history.len() + usize::from(current.entry.version_id.is_none());
        let mut done = usize::from(current.entry.version_id.is_none());
        progress(done, total);
        for version in &history {
            let result = self.ensure_version(&link, &current, version);
            match result {
                Ok(record) => {
                    if record.folder != current.folder {
                        self.prepare_edition(&record, &mut failure)?;
                    }
                    done += 1;
                    progress(done, total);
                }
                Err(
                    e @ (Error::Unauthorized
                    | Error::SourceChanged
                    | Error::NoSpace
                    | Error::Storage
                    | Error::VersionChanged
                    | Error::Unavailable),
                ) => return Err(e),
                Err(e) => {
                    failure.get_or_insert(e);
                }
            }
        }
        // Re-read only if there are deletions. A page may have shifted
        // while rendering a long history, even with a stable head version.
        let ids = history.iter().map(|v| v.version_id).collect::<HashSet<_>>();
        if self.records()?.iter().any(|r| r.obsolete(&id, &ids)) {
            let mut verified = link.versions()?;
            verified.sort_by_key(|v| std::cmp::Reverse(v.seq));
            if history != verified {
                return Err(Error::VersionChanged);
            }
            self.prune(&current, &ids)?;
        }
        failure.map_or(Ok(()), Err)
    }

    fn prepare_edition(&self, record: &Record, failure: &mut Option<Error>) -> Result<(), Error> {
        if record.syncable() {
            match self.sync_marks(record.key().clone()) {
                Ok(_) | Err(Error::Interrupted) => {}
                Err(error @ (Error::Unauthorized | Error::SourceChanged | Error::NoSpace)) => {
                    return Err(error);
                }
                Err(error) => {
                    failure.get_or_insert(error);
                }
            }
        }
        let result = self.prepare(record.folder, |_, _| {}).and_then(|offline| {
            if offline.issues.iter().any(|i| i.reason == Reason::NoSpace) {
                Err(Error::NoSpace)
            } else if offline
                .issues
                .iter()
                .any(|i| i.reason == Reason::Interrupted)
            {
                Err(Error::Interrupted)
            } else {
                Ok(())
            }
        });
        if let Err(e) = result {
            if matches!(
                e,
                Error::NoSpace | Error::SourceChanged | Error::Unauthorized
            ) {
                return Err(e);
            }
            failure.get_or_insert(e);
        }
        Ok(())
    }

    fn ensure_version(
        &self,
        link: &Link,
        current: &Record,
        version: &Version,
    ) -> Result<Record, Error> {
        let _imports = self.imports.lock().map_err(|_| Error::Storage)?;
        let id = &current.entry.id;
        let existing_record = self.records()?.into_iter().find(|r| {
            r.entry.score_id.as_ref() == Some(id) && r.entry.version_id == Some(version.version_id)
        });
        let valid = existing_record.as_ref().is_some_and(|r| {
            r.pages(&self.root)
                .is_ok_and(|render| render.manifest.source_hash == version.source_hash)
        });
        let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
        let mut records = self.records()?;
        if !records.iter().any(|r| r.folder == current.folder) {
            return Err(Error::VersionChanged);
        }
        let existing = records.iter_mut().find(|r| {
            r.entry.score_id.as_ref() == Some(id) && r.entry.version_id == Some(version.version_id)
        });
        if let Some(r) = existing
            && valid
            && existing_record
                .as_ref()
                .is_some_and(|old| old.folder == r.folder)
        {
            if r.entry.sequence == Some(version.seq) && !r.entry.retained {
                return Ok(r.clone());
            }
            r.entry.describe(version);
            r.entry.retained = false;
            r.library_id = current.library_id;
            r.entry.library_id = current.library_id;
            r.entry.url = current.entry.url.clone();
            let result = r.clone();
            self.persist(&records)?;
            return Ok(result);
        }
        drop(_writer);
        let snapshot = link.historical_snapshot(version, current.entry.title.clone())?;
        let mut next = self.stage(link, &snapshot)?.archive();
        next.entry.retained = false;
        next.library_id = current.library_id;
        next.entry.imported_at = current.entry.imported_at;
        next.entry.saved_at = now()?;
        next.entry.modified_at = current.entry.modified_at;
        next.entry.describe(version);
        let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
        let mut records = self.records()?;
        let prior = records.iter().position(|r| {
            r.entry.score_id.as_ref() == Some(id)
                && (r.entry.version_id == Some(version.version_id) || r.key() == next.key())
        });
        let mut retired = None;
        if let Some(i) = prior {
            let old = &records[i];
            if !old.entry.archived {
                return Err(Error::VersionChanged);
            }
            if old.key() != next.key() && self.marks.has_content(old.key())? {
                records[i].entry.version_id = None;
                records[i].entry.retained = true;
                records[i].library_id = None;
            } else {
                retired = Some(records.remove(i));
            }
        }
        let folder = self.root.join(next.folder.to_string());
        fs::rename(self.partial(id), &folder)?;
        records.push(next.clone());
        self.persist(&records).inspect_err(|_| {
            let _ = fs::remove_dir_all(&folder);
        })?;
        if let Some(old) = retired {
            self.reader.retire(self.root.join(old.folder.to_string()))?
        }
        Ok(next)
    }

    fn prune(&self, current: &Record, ids: &HashSet<ossia_types::VersionId>) -> Result<(), Error> {
        let _imports = self.imports.lock().map_err(|_| Error::Storage)?;
        let _download = self.downloads.lock().map_err(|_| Error::Storage)?;
        let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
        let records = self.records()?;
        if !records.iter().any(|r| r.folder == current.folder) {
            return Err(Error::VersionChanged);
        }
        let syncing = self.syncing.lock().map_err(|_| Error::Storage)?;
        let mut keep = Vec::new();
        let mut removed = Vec::new();
        for mut r in records {
            if r.obsolete(&current.entry.id, ids)
                && !syncing.contains(r.key())
                && !self.reader.pinned(r.folder)?
            {
                if self
                    .marks
                    .load(r.key())
                    .is_ok_and(|journal| !journal.blocks_removal(r.syncable()))
                {
                    removed.push(r);
                    continue;
                }
                r.entry.retained = true;
                r.library_id = None;
            }
            keep.push(r)
        }
        self.persist(&keep)?;
        for r in &removed {
            let path = self.marks.mark_path(r.key());
            if path.try_exists()? {
                fs::remove_file(path)?;
            }
        }
        if !removed.is_empty() {
            self.collect(&keep, Some(&removed))?;
        }
        Ok(())
    }
}

impl Record {
    fn obsolete(&self, id: &ContentHash, ids: &HashSet<ossia_types::VersionId>) -> bool {
        self.entry.archived
            && !self.entry.retained
            && self.entry.score_id.as_ref() == Some(id)
            && self
                .entry
                .version_id
                .is_some_and(|head| !ids.contains(&head))
    }
}

#[cfg(test)]
#[path = "../../tests/library/history.rs"]
mod tests;
