//! Website identity belongs to a library document, independently of edits and renames.
use crate::*;

/// Validated publication and the browser snapshot captured on first import.
pub struct WebsiteImport {
    pub slug: String,
    pub revision: ContentHash,
    pub snapshot: serde_json::Value,
    pub settings: ScoreSettings,
}

/// A pending snapshot survives a shutdown between publication and state restoration.
pub struct WebsiteDocument {
    pub id: DocumentId,
    pub pending: Option<serde_json::Value>,
}

impl Library {
    /// Find the most recent active copy, also when an older trashed copy was restored.
    pub fn website_document(&self, slug: &str) -> Result<Option<WebsiteDocument>> {
        let conn = self.db()?;
        let row: Option<(String, Option<String>)> = conn.query_row(
            "SELECT document_id, pending FROM website_imports w JOIN documents USING(document_id)
             WHERE slug=?1 AND deleted_at IS NULL ORDER BY w.rowid DESC LIMIT 1",
            [slug], |row| Ok((row.get(0)?,row.get(1)?)),
        ).optional().map_err(storage_error)?;
        row.map(|(id, pending)| {
            Ok(WebsiteDocument {
                id: id.parse().map_err(storage_error)?,
                pending: pending.map(db::decode).transpose()?,
            })
        })
        .transpose()
    }

    /// Record completion only after the memory store has accepted the snapshot.
    pub fn finish_website_import(&self, id: DocumentId) -> Result<()> {
        self.db()?
            .execute(
                "UPDATE website_imports SET pending=NULL WHERE document_id=?1",
                [id.to_string()],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    /// Create the origin and pending memory in the same transaction as the score.
    pub fn import_website(
        &self,
        engine: &dyn EngineBackend,
        request: ImportRequest<'_>,
        website: &WebsiteImport,
        context: &RunContext,
    ) -> Result<ImportOutcome> {
        documents::score_settings::validate(&website.settings)?;
        self.import_checked(engine, request, None, None, Some(website), context)
    }
}

pub(super) fn record(tx: &Connection, id: DocumentId, website: &WebsiteImport) -> Result<()> {
    let inserted = tx
        .execute(
            "INSERT INTO website_imports(document_id,slug,revision,pending)
         SELECT ?1,?2,?3,?4 WHERE NOT EXISTS (
           SELECT 1 FROM website_imports JOIN documents USING(document_id)
           WHERE slug=?2 AND deleted_at IS NULL)",
            params![
                id.to_string(),
                website.slug,
                website.revision.as_str(),
                db::encode(&website.snapshot)?
            ],
        )
        .map_err(storage_error)?;
    if inserted == 0 {
        return Err(conflict("website score already imported"));
    }
    if !website.settings.instruments.is_empty() {
        let mut settings = website.settings.clone();
        settings.revision = 1;
        tx.execute(
            "INSERT INTO score_settings VALUES (?1,1,?2)",
            params![id.to_string(), db::encode(&settings)?],
        )
        .map_err(storage_error)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/website.rs"]
mod tests;
