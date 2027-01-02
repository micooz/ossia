//! Bind a score to its publisher, stage changes, then publish a complete edition.
use super::*;

/// A check updates the library index without changing the active reader.
#[derive(Debug, Serialize)]
pub struct Refresh {
    pub entry: Entry,
    pub updated: bool,
}

impl Record {
    pub(super) fn connect(&self) -> Result<Link, Error> {
        if self.entry.archived && self.entry.retained {
            return Err(Error::VersionChanged);
        }
        let mut link = Link::parse(&self.entry.url)?;
        if !link.is_public() && self.library_id.is_none() {
            // Old private copies have no evidence of which library served them.
            return Err(Error::Unverified);
        }
        link.resolve(self.library_id)?;
        if &score_id(&link)? != self.entry.score_id.as_ref().unwrap_or(&self.entry.id) {
            return Err(Error::SourceChanged);
        }
        Ok(link)
    }
}

pub(super) fn score_id(link: &Link) -> Result<ContentHash, Error> {
    match (link.library_id(), link.document_id()) {
        (Some(library), Some(document)) => Ok(ContentHash::of(
            format!("private:{library}:{document}").as_bytes(),
        )),
        (None, None) if link.is_public() => Ok(ContentHash::of(link.url().as_bytes())),
        _ => Err(Error::Unverified),
    }
}

impl Library {
    /// An explicit scan may introduce a different library at a familiar address.
    pub fn open_link(&self, url: &str) -> Result<Opened, Error> {
        let mut link = Link::parse(url)?;
        let _import = self.imports.lock().map_err(|_| Error::Storage)?;
        match link.resolve(None) {
            Ok(()) => {}
            Err(Error::Unavailable) => return self.cached_link(&link),
            Err(error) => return Err(error),
        }
        let snapshot = match link.snapshot() {
            Ok(snapshot) => snapshot,
            Err(Error::Unavailable) => return self.cached_link(&link),
            Err(error) => return Err(error),
        };
        self.import(&link, snapshot)
    }

    pub(super) fn cached_link(&self, link: &Link) -> Result<Opened, Error> {
        let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
        let records = self.records()?;
        let url = link.url();
        // A confirmed identity overrides address history. Without one a URL
        // may select a unique offline copy, but never authorize a network read.
        let mut matches = records.iter().filter(|r| {
            !r.entry.archived
                && r.entry.url == url
                && (link.library_id().is_none() || link.library_id() == r.library_id)
        });
        let record = matches.next().ok_or(Error::Unavailable)?;
        if matches.next().is_some() {
            return Err(Error::Ambiguous);
        }
        self.read(record, true)
    }

    /// Repair and playback retries remain bound to the original source.
    pub fn reopen(&self, id: ContentHash) -> Result<Opened, Error> {
        let _import = self.imports.lock().map_err(|_| Error::Storage)?;
        let record = self.lookup(&id)?;
        if record.entry.archived {
            return Err(Error::VersionChanged);
        }
        let link = record.connect()?;
        self.import(&link, link.snapshot()?)
    }

    /// Stage an update while the reader continues using its pinned edition.
    pub fn refresh(&self, id: ContentHash) -> Result<Refresh, Error> {
        let _import = self.imports.lock().map_err(|_| Error::Storage)?;
        let old = self.lookup(&id)?;
        if old.entry.archived {
            return Err(Error::VersionChanged);
        }
        let link = old.connect()?;
        let snapshot = link.snapshot()?;
        if old.entry.mark_key.is_some()
            && old.head == snapshot.head
            && old.revision.as_ref() == Some(&snapshot.revision)
            && old.entry.title == snapshot.title
        {
            return Ok(Refresh {
                entry: self.lookup(&id)?.entry,
                updated: false,
            });
        }
        let mut next = self.stage(&link, &snapshot)?;
        self.complete(&link, &snapshot, &mut next)?;
        let final_marks = self.final_marks(&link, &next)?;
        let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
        self.publish(&link, &mut next, final_marks)?;
        Ok(Refresh {
            entry: next.entry,
            updated: true,
        })
    }

    fn import(&self, link: &Link, snapshot: Snapshot) -> Result<Opened, Error> {
        let mut next = self.stage(link, &snapshot)?;
        let final_marks = self.final_marks(link, &next)?;
        // A preparation may have finished while the pages were downloading.
        // Check before publishing, without waiting for unrelated sound banks.
        let mut guard = self.writer.lock().map_err(|_| Error::Storage)?;
        if let Some(previous) = self
            .records()?
            .into_iter()
            .find(|r| r.entry.id == next.entry.id)
            && previous.audio.is_some()
            && previous.pages(&self.root).is_ok()
            && previous.inspect(&self.root).1.is_some()
        {
            drop(guard);
            self.complete(link, &snapshot, &mut next)?;
            guard = self.writer.lock().map_err(|_| Error::Storage)?;
        }
        self.publish(link, &mut next, final_marks)?;
        let opened = self.activate(&next, snapshot.render, false);
        drop(guard);
        opened
    }

    pub(super) fn partial(&self, id: &ContentHash) -> PathBuf {
        self.root.join(format!(".partial-{id}"))
    }

    pub(super) fn stage(&self, link: &Link, snapshot: &Snapshot) -> Result<Record, Error> {
        let dir = self.partial(&score_id(link)?);
        fs::create_dir_all(&dir)?;
        // A retry reuses only pages matching the new manifest.
        link.download_pages(&dir, snapshot)?;
        self.staged_record(link, snapshot)
    }

    fn staged_record(&self, link: &Link, snapshot: &Snapshot) -> Result<Record, Error> {
        let id = score_id(link)?;
        let dir = self.partial(&id);
        let manifest = serde_json::to_vec(&snapshot.render).map_err(|_| Error::Corrupt)?;
        fs::write(dir.join("render.json"), &manifest)?;
        Ok(Record {
            entry: Entry {
                mark_key: Some(crate::marks::mark_key(
                    &id,
                    &snapshot.render.render_key,
                    snapshot.head,
                )),
                archived: false,
                score_id: Some(id.clone()),
                library_id: link.library_id(),
                imported_at: 0,
                modified_at: 0,
                version_id: snapshot.head.filter(|_| !snapshot.draft),
                sequence: None,
                version_summary: None,
                version_created_at: None,
                draft: snapshot.draft,
                retained: false,
                copied_marks: 0,
                protected: false,
                mark_status: None,
                marks_pending: false,
                id,
                title: snapshot.title.clone(),
                url: link.url(),
                kind: if link.is_public() {
                    Kind::Public
                } else {
                    Kind::Private
                },
                pages: snapshot.render.manifest.pages.len(),
                offline: Offline::new(State::Preparing),
                saved_at: 0,
            },
            folder: Uuid::new_v4(),
            head: snapshot.head,
            library_id: link.library_id(),
            audio: None,
            settings: Default::default(),
            revision: Some(snapshot.revision.clone()),
            geometry: ContentHash::of(&fs::read(dir.join("geometry.json"))?),
            manifest: ContentHash::of(&manifest),
        })
    }

    fn complete(&self, link: &Link, snapshot: &Snapshot, record: &mut Record) -> Result<(), Error> {
        let audio = link
            .prepare_audio(snapshot, &self.root, |_, _| {})
            .and_then(|audio| audio.verify(&self.root).map(|()| audio))
            .map_err(|issues| {
                if issues.iter().any(|i| i.reason == Reason::SourceChanged) {
                    Error::SourceChanged
                } else if issues.iter().any(|i| i.reason == Reason::NoSpace) {
                    Error::NoSpace
                } else if issues.iter().any(|i| i.reason == Reason::Storage) {
                    Error::Storage
                } else {
                    Error::Incomplete
                }
            })?;
        record.save_audio(&self.partial(&record.entry.id), &audio)
    }

    // Called under the writer lock. Re-read the index to keep work that
    // completed on other scores during the download.
    pub(super) fn publish(
        &self,
        link: &Link,
        next: &mut Record,
        final_marks: Option<ossia_types::MarkSnapshot>,
    ) -> Result<(), Error> {
        self.publish_with(link, next, final_marks, |records| self.persist(records))
    }

    fn publish_with(
        &self,
        link: &Link,
        next: &mut Record,
        final_marks: Option<ossia_types::MarkSnapshot>,
        commit: impl FnOnce(&[Record]) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let mut records = self.records()?;
        let mut old = records
            .iter()
            .position(|r| r.entry.id == next.entry.id)
            .map(|i| records.remove(i));
        // Edits made during the GET belong to the old journal. Merge them
        // before testing for archive content and before copying safe anchors.
        if let Some(snapshot) = final_marks {
            let prior = old.as_ref().ok_or(Error::VersionChanged)?;
            let key = crate::marks::mark_key(
                &next.entry.id,
                &snapshot.render_key,
                snapshot.head_version_id,
            );
            if !prior.syncable() || prior.key() != &key || next.key() == &key {
                return Err(Error::VersionChanged);
            }
            self.marks
                .load(&key)?
                .reconcile(&self.marks, &key, snapshot, false)?;
        }
        let previous_time = old.as_ref().map_or(0, |r| r.entry.saved_at);
        let imported = old.as_ref().map(|r| r.entry.imported_at);
        let unchanged = old
            .as_ref()
            .filter(|r| r.key() == next.key() && r.entry.title == next.entry.title)
            .map(|r| r.entry.modified_at);
        let mut migration = None;
        if let Some(prior) = &old
            && prior.key() != next.key()
            && ((prior.entry.version_id.is_some()
                && prior.entry.version_id != next.entry.version_id)
                || self.marks.has_content(prior.key())?)
        {
            let mut archive = prior.archive();
            // Keep the published pages and playback available throughout a
            // refresh. A changed layout of the same version stays local.
            if prior.entry.version_id != next.entry.version_id && prior.entry.version_id.is_some() {
                archive.entry.retained = false;
                archive.library_id = prior.library_id;
            } else {
                archive.entry.version_id = None;
            }
            // A saved version has its own desktop drawing. Never copy its
            // ink into another formal version even if their renders match.
            if prior.entry.version_id.is_none() {
                migration = self.migrate(prior, next)?;
            }
            if let Some(marks) = &migration {
                archive.entry.copied_marks = marks.annotations.len() + marks.strokes.len();
            }
            records.push(archive);
            old = None;
        }
        // A previously retained layout can become current again.
        let restored = records
            .iter()
            .position(|r| r.entry.archived && r.key() == next.key())
            .map(|i| records.remove(i));
        if let Some(library) = next.library_id {
            for record in records.iter_mut().filter(|r| r.library_id == Some(library)) {
                record.entry.url = Link::parse(&record.entry.url)?.relocated_url(link)?;
            }
        }
        next.entry.saved_at = (SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(|_| Error::Storage)?
            .as_millis() as u64)
            .max(previous_time.saturating_add(1));
        next.entry.imported_at = imported.unwrap_or(next.entry.saved_at);
        next.entry.modified_at = unchanged.unwrap_or(next.entry.saved_at);
        let folder = self.root.join(next.folder.to_string());
        fs::rename(self.partial(&next.entry.id), &folder)?;
        records.insert(0, next.clone());
        // Only a brand new journal may be seeded. A restored layout owns its
        // existing edits, including deliberate deletions.
        let result = if let Some(marks) = migration {
            self.marks.seed(next.key(), marks).and_then(|()| {
                commit(&records).inspect_err(|_| {
                    let _ = fs::remove_file(self.marks.mark_path(next.key()));
                })
            })
        } else {
            commit(&records)
        };
        if let Err(error) = result {
            let _ = fs::remove_dir_all(folder);
            return Err(error);
        }
        for old in old.into_iter().chain(restored) {
            self.reader.retire(self.root.join(old.folder.to_string()))?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/library/updates.rs"]
mod tests;
