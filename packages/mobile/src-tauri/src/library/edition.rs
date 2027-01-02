//! Validate downloaded pages and attach verified playback metadata.
use super::*;

pub(super) fn read_checked(path: &Path, hash: &ContentHash) -> Result<Vec<u8>, Error> {
    let data = fs::read(path).map_err(|_| Error::Corrupt)?;
    if ContentHash::of(&data) != *hash {
        return Err(Error::Corrupt);
    }
    Ok(data)
}

impl Library {
    /// Read only the indexed first page, without activating or refreshing this edition.
    pub fn first_page(&self, id: &ContentHash, saved_at: u64) -> Result<String, Error> {
        let record = self.lookup(id)?;
        if record.entry.saved_at != saved_at {
            return Err(Error::VersionChanged);
        }
        let render = record.render(&self.root)?;
        let page = render.manifest.pages.first().ok_or(Error::Corrupt)?;
        let path = self
            .root
            .join(record.folder.to_string())
            .join(format!("{}.svg", page.page));
        let bytes = read_checked(&path, &page.artifact.sha256)?;
        String::from_utf8(bytes).map_err(|_| Error::Corrupt)
    }
}

impl Record {
    pub(super) fn render(&self, root: &Path) -> Result<RenderReference, Error> {
        let path = root.join(self.folder.to_string()).join("render.json");
        let data = read_checked(&path, &self.manifest)?;
        serde_json::from_slice(&data).map_err(|_| Error::Corrupt)
    }

    pub(super) fn pages(&self, root: &Path) -> Result<RenderReference, Error> {
        let dir = root.join(self.folder.to_string());
        let render = self.render(root)?;
        read_checked(&dir.join("geometry.json"), &self.geometry)?;
        for page in &render.manifest.pages {
            read_checked(
                &dir.join(format!("{}.svg", page.page)),
                &page.artifact.sha256,
            )?;
        }
        Ok(render)
    }

    // Changing sounds stages a new manifest before publishing its digest.
    // Older editions have their original manifest at the fixed name.
    pub(super) fn audio_file(&self, root: &Path, hash: &ContentHash) -> PathBuf {
        let dir = root.join(self.folder.to_string());
        let file = dir.join(format!("audio-{hash}.json"));
        if file.exists() {
            file
        } else {
            dir.join("audio.json")
        }
    }

    pub(super) fn inspect(&self, root: &Path) -> (Offline, Option<Arc<Audio>>) {
        let Some(hash) = &self.audio else {
            let mut offline = self.entry.offline.clone();
            // Page repair alone cannot confer playback capability.
            if !matches!(offline.state, State::Preparing | State::Readable) {
                offline.state = State::Readable;
            }
            return (offline, None);
        };
        let file = self.audio_file(root, hash);
        let Some(audio) = read_checked(&file, hash)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Audio>(&bytes).ok())
        else {
            return (
                Offline::incomplete(vec![Issue {
                    instrument: None,
                    reason: Reason::Damaged,
                }]),
                None,
            );
        };
        match audio.verify(root) {
            Ok(()) => (Offline::new(State::Playable), Some(Arc::new(audio))),
            Err(issues) => (Offline::incomplete(issues), None),
        }
    }

    pub(super) fn save_audio(&mut self, dir: &Path, audio: &Audio) -> Result<(), Error> {
        let bytes = serde_json::to_vec(audio).map_err(|_| Error::Corrupt)?;
        let mut file = NamedTempFile::new_in(dir)?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        let hash = ContentHash::of(&bytes);
        file.persist(dir.join(format!("audio-{hash}.json")))
            .map_err(|e| Error::from(e.error))?;
        self.audio = Some(hash);
        self.entry.offline = Offline::new(State::Playable);
        Ok(())
    }
}

impl Record {
    pub(super) fn key(&self) -> &ContentHash {
        self.entry.mark_key.as_ref().unwrap_or(&self.entry.id)
    }

    pub(super) fn syncable(&self) -> bool {
        matches!(self.entry.kind, Kind::Private)
            && self.library_id.is_some()
            && self.entry.mark_key.is_some()
            && !self.entry.retained
    }

    pub(super) fn archive(&self) -> Self {
        let mut copy = self.clone();
        copy.entry.id = ContentHash::of(format!("archive:{}", self.key()).as_bytes());
        copy.entry.mark_key = Some(self.key().clone());
        copy.entry.archived = true;
        copy.entry.draft = false;
        copy.entry.retained = true;
        copy.library_id = None;
        copy
    }
}

#[cfg(test)]
#[path = "../../tests/library/edition.rs"]
mod tests;
