//! Coordinate the index, active edition and offline jobs under one writer.
mod connections;
mod history;
mod removal;
pub use removal::RemovalPlan;
mod edition;
mod index;
mod marks;
mod migration;
mod reader;
mod sounds;
mod storage;
pub use sounds::SoundChange;
mod updates;

use crate::marks::MarkStore;
pub use crate::marks::{MarkEdit, MarkView};
use reader::Reader;
pub use updates::Refresh;

use crate::{
    error::Error,
    playback::{Audio, Issue, Reason},
    source::{Link, Snapshot, Title},
};
use ossia_types::{ContentHash, RenderReference};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};
use tempfile::NamedTempFile;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Private,
    Public,
}

/// Capabilities of this particular saved edition. Old indexes only saved pages.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum State {
    #[default]
    Readable,
    Preparing,
    Playable,
    Damaged,
}

/// Preparation or integrity result shown in the library and in the reader.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Offline {
    state: State,
    issues: Vec<Issue>,
}

impl Offline {
    fn new(state: State) -> Self {
        Self {
            state,
            issues: Vec::new(),
        }
    }

    fn incomplete(issues: Vec<Issue>) -> Self {
        Self {
            state: State::Readable,
            issues,
        }
    }
}

/// Only index data crosses the bridge at startup.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    id: ContentHash,
    title: Title,
    url: String,
    kind: Kind,
    pages: usize,
    saved_at: u64,
    #[serde(default)]
    score_id: Option<ContentHash>,
    #[serde(default)]
    library_id: Option<Uuid>,
    #[serde(default)]
    imported_at: u64,
    #[serde(default)]
    modified_at: u64,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    retained: bool,
    #[serde(default)]
    version_id: Option<ossia_types::VersionId>,
    #[serde(default)]
    sequence: Option<u64>,
    #[serde(default)]
    version_summary: Option<String>,
    #[serde(default)]
    version_created_at: Option<String>,
    #[serde(default)]
    mark_key: Option<ContentHash>,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    copied_marks: usize,
    #[serde(skip_deserializing, default)]
    protected: bool,
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    mark_status: Option<crate::marks::Status>,
    #[serde(skip_deserializing, skip_serializing_if = "std::ops::Not::not")]
    marks_pending: bool,
    #[serde(default)]
    offline: Offline,
}

#[derive(Clone, Serialize, Deserialize)]
struct Record {
    entry: Entry,
    folder: Uuid,
    #[serde(default)]
    head: Option<ossia_types::VersionId>,
    // Absent on publications and pre-identity private copies.
    #[serde(default)]
    library_id: Option<Uuid>,
    geometry: ContentHash,
    manifest: ContentHash,
    #[serde(default)]
    revision: Option<ContentHash>,
    #[serde(default)]
    audio: Option<ContentHash>,
    #[serde(default)]
    settings: ossia_types::ScoreSettings,
}

/// Only a completed snapshot can back a reader.
#[derive(Debug, Serialize)]
pub struct Opened {
    edition: Uuid,
    entry: Entry,
    render: RenderReference,
    cached: bool,
    settings: ossia_types::ScoreSettings,
    marks: Option<MarkView>,
}

/// Single-writer store for the application data directory.
pub struct Library {
    root: PathBuf,
    writer: Mutex<()>,
    requests: connections::Requests,
    downloads: Mutex<()>,
    imports: Mutex<()>,
    syncing: Mutex<std::collections::HashSet<ContentHash>>,
    reader: Reader,
    marks: MarkStore,
}

impl Library {
    pub fn new(root: PathBuf) -> Self {
        Self {
            marks: MarkStore::new(root.clone()),
            root,
            writer: Mutex::new(()),
            requests: Default::default(),
            downloads: Mutex::new(()),
            imports: Mutex::new(()),
            syncing: Mutex::default(),
            reader: Reader::default(),
        }
    }

    pub fn list(&self) -> Result<Vec<Entry>, Error> {
        Ok(self
            .records()?
            .into_iter()
            .map(|record| self.with_mark_status(record))
            .collect())
    }

    pub fn open_saved(&self, id: ContentHash) -> Result<Opened, Error> {
        // Do not replace an active audio mapping with stale index data if
        // preparation finishes while this score is being reopened.
        let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
        let records = self.records()?;
        let record = records
            .iter()
            .find(|r| r.entry.id == id)
            .ok_or(Error::Corrupt)?;
        self.read(record, false)
    }

    /// An explicit preflight reads every file without activating a different score.
    pub fn verify(&self) -> Result<Vec<Entry>, Error> {
        let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
        let mut records = self.records()?;
        for record in &mut records {
            record.entry.offline = if record.pages(&self.root).is_ok() {
                record.inspect(&self.root).0
            } else {
                Offline::new(State::Damaged)
            };
        }
        if !records.is_empty() {
            self.persist(&records)?;
        }
        Ok(records
            .into_iter()
            .map(|record| self.with_mark_status(record))
            .collect())
    }

    /// Pin background work to one immutable download. A later import may have
    /// replaced this entry while a worker was waiting for the sound bank.
    pub fn prepare(
        &self,
        edition: Uuid,
        progress: impl Fn(usize, usize) + Sync,
    ) -> Result<Offline, Error> {
        let _download = self.downloads.lock().map_err(|_| Error::Storage)?;
        let record = self
            .records()?
            .into_iter()
            .find(|r| r.folder == edition)
            .ok_or(Error::Interrupted)?;
        if record.audio.is_some() && record.inspect(&self.root).1.is_some() {
            return Ok(Offline::new(State::Playable));
        }
        let link = record.connect()?;
        let snapshot = Snapshot {
            head: record.head,
            draft: record.entry.draft,
            revision: record.revision.clone().ok_or(Error::Corrupt)?,
            title: record.entry.title.clone(),
            render: record.pages(&self.root)?,
        };
        let result = link
            .prepare_audio(&snapshot, &self.root, progress)
            .and_then(|audio| audio.verify(&self.root).map(|()| audio));
        if let Err(issues) = &result
            && issues
                .iter()
                .any(|issue| issue.reason == Reason::SourceChanged)
        {
            return Err(Error::SourceChanged);
        }
        self.finish(edition, result)
    }

    fn finish(&self, edition: Uuid, result: Result<Audio, Vec<Issue>>) -> Result<Offline, Error> {
        let _guard = self.writer.lock().map_err(|_| Error::Storage)?;
        let mut records = self.records()?;
        let record = records
            .iter_mut()
            .find(|r| r.folder == edition)
            .ok_or(Error::Interrupted)?;
        let dir = self.root.join(edition.to_string());
        let audio = match result {
            Ok(audio) => {
                // A repair restores the source banks. A prior local override
                // may refer to a damaged bank that is no longer installed.
                record.settings.instruments.clear();
                record.save_audio(&dir, &audio)?;
                Some(Arc::new(audio))
            }
            Err(issues) => {
                record.entry.offline = Offline::incomplete(issues);
                None
            }
        };
        let offline = record.entry.offline.clone();
        let record = record.clone();
        self.persist(&records)?;
        self.reader.attach_audio(&record, audio)?;
        Ok(offline)
    }
}

#[cfg(test)]
#[path = "../tests/library.rs"]
mod tests;
