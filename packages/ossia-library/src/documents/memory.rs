use crate::*;
use serde_json::{json, Value};

#[cfg(test)]
#[path = "../../tests/documents/memory.rs"]
mod tests;

/// Empty scope is document-wide. A render key separates drafts, versions and engine builds.
fn scope<'a>(render: &'a str, kind: &str) -> &'a str {
    match kind {
        "tempo" | "minimap" | "original" | "active" => "",
        _ => render,
    }
}

fn insert(
    tx: &Connection,
    document: DocumentId,
    render: &str,
    kind: &str,
    body: &Value,
    seed: bool,
) -> Result<()> {
    let query = if seed {
        "INSERT INTO score_memory VALUES (?1,?2,?3,1,?4) ON CONFLICT DO NOTHING"
    } else {
        "INSERT INTO score_memory VALUES (?1,?2,?3,1,?4) ON CONFLICT(document_id,scope,kind) DO UPDATE SET revision=revision+1,body=excluded.body WHERE body != excluded.body"
    };
    tx.execute(
        query,
        params![
            document.to_string(),
            scope(render, kind),
            kind,
            db::encode(body)?
        ],
    )
    .map_err(storage_error)?;
    Ok(())
}

impl Library {
    /// Validate imported strokes before registering a website import.
    pub fn validate_memory_drawing(drawing: &Drawing) -> Result<()> {
        super::drawing::validate(drawing)
    }
    /// Only load explicitly requested fields. A stored null is a deliberate clear, not a missing row.
    pub fn score_memory(
        &self,
        document: DocumentId,
        render: &str,
        kinds: &[&str],
    ) -> Result<Value> {
        let conn = self.db()?;
        db::document(&conn, document)?;
        let mut result = json!({});
        let mut stmt = conn
            .prepare("SELECT body FROM score_memory WHERE document_id=?1 AND scope=?2 AND kind=?3")
            .map_err(storage_error)?;
        for kind in kinds {
            let body: Option<String> = stmt
                .query_row(
                    params![document.to_string(), scope(render, kind), kind],
                    |row| row.get(0),
                )
                .optional()
                .map_err(storage_error)?;
            if let Some(body) = body {
                result[*kind] = db::decode(body)?;
            }
        }
        Ok(result)
    }

    /// Update independent categories together, without changing source, head, or revision history.
    /// Seeding never overwrites local records, including cleared fields and retried imports.
    pub fn save_score_memory(
        &self,
        document: DocumentId,
        render: &str,
        fields: &Value,
        seed: bool,
    ) -> Result<()> {
        let mut conn = self.db()?;
        let tx = conn.transaction().map_err(storage_error)?;
        db::document(&tx, document)?;
        for (kind, body) in fields
            .as_object()
            .ok_or_else(|| AppError::invalid("expected score memory object"))?
        {
            insert(&tx, document, render, kind, body, seed)?;
        }
        tx.commit().map_err(storage_error)
    }

    /// Resolve the render inside the write transaction so a delayed save follows archived ink.
    pub fn drawing_for_render(
        &self,
        document: DocumentId,
        key: &ContentHash,
        change: Option<Drawing>,
    ) -> Result<Drawing> {
        let mut conn = self.db()?;
        let tx = conn.transaction().map_err(storage_error)?;
        db::document(&tx, document)?;
        let active: Option<String> = tx
            .query_row(
                "SELECT body FROM score_memory WHERE document_id=?1 AND scope='' AND kind='active'",
                [document.to_string()],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        if active.as_deref() == Some(&db::encode(key)?) {
            let drawing = match change {
                Some(drawing) => super::drawing::save_live(&tx, document, drawing)?,
                None => super::drawing::read_live(&tx, document)?,
            };
            tx.commit().map_err(storage_error)?;
            return Ok(drawing);
        }
        let body: Option<String> = tx.query_row(
            "SELECT body FROM score_memory WHERE document_id=?1 AND scope=?2 AND kind='drawing'",
            params![document.to_string(), key.as_str()], |r| r.get(0),
        ).optional().map_err(storage_error)?;
        let current: Drawing = body.map(db::decode).transpose()?.unwrap_or(Drawing {
            revision: 0,
            strokes: vec![],
        });
        let Some(mut drawing) = change else {
            return Ok(current);
        };
        super::drawing::validate(&drawing)?;
        if drawing.revision != current.revision {
            return Err(conflict("drawing has changed; reload before saving"));
        }
        drawing.revision = current
            .revision
            .checked_add(1)
            .ok_or_else(|| conflict("drawing revision overflow"))?;
        insert(
            &tx,
            document,
            key.as_str(),
            "drawing",
            &json!(&drawing),
            false,
        )?;
        tx.commit().map_err(storage_error)?;
        Ok(drawing)
    }

    /// Preserve an inactive render's drawing and switch the live drawing atomically.
    /// A concurrent stroke invalidates the candidate so it cannot be silently dropped.
    pub fn activate_score_memory(
        &self,
        document: DocumentId,
        previous: Option<&str>,
        render: &str,
        expected: u64,
        mut drawing: Drawing,
        fields: &Value,
    ) -> Result<bool> {
        super::drawing::validate(&drawing)?;
        let mut conn = self.db()?;
        let tx = conn.transaction().map_err(storage_error)?;
        db::document(&tx, document)?;
        let active: Option<String> = tx
            .query_row(
                "SELECT body FROM score_memory WHERE document_id=?1 AND scope='' AND kind='active'",
                [document.to_string()],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        let active: Option<String> = active.map(db::decode).transpose()?;
        if active.as_deref() != previous {
            return Ok(false);
        }
        let old = super::drawing::read_live(&tx, document)?;
        if old.revision != expected {
            return Ok(false);
        }
        if let Some(prior) = previous.filter(|p| *p != render) {
            insert(&tx, document, prior, "drawing", &json!(old), false)?;
        }
        if drawing.strokes != old.strokes {
            drawing.revision = expected
                .checked_add(1)
                .ok_or_else(|| conflict("drawing revision overflow"))?;
            tx.execute(
                "INSERT INTO drawings VALUES (?1,?2,?3) ON CONFLICT(document_id) DO UPDATE SET revision=excluded.revision,body=excluded.body",
                params![document.to_string(), i64::try_from(drawing.revision).map_err(storage_error)?, db::encode(&drawing)?],
            ).map_err(storage_error)?;
        }
        insert(&tx, document, render, "active", &json!(render), false)?;
        for (kind, body) in fields
            .as_object()
            .ok_or_else(|| AppError::invalid("expected score memory object"))?
        {
            insert(&tx, document, render, kind, body, true)?;
        }
        tx.commit().map_err(storage_error)?;
        Ok(true)
    }
}
