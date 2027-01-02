//! Persist display metadata separately from Keychain credentials.
use super::*;
use crate::source::pairing::{LibraryInfo, Pairing, Probe, RemotePage};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

pub(super) type Requests = Mutex<HashMap<Uuid, (Instant, Arc<Probe>)>>;

impl Library {
    pub fn libraries(&self) -> Result<Vec<LibraryInfo>, Error> {
        let mut items: Vec<LibraryInfo> = match fs::read(self.root.join("libraries.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        for item in &mut items {
            item.check()?
        }
        Ok(items)
    }

    fn remember(&self, info: LibraryInfo) -> Result<LibraryInfo, Error> {
        let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
        let mut items = self.libraries()?;
        items.retain(|item| item.library_id != info.library_id);
        items.push(info.clone());
        fs::create_dir_all(&self.root)?;
        let mut tmp = NamedTempFile::new_in(&self.root)?;
        tmp.write_all(&serde_json::to_vec(&items).map_err(|_| Error::Storage)?)?;
        tmp.as_file().sync_all()?;
        tmp.persist(self.root.join("libraries.json"))
            .map_err(|e| Error::from(e.error))?;

        let mut records = self.records()?;
        let mut changed = false;
        for r in records
            .iter_mut()
            .filter(|r| r.library_id == Some(info.library_id))
        {
            let doc = Link::parse(&r.entry.url)?
                .document_id()
                .ok_or(Error::Corrupt)?;
            let url = format!("{}/scores?documentId={doc}", info.address);
            if r.entry.url != url {
                r.entry.url = url;
                changed = true;
            }
        }
        if changed {
            self.persist(&records)?;
        }
        Ok(info)
    }

    pub fn probe(&self, url: &str) -> Result<LibraryInfo, Error> {
        let info = Probe::fetch(url)?.info;
        if info.authorized {
            self.remember(info)
        } else {
            Ok(info)
        }
    }

    pub fn pair(&self, url: &str, library: Uuid, name: String) -> Result<Pairing, Error> {
        let probe = Probe::fetch(url)?;
        if probe.info.library_id != library {
            return Err(Error::SourceChanged);
        }
        let request = probe.start(name)?;
        let mut pending = self.requests.lock().map_err(|_| Error::Storage)?;
        pending.retain(|_, (started, _)| started.elapsed() < Duration::from_secs(120));
        pending.insert(request.id, (Instant::now(), Arc::new(probe)));
        Ok(request)
    }

    pub fn poll(&self, id: Uuid) -> Result<Option<LibraryInfo>, Error> {
        let probe = self
            .requests
            .lock()
            .map_err(|_| Error::Storage)?
            .get(&id)
            .filter(|(started, _)| started.elapsed() < Duration::from_secs(120))
            .map(|(_, probe)| Arc::clone(probe))
            .ok_or(Error::Expired)?;
        let token = match probe.poll(id) {
            Ok(Some(token)) => token,
            Ok(None) => return Ok(None),
            Err(error @ (Error::Denied | Error::Expired)) => {
                self.requests
                    .lock()
                    .map_err(|_| Error::Storage)?
                    .remove(&id);
                return Err(error);
            }
            Err(error) => return Err(error),
        };
        if self
            .requests
            .lock()
            .map_err(|_| Error::Storage)?
            .remove(&id)
            .is_none()
        {
            return Err(Error::Expired);
        }
        self.remember(probe.approve(token)?).map(Some)
    }

    pub fn cancel(&self, id: Uuid) -> Result<(), Error> {
        let active = self
            .requests
            .lock()
            .map_err(|_| Error::Storage)?
            .remove(&id);
        if let Some((_, probe)) = active {
            probe.cancel(id)?;
        }
        Ok(())
    }

    pub fn remote(&self, library: Uuid, offset: usize) -> Result<RemotePage, Error> {
        self.libraries()?
            .into_iter()
            .find(|info| info.library_id == library)
            .ok_or(Error::Unauthorized)?
            .remote(offset)
    }
}
