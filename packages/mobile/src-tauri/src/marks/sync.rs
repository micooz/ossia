//! Persist each operation before upload and replay it until its receipt is known.
use super::*;

impl Journal {
    // A historical version accepts only drawing writes. Its annotations are
    // read from the desktop without committing local Agent requests.
    pub(crate) fn merge_drawing(
        &mut self,
        store: &MarkStore,
        key: &ContentHash,
        snapshot: &MarkSnapshot,
        drawing: &ossia_types::Drawing,
    ) -> Result<bool, Error> {
        let mut remote = snapshot.clone();
        remote.marks.strokes.clone_from(&drawing.strokes);
        let previous = self.local.clone();
        if self.flight.is_none() && self.base == remote.marks {
            return Ok(false);
        }
        self.receive(remote);
        store.save(key, self)?;
        Ok(previous != self.local)
    }

    pub(crate) fn stage_drawing(&self, remote: &mut ossia_types::Drawing) -> bool {
        if self.local.strokes == remote.strokes {
            return false;
        }
        remote.strokes.clone_from(&self.local.strokes);
        true
    }

    pub(crate) fn client(&mut self, store: &MarkStore, key: &ContentHash) -> Result<Uuid, Error> {
        if self.generation == 0 {
            store.save(key, self)?;
        }
        Ok(self.client)
    }

    pub(crate) fn failed(
        &mut self,
        store: &MarkStore,
        key: &ContentHash,
        error: Error,
    ) -> Result<(), Error> {
        if error == Error::Rejected {
            self.flight = None;
            store.save(key, self)?;
        }
        Ok(())
    }

    pub(crate) fn reconcile(
        &mut self,
        store: &MarkStore,
        key: &ContentHash,
        snapshot: MarkSnapshot,
        can_upload: bool,
    ) -> Result<Option<MarkWrite>, Error> {
        let revision = snapshot.revision.clone();
        if self.flight.is_none() && self.local == snapshot.marks && self.base == snapshot.marks {
            return Ok(None);
        }
        // A timed-out PUT may still be running. Until the server
        // advances, replay its exact operation, even after new edits.
        if let Some(flight) = &self.flight
            && flight.expected == revision
            && snapshot.receipt != Some(flight.operation)
        {
            if !can_upload {
                return Ok(None);
            }
            Ok(Some(flight.clone()))
        } else {
            self.receive(snapshot);
            if !self.pending() || !can_upload {
                store.save(key, self)?;
                return Ok(None);
            }
            let write = MarkWrite {
                expected: revision,
                operation: Uuid::new_v4(),
                marks: self.local.clone(),
            };
            self.flight = Some(write.clone());
            store.save(key, self)?;
            Ok(Some(write))
        }
    }
}

#[cfg(test)]
#[path = "../../tests/marks/sync.rs"]
mod tests;
