use super::*;
use uuid::Uuid;

impl Library {
    /// Read or conditionally replace both mark collections in one transaction.
    /// A stale write returns the latest state so clients can rebase. Receipts
    /// survive process restarts and subsequent edits by other devices.
    pub fn sync_marks(
        &self,
        document: DocumentId,
        key: &ContentHash,
        client: Uuid,
        change: Option<MarkWrite>,
    ) -> Result<MarkSnapshot> {
        let mut conn = self.db()?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(storage_error)?;
        let doc = db::document(&tx, document)?;
        self.no_intent(&tx, document)?;
        let source = self.snapshot(&doc)?;
        let manifest = super::super::document::current_render(&tx, document, source.source_hash())?
            .ok_or_else(|| conflict("no current render"))?;
        let active: Option<String> = tx
            .query_row(
                "SELECT body FROM score_memory WHERE document_id=?1 AND scope='' AND kind='active'",
                [document.to_string()],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        if render_key(document, &manifest) != *key
            || active.as_deref() != Some(&db::encode(key)?)
            || source.source_hash() != &manifest.source_hash
        {
            return Err(conflict("score version changed"));
        }

        let receipt_key = format!("markReceipt:{client}");
        let read = || -> Result<(MarkSnapshot, u64)> {
            let record = |kind: &str| {
                tx.query_row(
                    "SELECT revision,body FROM score_memory
                     WHERE document_id=?1 AND scope=?2 AND kind=?3",
                    params![document.to_string(), key.as_str(), kind],
                    |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()
                .map_err(storage_error)
            };
            let (revision, annotations) = record("annotations")?.unwrap_or((0, "[]".into()));
            let receipt = record(&receipt_key)?
                .map(|(_, body)| db::decode(body))
                .transpose()?;
            let drawing = super::super::drawing::read_live(&tx, document)?;
            let token = db::encode(&(key, doc.head, revision, drawing.revision))?;
            Ok((
                MarkSnapshot {
                    render_key: key.clone(),
                    head_version_id: doc.head,
                    revision: ContentHash::of(token.as_bytes()),
                    receipt,
                    marks: ScoreMarks {
                        annotations: db::decode(annotations)?,
                        strokes: drawing.strokes,
                    },
                },
                drawing.revision,
            ))
        };
        let (current, revision) = read()?;
        let Some(change) = change
            .filter(|c| current.revision == c.expected && current.receipt != Some(c.operation))
        else {
            return Ok(current);
        };
        if current.marks.annotations != change.marks.annotations {
            let body = json!(change.marks.annotations);
            save_annotations(&tx, document, key.as_str(), &body)?;
            insert(&tx, document, key.as_str(), "annotations", &body, false)?;
        }
        if current.marks.strokes != change.marks.strokes {
            super::super::drawing::save_live(
                &tx,
                document,
                key.as_str(),
                Drawing {
                    revision,
                    strokes: change.marks.strokes,
                },
            )?;
        }
        insert(
            &tx,
            document,
            key.as_str(),
            &receipt_key,
            &json!(change.operation),
            false,
        )?;
        let result = read()?.0;
        tx.commit().map_err(storage_error)?;
        Ok(result)
    }
}
