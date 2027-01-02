//! Atomic per-layout journals. Local edits never wait for a LAN request.
mod merge;
mod sync;
use crate::error::Error;
use merge::{Conflict, merge};
use ossia_types::{ContentHash, MarkSnapshot, MarkWrite, ScoreMarks, VersionId};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};
use tempfile::NamedTempFile;
use uuid::Uuid;

pub(crate) fn mark_key(
    id: &ContentHash,
    render: &ContentHash,
    head: Option<VersionId>,
) -> ContentHash {
    ContentHash::of(
        format!(
            "marks:{id}:{render}:{}",
            head.map(|v| v.to_string()).unwrap_or_default()
        )
        .as_bytes(),
    )
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Status {
    Local,
    Pending,
    Synced,
    Conflict,
    Failed,
}

/// Local state for the pinned reader, including conflicts across restarts.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkView {
    generation: u64,
    marks: ScoreMarks,
    conflicts: Vec<Conflict>,
    pub(crate) status: Status,
    syncable: bool,
    pub(crate) pending: bool,
    pub(crate) error: Option<Error>,
}

/// A change relative to the marks actually shown when the user edited them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkEdit {
    previous: ScoreMarks,
    marks: ScoreMarks,
    resolution: Option<Resolution>,
}

#[derive(Deserialize)]
struct Resolution {
    id: Uuid,
    local: bool,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Journal {
    client: Uuid,
    generation: u64,
    base: ScoreMarks,
    local: ScoreMarks,
    flight: Option<MarkWrite>,
    conflicts: Vec<Conflict>,
}

impl Journal {
    pub(crate) fn edit(&mut self, edit: MarkEdit) -> Result<(), Error> {
        if let Some(choice) = edit.resolution {
            let i = self
                .conflicts
                .iter()
                .position(|c| c.id() == choice.id)
                .ok_or(Error::Interrupted)?;
            let conflict = self.conflicts.remove(i);
            if choice.local {
                conflict.restore(&mut self.local, &mut self.conflicts);
            }
        } else {
            self.local = merge(
                &edit.previous,
                &edit.marks,
                &self.local,
                &mut self.conflicts,
            );
        }
        Ok(())
    }

    pub(crate) fn visible(&self) -> &ScoreMarks {
        &self.local
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn edit_drawing(&mut self, edit: MarkEdit) -> Result<(), Error> {
        if edit.previous.annotations != edit.marks.annotations
            || edit.resolution.as_ref().is_some_and(|choice| {
                self.conflicts
                    .iter()
                    .any(|c| matches!(c,Conflict::Annotation{id,..} if *id==choice.id))
            })
        {
            return Err(Error::Rejected);
        }
        self.edit(edit)
    }

    fn pending(&self) -> bool {
        self.flight.is_some() || self.local != self.base
    }

    pub(crate) fn blocks_removal(&self, syncable: bool) -> bool {
        self.pending() || !self.conflicts.is_empty() || (!syncable && self.protected())
    }

    pub(crate) fn transferable(self) -> ScoreMarks {
        if self.conflicts.is_empty() {
            return self.local;
        }
        let mut marks = self.local;
        for conflict in self.conflicts {
            match conflict {
                Conflict::Annotation { local, remote, .. } => {
                    for note in local.into_iter().chain(remote) {
                        marks.annotations.retain(|a| a.id != note.id);
                    }
                }
                Conflict::Drawing { page, .. } => marks.strokes.retain(|s| s.page != page),
            }
        }
        marks
    }

    fn protected(&self) -> bool {
        self.pending()
            || !self.conflicts.is_empty()
            || !self.local.annotations.is_empty()
            || !self.local.strokes.is_empty()
    }

    pub(crate) fn view(self, syncable: bool) -> MarkView {
        let pending = self.pending() && syncable;
        let status = if !self.conflicts.is_empty() {
            Status::Conflict
        } else if !syncable {
            Status::Local
        } else if pending {
            Status::Pending
        } else {
            Status::Synced
        };
        MarkView {
            generation: self.generation,
            marks: self.local,
            conflicts: self.conflicts,
            status,
            syncable,
            pending,
            error: None,
        }
    }

    // A reply may be lost after a successful commit. Recover the accepted
    // baseline before rebasing newer edits, even if the desktop edited again.
    fn receive(&mut self, snapshot: MarkSnapshot) {
        if let Some(write) = self.flight.take()
            && Some(write.operation) == snapshot.receipt
        {
            self.base = write.marks;
        }
        self.local = merge(
            &self.base,
            &self.local,
            &snapshot.marks,
            &mut self.conflicts,
        );
        self.base = snapshot.marks;
    }
}

/// Files under the app data directory, keyed by score, render and head.
pub(crate) struct MarkStore {
    root: PathBuf,
}

impl MarkStore {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self { root }
    }
    pub(crate) fn exists(&self, key: &ContentHash) -> bool {
        self.mark_path(key).exists()
    }

    pub(crate) fn mark_path(&self, key: &ContentHash) -> PathBuf {
        self.root.join(format!("marks-{key}.json"))
    }

    pub(crate) fn load(&self, key: &ContentHash) -> Result<Journal, Error> {
        match fs::read(self.mark_path(key)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Journal {
                client: Uuid::new_v4(),
                generation: 0,
                base: ScoreMarks::default(),
                local: ScoreMarks::default(),
                flight: None,
                conflicts: Vec::new(),
            }),
            Err(e) => Err(e.into()),
        }
    }

    pub(crate) fn has_content(&self, key: &ContentHash) -> Result<bool, Error> {
        Ok(self.load(key)?.protected())
    }

    pub(crate) fn seed(&self, key: &ContentHash, marks: ScoreMarks) -> Result<(), Error> {
        let mut file = self.load(key)?;
        if file.generation != 0 {
            return Err(Error::VersionChanged);
        }
        file.local = marks;
        self.save(key, &mut file)
    }

    pub(crate) fn save(&self, key: &ContentHash, file: &mut Journal) -> Result<(), Error> {
        file.generation += 1;
        let mut tmp = NamedTempFile::new_in(&self.root)?;
        serde_json::to_writer(&mut tmp, &file).map_err(|e| Error::from(io::Error::from(e)))?;
        tmp.as_file().sync_all()?;
        tmp.persist(self.mark_path(key))
            .map_err(|e| Error::from(e.error))?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/marks.rs"]
pub(crate) mod tests;
