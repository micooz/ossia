use super::*;

impl Runtime {
    fn persist_annotations(
        &self,
        document: &DocumentState,
        annotations: &[SelectionAnnotation],
    ) -> Result<()> {
        self.library.save_score_memory(
            document.document_id,
            &annotation_scope(document),
            &json!({"annotations":annotations}),
            false,
        )
    }

    pub(super) fn resolve_selection(
        &self,
        snapshot: &SourceSnapshot,
        selection: &Selection,
    ) -> Result<(
        Vec<SelectionTarget>,
        Vec<SelectionRegion>,
        Vec<SelectionRegion>,
    )> {
        let index = self.score_index(snapshot);
        let identity = ossia_score::music_identity_with_index(&index, snapshot.source());
        let has_element = selection
            .targets
            .iter()
            .chain(
                selection
                    .annotations
                    .iter()
                    .flat_map(|annotation| &annotation.targets),
            )
            .any(|target| matches!(target, SelectionTarget::Element { .. }));
        let geometry = if has_element || !identity.reliable {
            let manifest = self
                .library
                .get_document(selection.document_id)?
                .last_successful_render
                .filter(|r| r.source_hash == selection.source_hash)
                .ok_or_else(|| AppError::unsupported("selection requires a current render"))?;
            Some(self.score_geometry(snapshot, &manifest)?)
        } else {
            None
        };
        let (targets, regions) =
            build_regions(&index, &identity, geometry.as_deref(), &selection.targets)?;
        let mut annotation_regions = Vec::new();
        for annotation in &selection.annotations {
            for region in annotation_regions_for_targets(
                &index,
                &identity,
                geometry.as_deref(),
                &annotation.targets,
            )? {
                if !annotation_regions
                    .iter()
                    .any(|existing: &SelectionRegion| existing.target == region.target)
                {
                    annotation_regions.push(region);
                }
            }
        }
        Ok((targets, regions, annotation_regions))
    }

    pub fn selection(&self, selection: Selection) -> Result<DocumentContext> {
        self.selection_with_client(selection, None, None)
    }

    pub(crate) fn selection_with_client(
        &self,
        mut selection: Selection,
        client_id: Option<String>,
        previous: Option<Vec<SelectionAnnotation>>,
    ) -> Result<DocumentContext> {
        let _guard = self.selection_writer.lock().map_err(storage)?;
        let document = self.library.get_document(selection.document_id)?;
        if let Some(previous) = previous {
            // A stale click must preserve annotations added by another client.
            let current = self
                .context(selection.document_id)?
                .selection
                .map(|s| s.annotations)
                .unwrap_or_default();
            if previous != current {
                let changed =
                    |a: &SelectionAnnotation| previous.iter().find(|p| p.id == a.id) != Some(a);
                let removed =
                    |a: &SelectionAnnotation| !selection.annotations.iter().any(|n| n.id == a.id);
                let mut merged = current.clone();
                for old in &previous {
                    let next = selection.annotations.iter().find(|n| n.id == old.id);
                    let now = current.iter().find(|a| a.id == old.id);
                    if next != Some(old) && now != Some(old) && next != now {
                        return Err(stale());
                    }
                }
                merged.retain(|a| !previous.contains(a) || !removed(a));
                for item in selection.annotations.iter().filter(|a| changed(a)) {
                    if let Some(existing) = merged.iter_mut().find(|a| a.id == item.id) {
                        if !previous.iter().any(|p| p.id == item.id) && existing != item {
                            return Err(stale());
                        }
                        *existing = item.clone();
                    } else {
                        merged.push(item.clone());
                    }
                }
                selection.annotations = merged;
            }
        }
        let snapshot = self.library.source_snapshot(selection.document_id)?;
        if snapshot.source_hash() != &selection.source_hash {
            return Err(stale());
        }
        validate_annotations(&mut selection.annotations)?;
        if selection.targets.is_empty() && selection.annotations.is_empty() {
            self.persist_annotations(&document, &[])?;
            let mut state = self.state();
            state.selections.remove(&selection.document_id);
            self.emit_locked(
                &mut state,
                "selection-changed",
                Some(selection.document_id),
                Some(selection.source_hash.clone()),
                selection_payload(&document.title, 0, 0, client_id.as_deref(), None),
            );
            drop(state);
            return self.context(selection.document_id);
        }
        let (targets, regions, annotation_regions) =
            self.resolve_selection(&snapshot, &selection)?;
        self.persist_annotations(&document, &selection.annotations)?;
        selection.targets = targets;
        {
            let target_count = regions.len();
            let annotation_count = selection.annotations.len();
            let mut state = self.state();
            state.selections.insert(
                selection.document_id,
                SelectionState {
                    selection: selection.clone(),
                    regions,
                    annotation_regions,
                },
            );
            state
                .observed
                .insert(selection.document_id, selection.source_hash.clone());
            self.emit_locked(
                &mut state,
                "selection-changed",
                Some(selection.document_id),
                Some(selection.source_hash.clone()),
                selection_payload(
                    &document.title,
                    target_count,
                    annotation_count,
                    client_id.as_deref(),
                    None,
                ),
            );
        }
        let context = self.context(selection.document_id)?;
        if context
            .selection
            .as_ref()
            .is_none_or(|selected| selected.source_hash != selection.source_hash)
        {
            return Err(stale());
        }
        Ok(context)
    }

    pub fn clear_selection(&self, document_id: DocumentId) -> Result<DocumentContext> {
        let _guard = self.selection_writer.lock().map_err(storage)?;
        let document = self.library.get_document(document_id)?;
        self.persist_annotations(&document, &[])?;
        let mut state = self.state();
        state.selections.remove(&document_id);
        self.emit_locked(
            &mut state,
            "selection-changed",
            Some(document_id),
            None,
            selection_payload(&document.title, 0, 0, None, None),
        );
        drop(state);
        self.context(document_id)
    }
}

pub(in crate::core) fn validate_annotations(
    annotations: &mut Vec<SelectionAnnotation>,
) -> Result<()> {
    let mut normalized = Vec::with_capacity(annotations.len());
    let mut ids = Vec::new();
    for annotation in std::mem::take(annotations) {
        let id = annotation.id.trim();
        if id.is_empty() {
            return Err(invalid("annotation id must not be empty"));
        }
        if ids.iter().any(|existing| existing == id) {
            return Err(invalid("annotation ids must be unique"));
        }
        ids.push(id.to_owned());
        let text = annotation.text.trim();
        if text.is_empty() {
            return Err(invalid("annotation text must not be empty"));
        }
        let mut targets = Vec::new();
        for target in annotation.targets {
            if targets.iter().any(|existing| existing == &target) {
                continue;
            }
            targets.push(target);
        }
        if targets.is_empty() {
            return Err(invalid("annotation requires at least one target"));
        }
        let mut boxes = Vec::with_capacity(annotation.boxes.len());
        for box_region in annotation.boxes {
            let bounds = &box_region.bounds;
            if box_region.page == 0 {
                return Err(invalid("annotation box page must be positive"));
            }
            if !bounds.x0.is_finite()
                || !bounds.y0.is_finite()
                || !bounds.x1.is_finite()
                || !bounds.y1.is_finite()
                || bounds.x0 >= bounds.x1
                || bounds.y0 >= bounds.y1
            {
                return Err(invalid(
                    "annotation box bounds must be finite and non-empty",
                ));
            }
            boxes.push(box_region);
        }
        if !boxes.is_empty() && !boxes.iter().any(|box_region| box_region.pin) {
            boxes[0].pin = true;
        }
        normalized.push(SelectionAnnotation {
            id: id.to_owned(),
            text: text.to_owned(),
            targets,
            boxes,
        });
    }
    *annotations = normalized;
    Ok(())
}
