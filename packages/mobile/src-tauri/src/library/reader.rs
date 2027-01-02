//! Pin the open edition across index replacements until another score is opened.
use super::*;

#[derive(Default)]
pub(super) struct Reader {
    active: Mutex<Option<Active>>,
}

/// The reader is only allowed to resolve the current snapshot's exact file names.
struct Active {
    record: Record,
    dir: PathBuf,
    prefix: String,
    pages: Vec<u32>,
    audio: Option<Arc<Audio>>,
    retired: bool,
}

impl Drop for Active {
    fn drop(&mut self) {
        if self.retired {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

impl Reader {
    pub(super) fn retire(&self, old_dir: PathBuf) -> Result<(), Error> {
        let mut active = self.active.lock().map_err(|_| Error::Storage)?;
        if let Some(current) = active.as_mut().filter(|current| current.dir == old_dir) {
            current.retired = true;
        } else {
            let _ = fs::remove_dir_all(old_dir);
        }

        Ok(())
    }

    // Retain the old files only after the archive is durable in the index.
    pub(super) fn retain(
        &self,
        key: &ContentHash,
        publish: impl FnOnce(&Record) -> Result<(), Error>,
    ) -> Result<Record, Error> {
        let mut active = self.active.lock().map_err(|_| Error::Storage)?;
        let current = active
            .as_mut()
            .filter(|a| a.retired && a.record.key() == key)
            .ok_or(Error::VersionChanged)?;
        let copy = current.record.archive();
        publish(&copy)?;
        current.retired = false;
        Ok(copy)
    }

    pub(super) fn current_audio(&self, edition: Uuid) -> Result<Arc<Audio>, Error> {
        self.active
            .lock()
            .map_err(|_| Error::Storage)?
            .as_ref()
            .filter(|a| a.record.folder == edition)
            .and_then(|a| a.audio.clone())
            .ok_or(Error::VersionChanged)
    }

    pub(super) fn attach_audio(
        &self,
        record: &Record,
        audio: Option<Arc<Audio>>,
    ) -> Result<(), Error> {
        if let Some(active) = self.active.lock().map_err(|_| Error::Storage)?.as_mut()
            && active.record.folder == record.folder
        {
            active.record = record.clone();
            active.audio = audio;
        }
        Ok(())
    }
}

impl Library {
    pub(super) fn read(&self, record: &Record, cached: bool) -> Result<Opened, Error> {
        let render = record.pages(&self.root)?;
        self.activate(record, render, cached)
    }

    pub(super) fn activate(
        &self,
        record: &Record,
        render: RenderReference,
        cached: bool,
    ) -> Result<Opened, Error> {
        let mut entry = record.entry.clone();
        let (offline, audio) = record.inspect(&self.root);
        entry.offline = offline;
        *self.reader.active.lock().map_err(|_| Error::Storage)? = Some(Active {
            record: record.clone(),
            dir: self.root.join(record.folder.to_string()),
            prefix: format!("/{}/", record.folder),
            pages: render.manifest.pages.iter().map(|p| p.page).collect(),
            audio,
            retired: false,
        });
        let marks = self
            .marks
            .load(record.key())
            .ok()
            .map(|file| file.view(record.syncable()));
        entry.mark_key = Some(record.key().clone());
        Ok(Opened {
            marks,
            edition: record.folder,
            render,
            cached,
            settings: {
                let mut settings = record.settings.clone();
                if entry.offline.state != State::Playable {
                    settings.instruments.clear();
                }
                settings
            },
            entry,
        })
    }

    pub fn resource(&self, path: &str) -> Option<(&'static str, Vec<u8>)> {
        let active = self.reader.active.lock().ok()?;
        let current = active.as_ref()?;
        let name = path.strip_prefix(&current.prefix)?;
        let mime = if name == "geometry.json" {
            "application/json"
        } else if current
            .pages
            .iter()
            .any(|page| name == format!("{page}.svg"))
        {
            "image/svg+xml"
        } else {
            let audio = current.audio.clone()?;
            drop(active);
            return audio.resource(&self.root, name);
        };
        // Keep the edition pinned until the read finishes.
        let file = current.dir.join(name);
        Some((mime, fs::read(file).ok()?))
    }
}

impl Reader {
    pub(super) fn pinned(&self, folder: Uuid) -> Result<bool, Error> {
        Ok(self
            .active
            .lock()
            .map_err(|_| Error::Storage)?
            .as_ref()
            .is_some_and(|r| r.record.folder == folder))
    }

    pub(super) fn is_open(&self) -> Result<bool, Error> {
        Ok(self.active.lock().map_err(|_| Error::Storage)?.is_some())
    }
}

impl Library {
    /// Release only the edition the reader actually left.
    pub fn close(&self, edition: Uuid) -> Result<(), Error> {
        let mut active = self.reader.active.lock().map_err(|_| Error::Storage)?;
        if active.as_ref().is_some_and(|a| a.record.folder == edition) {
            *active = None;
        }
        Ok(())
    }
}
