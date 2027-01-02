//! Whole-score removal with an optimistic confirmation over every edition.
use super::*;
use std::collections::HashSet;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovalPlan {
    pub token: ContentHash,
    pub at_risk: usize,
}

fn usage(dir: &Path) -> Result<u64, Error> {
    let mut bytes = 0u64;
    for item in fs::read_dir(dir)? {
        let item = item?;
        let ty = item.file_type()?;
        if ty.is_file() {
            bytes += item.metadata()?.len()
        }
        if ty.is_dir() {
            bytes += usage(&item.path())?
        }
    }
    Ok(bytes)
}

impl Library {
    pub fn storage_bytes(&self) -> Result<u64, Error> {
        if !self.root.try_exists()? {
            return Ok(0);
        }
        usage(&self.root)
    }

    fn review(&self, records: &[Record], ids: &[ContentHash]) -> Result<RemovalPlan, Error> {
        let selected: HashSet<_> = ids.iter().collect();
        if selected.is_empty() || selected.len() != ids.len() {
            return Err(Error::Invalid);
        }
        let mut at_risk = HashSet::new();
        let mut found = HashSet::new();
        let mut snapshot = Vec::new();
        for r in records {
            let group = r.entry.score_id.as_ref().ok_or(Error::Corrupt)?;
            if !selected.contains(group) {
                continue;
            }
            found.insert(group);
            let journal = self.marks.load(r.key());
            if !journal
                .as_ref()
                .is_ok_and(|journal| !journal.blocks_removal(r.syncable()))
            {
                at_risk.insert(group);
            }
            snapshot.push((
                &r.entry.id,
                group,
                r.folder,
                r.entry.saved_at,
                journal.ok().map(|v| v.generation()),
            ));
        }
        if found != selected {
            return Err(Error::VersionChanged);
        }
        snapshot.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        let data = serde_json::to_vec(&snapshot).map_err(|_| Error::Storage)?;
        Ok(RemovalPlan {
            token: ContentHash::of(&data),
            at_risk: at_risk.len(),
        })
    }

    pub fn removal_plan(&self, ids: &[ContentHash]) -> Result<RemovalPlan, Error> {
        let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
        self.review(&self.records()?, ids)
    }

    pub fn remove_scores(&self, ids: &[ContentHash], token: &ContentHash) -> Result<(), Error> {
        let _imports = self.imports.try_lock().map_err(|_| Error::Busy)?;
        let _downloads = self.downloads.try_lock().map_err(|_| Error::Busy)?;
        let _writer = self.writer.lock().map_err(|_| Error::Storage)?;
        if self.reader.is_open()? {
            return Err(Error::Busy);
        }
        let records = self.records()?;
        if &self.review(&records, ids)?.token != token {
            return Err(Error::VersionChanged);
        }
        let selected: HashSet<_> = ids.iter().collect();
        let (removed, keep): (Vec<_>, Vec<_>) = records.into_iter().partition(|record| {
            record
                .entry
                .score_id
                .as_ref()
                .is_some_and(|id| selected.contains(id))
        });
        let syncing = self.syncing.lock().map_err(|_| Error::Storage)?;
        if removed.iter().any(|r| syncing.contains(r.key())) {
            return Err(Error::Busy);
        }
        self.persist(&keep)?;
        for r in &removed {
            let path = self.marks.mark_path(r.key());
            if !keep.iter().any(|other| other.key() == r.key()) && path.try_exists()? {
                fs::remove_file(path)?
            }
            let partial = self.partial(&r.entry.id);
            if partial.try_exists()? {
                fs::remove_dir_all(partial)?
            }
        }
        if !removed.is_empty() {
            self.collect(&keep, Some(&removed))?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/library/removal.rs"]
mod tests;
