use crate::*;
use serde_json::{Value, json};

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

/// Bind workspace edits to the head only while its source matches this render.
fn matching_head(tx: &Connection, document: DocumentId, render: &str) -> Result<Option<String>> {
    let head = tx.query_row(
        "SELECT v.version_id,v.source_hash,m.body,CASE WHEN m.body IS NULL THEN d.last_render END
         FROM documents d JOIN versions v ON v.version_id=d.head_version_id
         LEFT JOIN score_memory m ON m.document_id=d.document_id
              AND m.scope='package:' || v.source_hash AND m.kind='lastRender'
         WHERE d.document_id=?1",
        [document.to_string()],
        |row| Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, Option<String>>(3)?,
        )),
    ).optional().map_err(storage_error)?;
    let Some((version, source, key, legacy)) = head else {
        return Ok(None);
    };
    let scope = format!("package:{source}");
    if render == scope || key.as_deref() == Some(&db::encode(&render)?) {
        return Ok(Some(version));
    }
    // A library opened after an upgrade may still be using a cached render
    // from before source-to-render mappings were recorded.
    if let Some(body) = legacy {
        let manifest: RenderManifest = db::decode(body)?;
        if manifest.source_hash.as_str() == source
            && render_key(document, &manifest).as_str() == render
        {
            insert(tx, document, &scope, "lastRender", &json!(render), true)?;
            return Ok(Some(version));
        }
    }
    Ok(None)
}

fn version_drawing(tx: &Connection, document: DocumentId, scope: &str) -> Result<Option<Drawing>> {
    tx.query_row(
        "SELECT body FROM score_memory WHERE document_id=?1 AND scope=?2 AND kind='drawing'",
        params![document.to_string(), scope],
        |row| row.get(0),
    )
    .optional()
    .map_err(storage_error)?
    .map(db::decode)
    .transpose()
}

fn inactive_drawing(
    tx: &Connection,
    document: DocumentId,
    key: &ContentHash,
    owner: Option<&str>,
) -> Result<Drawing> {
    let body: Option<String> = tx
        .query_row(
            "SELECT body FROM score_memory WHERE document_id=?1 AND kind='drawing'
         AND (scope=?2 OR scope=?2 || ':' || ?3) ORDER BY scope=?2 LIMIT 1",
            params![document.to_string(), key.as_str(), owner],
            |r| r.get(0),
        )
        .optional()
        .map_err(storage_error)?;
    Ok(body.map(db::decode).transpose()?.unwrap_or(Drawing {
        revision: 0,
        strokes: vec![],
    }))
}

fn read_version_drawing(
    tx: &Connection,
    document: DocumentId,
    key: &ContentHash,
    scope: &str,
) -> Result<Drawing> {
    if let Some(ink) = version_drawing(tx, document, scope)? {
        return Ok(ink);
    }
    let active: Option<String> = tx
        .query_row(
            "SELECT body FROM score_memory WHERE document_id=?1 AND scope='' AND kind='active'",
            [document.to_string()],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage_error)?;
    if active.as_deref() == Some(&db::encode(key)?) {
        return super::drawing::read_live(tx, document);
    }
    let owner = drawing_owner(tx, document, key.as_str())?;
    inactive_drawing(tx, document, key, owner.as_deref())
}

/// An in-flight save can arrive after the document advances to a new head.
fn drawing_owner(tx: &Connection, document: DocumentId, render: &str) -> Result<Option<String>> {
    tx.query_row(
        "SELECT v.version_id FROM score_memory m JOIN versions v
             ON v.document_id=m.document_id AND v.version_id=json_extract(m.body,'$')
             WHERE m.document_id=?1 AND m.scope=?2 AND m.kind='drawingVersion'",
        params![document.to_string(), render],
        |row| row.get(0),
    )
    .optional()
    .map_err(storage_error)
}

/// Older versions without their own record read the shared marks. Freeze that
/// value (including an empty drawing or annotation list) before replacing it.
fn save_marks(
    tx: &Connection,
    document: DocumentId,
    render: &str,
    owner: Option<&str>,
    kind: &str,
    previous: Option<&str>,
    body: &str,
) -> Result<()> {
    tx.execute(
        r#"INSERT INTO score_memory(document_id,scope,kind,revision,body)
         SELECT v.document_id, ?2 || ':' || v.version_id, ?3, 1,
             COALESCE(?4,(SELECT body FROM drawings WHERE document_id=?1),'{"revision":0,"strokes":[]}')
         FROM versions v LEFT JOIN score_memory m ON m.document_id=v.document_id
              AND m.scope='package:' || v.source_hash AND m.kind='lastRender'
         WHERE v.document_id=?1 AND v.version_id IS NOT ?5
              AND (?2='package:' || v.source_hash OR m.body=?6)
              AND NOT EXISTS (SELECT 1 FROM score_memory s WHERE s.document_id=?1
                  AND s.scope=?2 || ':' || v.version_id AND s.kind=?3)"#,
        params![document.to_string(), render, kind, previous, owner, db::encode(&render)?],
    ).map_err(storage_error)?;
    if let Some(version) = owner {
        tx.execute(
            "INSERT INTO score_memory VALUES (?1,?2,?3,1,?4)
             ON CONFLICT(document_id,scope,kind) DO UPDATE SET revision=revision+1,
                  body=excluded.body WHERE body!=excluded.body",
            params![
                document.to_string(),
                format!("{render}:{version}"),
                kind,
                body
            ],
        )
        .map_err(storage_error)?;
    }
    Ok(())
}

pub(super) fn save_live_marks(
    tx: &Connection,
    document: DocumentId,
    render: &str,
    body: &str,
) -> Result<()> {
    // The head may have advanced before the next render becomes active.
    // Only rebind on a match, including when a draft becomes a saved version.
    let mut owner = matching_head(tx, document, render)?;
    if owner.is_some() {
        insert(tx, document, render, "drawingVersion", &json!(owner), false)?;
    } else {
        owner = drawing_owner(tx, document, render)?;
    }
    // The live row still holds the old drawing until this transaction replaces it.
    save_marks(
        tx,
        document,
        render,
        owner.as_deref(),
        "drawing",
        None,
        body,
    )
}

mod sync;

fn save_annotations(
    tx: &Connection,
    document: DocumentId,
    render: &str,
    body: &Value,
) -> Result<()> {
    let previous: Option<String> = tx.query_row(
        "SELECT body FROM score_memory WHERE document_id=?1 AND scope=?2 AND kind='annotations'",
        params![document.to_string(), render], |row| row.get(0),
    ).optional().map_err(storage_error)?;
    let owner = matching_head(tx, document, render)?;
    save_marks(
        tx,
        document,
        render,
        owner.as_deref(),
        "annotations",
        Some(previous.as_deref().unwrap_or("[]")),
        &db::encode(body)?,
    )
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
            if !seed && kind == "annotations" {
                save_annotations(&tx, document, render, body)?;
            }
            insert(&tx, document, render, kind, body, seed)?;
        }
        tx.commit().map_err(storage_error)
    }

    /// A version can retain its own ink even when two revisions have identical source.
    /// Older libraries shared the render's ink across those revisions.
    pub fn drawing_for_version(
        &self,
        document: DocumentId,
        key: &ContentHash,
        version: VersionId,
        change: Option<Drawing>,
    ) -> Result<Drawing> {
        let version = self.get_version(document, version)?;
        let (owner, manifest) = self.render(key)?;
        if owner != document || manifest.source_hash != version.source_hash {
            return Err(conflict("version does not match render"));
        }
        let scope = format!("{key}:{}", version.version_id);
        let mut conn = self.db()?;
        let tx = conn.transaction().map_err(storage_error)?;
        let current = read_version_drawing(&tx, document, key, &scope)?;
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
        insert(&tx, document, &scope, "drawing", &json!(&drawing), false)?;
        tx.commit().map_err(storage_error)?;
        Ok(drawing)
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
                Some(drawing) => super::drawing::save_live(&tx, document, key.as_str(), drawing)?,
                None => super::drawing::read_live(&tx, document)?,
            };
            tx.commit().map_err(storage_error)?;
            return Ok(drawing);
        }
        let owner = drawing_owner(&tx, document, key.as_str())?;
        let current = inactive_drawing(&tx, document, key, owner.as_deref())?;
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
        save_marks(
            &tx,
            document,
            key.as_str(),
            owner.as_deref(),
            "drawing",
            Some(&db::encode(&current)?),
            &db::encode(&drawing)?,
        )?;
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
        if drawing.strokes != old.strokes || drawing.revision > expected {
            drawing.revision = expected
                .checked_add(1)
                .ok_or_else(|| conflict("drawing revision overflow"))?
                .max(drawing.revision);
            tx.execute(
                "INSERT INTO drawings VALUES (?1,?2,?3) ON CONFLICT(document_id) DO UPDATE SET revision=excluded.revision,body=excluded.body",
                params![document.to_string(), i64::try_from(drawing.revision).map_err(storage_error)?, db::encode(&drawing)?],
            ).map_err(storage_error)?;
        } else {
            drawing.revision = expected;
        }
        let owner = matching_head(&tx, document, render)?;
        insert(
            &tx,
            document,
            render,
            "drawingVersion",
            &json!(owner),
            false,
        )?;
        // Reactivation can advance the live revision without a stroke edit.
        // Keep matching version ink in sync, leaving independent edits intact.
        if let Some(owner) = owner {
            let scope = format!("{render}:{owner}");
            if let Some(ink) = version_drawing(&tx, document, &scope)?
                && ink.revision < drawing.revision
                && ink.strokes == drawing.strokes
            {
                insert(&tx, document, &scope, "drawing", &json!(drawing), false)?;
            }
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
