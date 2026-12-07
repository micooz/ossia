use crate::{
    conflict, db, not_found, storage_error, DocumentId, Library, Result, Version, VersionId,
};
use rusqlite::params;
use std::collections::{HashMap, HashSet};

impl Library {
    /// Remove historical versions atomically while preserving the remaining ancestry.
    pub fn delete_versions(&self, document: DocumentId, ids: &[VersionId]) -> Result<()> {
        if ids.is_empty() {
            return Err(crate::AppError::invalid("select at least one version"));
        }
        let selected: HashSet<_> = ids.iter().copied().collect();
        if selected.len() != ids.len() {
            return Err(crate::AppError::invalid("duplicate version"));
        }
        let mut conn = self.db()?;
        let tx = conn.transaction().map_err(storage_error)?;
        let doc = db::document(&tx, document)?;
        if doc.head.is_some_and(|head| selected.contains(&head)) {
            return Err(conflict("cannot delete the current version"));
        }
        let versions: Vec<Version> = {
            let mut statement = tx
                .prepare("SELECT body FROM versions WHERE document_id=?1 ORDER BY seq")
                .map_err(storage_error)?;
            let rows = statement
                .query_map([document.to_string()], |row| row.get::<_, String>(0))
                .map_err(storage_error)?;
            rows.map(|row| db::decode(row.map_err(storage_error)?))
                .collect::<Result<_>>()?
        };
        let by_id: HashMap<_, _> = versions.iter().map(|v| (v.version_id, v)).collect();
        if selected.iter().any(|id| !by_id.contains_key(id)) {
            return Err(not_found());
        }
        for version in versions
            .iter()
            .filter(|v| !selected.contains(&v.version_id))
        {
            let mut parent = version.parent_version_id;
            while let Some(id) = parent {
                if !selected.contains(&id) {
                    break;
                }
                parent = by_id.get(&id).ok_or_else(not_found)?.parent_version_id;
            }
            if parent != version.parent_version_id {
                let mut updated = version.clone();
                updated.parent_version_id = parent;
                tx.execute(
                    "UPDATE versions SET parent_version_id=?1, body=?2 WHERE version_id=?3",
                    params![
                        parent.map(|id| id.to_string()),
                        db::encode(&updated)?,
                        version.version_id.to_string()
                    ],
                )
                .map_err(storage_error)?;
            }
        }
        for version in versions
            .iter()
            .rev()
            .filter(|v| selected.contains(&v.version_id))
        {
            tx.execute(
                "DELETE FROM versions WHERE version_id=?1",
                [version.version_id.to_string()],
            )
            .map_err(storage_error)?;
        }
        tx.commit().map_err(storage_error)
    }
}
