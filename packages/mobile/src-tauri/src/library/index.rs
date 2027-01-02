//! The atomic index is the publication point for a downloaded edition.
use super::*;
impl Library {
    pub(super) fn records(&self) -> Result<Vec<Record>, Error> {
        match fs::read(self.root.join("index.json")) {
            Ok(data) => {
                // Upgrade legacy indexes in memory; the next atomic write
                // persists metadata without touching existing score folders.
                let mut records: Vec<Record> =
                    serde_json::from_slice(&data).map_err(|_| Error::Corrupt)?;
                if records.iter().any(|r| r.entry.score_id.is_none()) {
                    migrate_groups(&mut records, &self.root);
                }
                for r in &mut records {
                    let e = &mut r.entry;
                    if e.score_id.is_none() || !e.archived {
                        e.score_id = Some(e.id.clone());
                        e.library_id = r.library_id;
                    }
                    if e.archived && r.library_id.is_none() {
                        e.retained = true
                    }
                    if e.imported_at == 0 {
                        e.imported_at = e.saved_at
                    }
                    if e.modified_at == 0 {
                        e.modified_at = e.saved_at
                    }
                }
                Ok(records)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e.into()),
        }
    }

    pub(super) fn persist(&self, records: &[Record]) -> Result<(), Error> {
        let mut index = NamedTempFile::new_in(&self.root)?;
        index.write_all(&serde_json::to_vec(records).map_err(|_| Error::Storage)?)?;
        index.as_file().sync_all()?;
        index
            .persist(self.root.join("index.json"))
            .map_err(|e| Error::from(e.error))?;
        Ok(())
    }

    pub(super) fn lookup(&self, id: &ContentHash) -> Result<Record, Error> {
        self.records()?
            .into_iter()
            .find(|r| &r.entry.id == id)
            .ok_or(Error::Corrupt)
    }
}

// Pre-grouping archives dropped their library UUID. Their journal key, when
// present, still binds the exact parent score, render and head. A title or
// former LAN address is never sufficient evidence for attaching an archive.
fn migrate_groups(records: &mut [Record], root: &Path) {
    let mut parents = Vec::new();
    for r in records.iter().filter(|r| !r.entry.archived) {
        parents.push((r.entry.id.clone(), r.library_id, r.entry.saved_at));
    }
    for r in records
        .iter_mut()
        .filter(|r| r.entry.archived && r.entry.score_id.is_none())
    {
        let Some(mark) = &r.entry.mark_key else {
            continue;
        };
        let Ok(render) = r.render(root) else { continue };
        if let Some((id, library, earliest)) = parents
            .iter_mut()
            .find(|(id, _, _)| crate::marks::mark_key(id, &render.render_key, r.head) == *mark)
        {
            r.entry.score_id = Some(id.clone());
            r.entry.library_id = *library;
            *earliest = (*earliest).min(r.entry.saved_at);
        }
    }
    for r in records.iter_mut().filter(|r| r.entry.imported_at == 0) {
        if let Some((_, _, time)) = parents
            .iter()
            .find(|(id, _, _)| r.entry.score_id.as_ref().unwrap_or(&r.entry.id) == id)
        {
            r.entry.imported_at = *time;
        }
    }
}

#[cfg(test)]
#[path = "../../tests/library/index.rs"]
mod tests;
