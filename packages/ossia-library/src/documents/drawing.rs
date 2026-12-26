use crate::*;

#[cfg(test)]
#[path = "../../tests/documents/drawing.rs"]
mod tests;

impl Library {
    pub(crate) fn drawing_for_output(
        &self,
        engine: &dyn EngineBackend,
        request: &OutputArgs,
    ) -> Result<Option<Drawing>> {
        if request.include_drawing != Some(true) {
            return Ok(None);
        }
        if !matches!(
            request.format,
            OutputFormat::Pdf | OutputFormat::Png | OutputFormat::Svg
        ) {
            return Err(AppError::invalid(
                "includeDrawing supports only PDF, PNG and SVG",
            ));
        }
        let snapshot = match request.source {
            OutputSource::Version { version_id } => self.version_snapshot(version_id)?,
            OutputSource::Job { job_id } => self.job_snapshot(job_id)?.ok_or_else(not_found)?,
        };
        self.drawing_for_snapshot(engine, &snapshot).map(Some)
    }

    /// Only export ink attached to the requested score source and engraving.
    /// Libraries without a recorded render keep their original shared drawing.
    pub fn drawing_for_snapshot(
        &self,
        engine: &dyn EngineBackend,
        snapshot: &SourceSnapshot,
    ) -> Result<Drawing> {
        let id = snapshot.document_id();
        let active = self.score_memory(id, "", &["active"])?;
        let key = artifacts::render_identity(
            id,
            snapshot.source_hash(),
            engine.build_id(),
            &ossia_engine::render_options_hash(true),
        );
        if active["active"]
            .as_str()
            .is_none_or(|value| value == key.as_str())
        {
            return self.drawing(id);
        }
        self.drawing_for_render(id, &key, None)
    }

    /// Read the shared freehand drawing for an active document.
    pub fn drawing(&self, document: DocumentId) -> Result<Drawing> {
        let conn = self.db()?;
        db::document(&conn, document)?;
        read_live(&conn, document)
    }

    /// Atomically replace a drawing if its expected revision is current.
    pub fn save_drawing(&self, document: DocumentId, drawing: Drawing) -> Result<Drawing> {
        let mut conn = self.db()?;
        let tx = conn.transaction().map_err(storage_error)?;
        db::document(&tx, document)?;
        let drawing = save_live(&tx, document, drawing)?;
        tx.commit().map_err(storage_error)?;
        Ok(drawing)
    }
}

pub(super) fn read_live(conn: &Connection, document: DocumentId) -> Result<Drawing> {
    let body: Option<String> = conn
        .query_row(
            "SELECT body FROM drawings WHERE document_id=?1",
            [document.to_string()],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage_error)?;
    body.map(db::decode).transpose().map(|drawing| {
        drawing.unwrap_or(Drawing {
            revision: 0,
            strokes: Vec::new(),
        })
    })
}

pub(super) fn save_live(
    tx: &Connection,
    document: DocumentId,
    mut drawing: Drawing,
) -> Result<Drawing> {
    validate(&drawing)?;
    let revision: Option<i64> = tx
        .query_row(
            "SELECT revision FROM drawings WHERE document_id=?1",
            [document.to_string()],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage_error)?;
    if u64::try_from(revision.unwrap_or(0)).map_err(storage_error)? != drawing.revision {
        return Err(conflict("drawing has changed; reload before saving"));
    }
    drawing.revision = drawing
        .revision
        .checked_add(1)
        .filter(|revision| *revision <= i64::MAX as u64)
        .ok_or_else(|| conflict("drawing revision overflow"))?;
    tx.execute(
            "INSERT INTO drawings(document_id,revision,body) VALUES (?1,?2,?3) ON CONFLICT(document_id) DO UPDATE SET revision=excluded.revision,body=excluded.body",
            params![document.to_string(), drawing.revision as i64, db::encode(&drawing)?],
        ).map_err(storage_error)?;
    Ok(drawing)
}

pub(crate) fn validate(drawing: &Drawing) -> Result<()> {
    if drawing.strokes.len() > 100_000
        || drawing.strokes.iter().any(|stroke| {
            stroke.page == 0
                || !stroke.width.is_finite()
                || stroke.width <= 0.0
                || stroke.width > 1.0
                || stroke.points.is_empty()
                || stroke.points.len() > 100_000
                || stroke.points.iter().any(|point| {
                    !point.x.is_finite()
                        || !point.y.is_finite()
                        || !(0.0..=1.0).contains(&point.x)
                        || !(0.0..=1.0).contains(&point.y)
                })
        })
    {
        return Err(AppError::invalid("invalid drawing"));
    }
    Ok(())
}
