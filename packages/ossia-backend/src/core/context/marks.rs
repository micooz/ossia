use super::*;

impl Runtime {
    /// Synchronize only persistent marks. Keep the Agent's temporary targets
    /// and resolved source spans local to the runtime.
    pub(crate) fn sync_marks(
        &self,
        document: DocumentId,
        key: ContentHash,
        client: uuid::Uuid,
        change: Option<MarkWrite>,
    ) -> Result<MarkSnapshot> {
        let _guard = self.selection_writer.lock().map_err(storage)?;
        let doc = self.observe(document)?;
        let manifest = doc
            .last_successful_render
            .as_ref()
            .filter(|m| {
                m.source_hash == doc.source_hash && ossia_library::render_key(document, m) == key
            })
            .ok_or_else(|| AppError::new(ErrorCode::Conflict, "score version changed"))?;
        self.activate_memory(&doc)?;
        let current = self.library.sync_marks(document, &key, client, None)?;
        let Some(mut change) = change
            .filter(|c| c.expected == current.revision && Some(c.operation) != current.receipt)
        else {
            return Ok(current);
        };
        let operation = change.operation;
        let annotations = &mut change.marks.annotations;
        let drawing_changed = current.marks.strokes != change.marks.strokes;
        let valid_page = |page: u32| page > 0 && page as usize <= manifest.pages.len();
        if annotations.len() > 2048
            || annotations.iter().any(|a| {
                a.text.len() > 65536
                    || a.targets.len() > 4096
                    || a.boxes.iter().any(|b| !valid_page(b.page))
            })
            || serde_json::to_vec(&annotations).map_err(storage)?.len() > 1024 * 1024
            || change.marks.strokes.iter().any(|s| !valid_page(s.page))
        {
            return Err(invalid("marks exceed score limits"));
        }
        validate_annotations(annotations)?;
        let updated = if *annotations != current.marks.annotations {
            let snapshot = self.library.source_snapshot(document)?;
            if snapshot.source_hash() != &doc.source_hash {
                return Err(stale());
            }
            let mut selection = self
                .state()
                .selections
                .get(&document)
                .filter(|s| s.selection.source_hash == doc.source_hash)
                .map(|s| s.selection.clone())
                .unwrap_or_else(|| Selection {
                    document_id: document,
                    source_hash: doc.source_hash.clone(),
                    targets: vec![],
                    annotations: vec![],
                });
            selection.annotations = annotations.clone();
            let (targets, regions, annotation_regions) =
                self.resolve_selection(&snapshot, &selection)?;
            selection.targets = targets;
            Some(SelectionState {
                selection,
                regions,
                annotation_regions,
            })
        } else {
            None
        };
        let result = self
            .library
            .sync_marks(document, &key, client, Some(change))?;
        if result.receipt != Some(operation) {
            return Ok(result);
        }
        if let Some(selected) = updated {
            let mut state = self.state();
            let count = selected.regions.len();
            let notes = selected.selection.annotations.len();
            if count == 0 && notes == 0 {
                state.selections.remove(&document);
            } else {
                state.selections.insert(document, selected);
            }
            self.emit_locked(
                &mut state,
                "selection-changed",
                Some(document),
                Some(doc.source_hash),
                selection_payload(&doc.title, count, notes, None, None),
            );
        }
        if drawing_changed {
            self.emit(
                "drawing-changed",
                Some(document),
                None,
                json!({"renderKey": key, "revision":self.library.drawing(document)?.revision}),
            );
        }
        Ok(result)
    }
}
