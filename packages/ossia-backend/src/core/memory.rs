//! Score-specific memories. Only the four browser preferences are writable over
//! the memory endpoint. Selections and drawings retain their own mutation paths.
use super::*;
use ossia_score::{geometry_fingerprint, matching_measures, rebind_annotation, rebind_loop};

const PREFERENCES: &[&str] = &["tempo", "minimap", "view", "loop"];
const RENDER_FIELDS: &[&str] = &["view", "loop", "annotations"];

fn valid_preference(kind: &str, value: &Value) -> bool {
    let number = |v: &Value, low, high| v.as_f64().is_some_and(|n| (low..=high).contains(&n));
    match kind {
        "tempo" => {
            number(&value["rate"], 0.25, 2.0)
                && [
                    "volume",
                    "scoreVolume",
                    "volumeBeforeMute",
                    "scoreVolumeBeforeMute",
                ]
                .iter()
                .all(|field| value.get(field).is_none_or(|v| number(v, 0.0, 100.0)))
                && value["bpm"].as_u64().is_none_or(|v| v > 0 && v <= 10000)
                && (value["bpm"].is_null() || value["bpm"].is_u64())
                && value["accents"].as_array().is_some_and(|a| {
                    a.len() <= 255 && a.iter().all(|v| v.as_u64().is_some_and(|n| n < 255))
                })
        }
        "minimap" => value.is_boolean(),
        "view" => {
            matches!(value["layout"].as_str(), Some("horizontal" | "vertical"))
                && (value["zoom"].is_null() || number(&value["zoom"], 0.0, 100000.0))
                && ["x", "y"].iter().all(|k| number(&value[k], -1e10, 1e10))
        }
        "loop" => {
            value.is_null()
                || (value["active"].is_boolean()
                    && value["sourceHash"]
                        .as_str()
                        .is_some_and(|hash| ContentHash::try_from(hash.to_string()).is_ok())
                    && ["first", "last"]
                        .iter()
                        .all(|k| serde_json::from_value::<[u32; 3]>(value[k].clone()).is_ok())
                    && ["staffIndex", "staffEnd"]
                        .iter()
                        .all(|k| value[k].is_null() || value[k].is_u64()))
        }
        _ => false,
    }
}

fn read_annotations(value: &Value) -> Result<Vec<SelectionAnnotation>> {
    if value.is_null() {
        return Ok(Vec::new());
    }
    let mut items: Vec<SelectionAnnotation> =
        serde_json::from_value(value.clone()).map_err(|_| invalid("invalid annotations"))?;
    if items.len() > 2048
        || items
            .iter()
            .any(|a| a.targets.len() > 4096 || a.text.len() > 65536)
    {
        return Err(invalid("annotations exceed limits"));
    }
    context::validate_annotations(&mut items)?;
    Ok(items)
}

impl Runtime {
    pub(crate) fn validate_import_memory(snapshot: &Value) -> Result<()> {
        let fields = snapshot
            .as_object()
            .ok_or_else(|| invalid("expected score memory"))?;
        for (kind, value) in fields {
            match kind.as_str() {
                "geometryHash" | "sourceHash" => {
                    serde_json::from_value::<ContentHash>(value.clone())
                        .map_err(|_| invalid("invalid score fingerprint"))?;
                }
                "drawing" => {
                    let drawing: Drawing = serde_json::from_value(value.clone())
                        .map_err(|_| invalid("invalid drawing data"))?;
                    Library::validate_memory_drawing(&drawing)?;
                }
                "annotations" => {
                    read_annotations(value)?;
                }
                _ if valid_preference(kind, value) => {}
                _ => return Err(invalid("invalid score memory field")),
            }
        }
        Ok(())
    }

    /// Store the original snapshot exactly once, even if only some items can be rebound.
    pub(crate) fn import_score_memory(&self, document: DocumentId, snapshot: Value) -> Result<()> {
        Self::validate_import_memory(&snapshot)?;
        if snapshot.as_object().is_some_and(|m| m.is_empty())
            || self
                .library
                .score_memory(document, "", &["original"])?
                .get("original")
                .is_some()
        {
            return Ok(());
        }
        let doc = self.library.get_document(document)?;
        let Some(manifest) = doc
            .last_successful_render
            .as_ref()
            .filter(|m| m.source_hash == doc.source_hash)
        else {
            self.library
                .save_score_memory(document, "", &json!({"original":snapshot}), true)?;
            return Ok(());
        };
        let key = ossia_library::render_key(document, manifest);
        let geometry = self.geometry(&key)?;
        let same_source = snapshot["sourceHash"].as_str() == Some(manifest.source_hash.as_str());
        let compatible = same_source
            && snapshot["geometryHash"].as_str()
                == Some(geometry_fingerprint(&geometry.pages).as_str());
        let mut fields = json!({});
        for kind in PREFERENCES {
            if let Some(v) = snapshot.get(kind) {
                fields[kind] = v.clone();
            }
        }
        if !compatible {
            reset_position(&mut fields);
        }
        if !same_source {
            fields["loop"] = Value::Null;
        }
        let mut annotations = read_annotations(&snapshot["annotations"])?;
        if !same_source {
            annotations.clear();
        }
        if !compatible {
            for item in &mut annotations {
                item.boxes.clear();
            }
        }
        fields["annotations"] = json!(annotations);
        let mut current = self.library.drawing(document)?;
        if compatible && current.revision == 0 && snapshot.get("drawing").is_some() {
            let drawing: Drawing =
                serde_json::from_value(snapshot["drawing"].clone()).map_err(storage)?;
            current.strokes = drawing
                .strokes
                .into_iter()
                .filter(|stroke| geometry.pages.iter().any(|p| p.page == stroke.page))
                .collect();
        }
        fields["original"] = snapshot;
        let active = self.library.score_memory(document, "", &["active"])?;
        if !self.library.activate_score_memory(
            document,
            active["active"].as_str(),
            key.as_str(),
            current.revision,
            current,
            &fields,
        )? {
            return Err(AppError::new(
                ErrorCode::Conflict,
                "score changed while restoring website memory",
            ));
        }
        Ok(())
    }

    fn memory_scope(&self, document: DocumentId, key: &ContentHash, query: &str) -> Result<String> {
        self.verify_memory_render(document, key)?;
        if query.is_empty() {
            return Ok(key.to_string());
        }
        let version: VersionId = query
            .strip_prefix("version=")
            .ok_or_else(|| invalid("invalid memory version"))?
            .parse()
            .map_err(|_| invalid("invalid memory version"))?;
        let version = self.library.get_version(document, version)?;
        if self.library.render(key)?.1.source_hash != version.source_hash {
            return Err(stale());
        }
        Ok(format!("{key}:{}", version.version_id))
    }

    pub(crate) fn read_score_memory(
        &self,
        document: DocumentId,
        key: &ContentHash,
        query: &str,
    ) -> Result<Value> {
        let scope = self.memory_scope(document, key, query)?;
        let mut fields = self.library.score_memory(document, &scope, PREFERENCES)?;
        let active = self.library.score_memory(document, "", &["active"])?;
        if !query.is_empty() || active["active"].as_str() != Some(key.as_str()) {
            let old = self
                .library
                .score_memory(document, key.as_str(), &["annotations"])?;
            fields["annotations"] = old["annotations"].clone();
            if !query.is_empty() && active["active"].as_str() != Some(key.as_str()) {
                let saved = self
                    .library
                    .score_memory(document, key.as_str(), &["view", "loop"])?;
                for kind in ["view", "loop"] {
                    if fields.get(kind).is_none() && saved.get(kind).is_some() {
                        fields[kind] = saved[kind].clone();
                    }
                }
            }
        }
        Ok(fields)
    }

    pub(crate) fn update_score_memory(
        &self,
        document: DocumentId,
        key: &ContentHash,
        values: Value,
        seed: bool,
        query: &str,
    ) -> Result<Value> {
        let scope = self.memory_scope(document, key, query)?;
        let client_id = values
            .get("clientId")
            .and_then(Value::as_str)
            .filter(|s| s.len() <= 64);
        let values = &values["values"];
        let patch = values
            .as_object()
            .ok_or_else(|| invalid("expected memory update"))?;
        if patch
            .iter()
            .any(|(kind, body)| !valid_preference(kind, body))
        {
            return Err(invalid("invalid score memory"));
        }
        self.library
            .save_score_memory(document, &scope, values, seed)?;
        if !patch.is_empty() {
            self.emit(
                "score-memory-changed",
                Some(document),
                None,
                json!({"clientId":client_id,"renderKey":key,"kinds":patch.keys().collect::<Vec<_>>()}),
            );
        }
        self.library.score_memory(document, &scope, PREFERENCES)
    }

    pub(crate) fn verify_memory_render(
        &self,
        document: DocumentId,
        key: &ContentHash,
    ) -> Result<()> {
        let doc = self.library.get_document(document)?;
        if doc
            .last_successful_render
            .is_some_and(|m| ossia_library::render_key(document, &m) == *key)
            || self.library.render(key)?.0 == document
        {
            Ok(())
        } else {
            Err(forbidden())
        }
    }

    /// Settle the current render before exposing its drawing and annotations.
    pub(super) fn activate_memory(&self, document: &DocumentState) -> Result<()> {
        let Some(m) = document
            .last_successful_render
            .as_ref()
            .filter(|r| r.source_hash == document.source_hash)
        else {
            return Ok(());
        };
        let id = document.document_id;
        let key = ossia_library::render_key(id, m);
        let active = self.library.score_memory(id, "", &["active"])?;
        let previous = active["active"].as_str();
        if previous == Some(key.as_str()) {
            return Ok(());
        }
        let mut drawing = self.library.drawing(id)?;
        let revision = drawing.revision;
        let mut fields = json!({});
        if let Some(previous) = previous {
            let old = self.library.score_memory(id, previous, RENDER_FIELDS)?;
            let saved = self.library.score_memory(id, key.as_str(), &["drawing"])?;
            if let Some(existing) = saved.get("drawing") {
                drawing = serde_json::from_value(existing.clone()).map_err(storage)?;
            } else if !drawing.strokes.is_empty() || old.as_object().is_some_and(|m| !m.is_empty())
            {
                let prior = ContentHash::try_from(previous.to_owned())?;
                fields = old;
                if !self.inherit_memory(&prior, &key, &mut fields)? {
                    drawing.strokes.clear();
                    reset_position(&mut fields);
                }
            }
        }
        if !self.library.activate_score_memory(
            id,
            previous,
            key.as_str(),
            revision,
            drawing,
            &fields,
        )? {
            let current = self.library.score_memory(id, "", &["active"])?;
            if current["active"].as_str() != Some(key.as_str()) {
                return Err(stale());
            }
        }
        Ok(())
    }

    fn inherit_memory(
        &self,
        previous: &ContentHash,
        current: &ContentHash,
        fields: &mut Value,
    ) -> Result<bool> {
        // Historical render artifacts are disposable cache entries. Their absence
        // must never prevent the current document from opening.
        let (old, a) = match self
            .library
            .render_snapshot(previous)
            .and_then(|snapshot| self.geometry(previous).map(|geometry| (snapshot, geometry)))
        {
            Ok(v) => v,
            Err(error)
                if matches!(
                    error.code,
                    ErrorCode::NotFound | ErrorCode::StorageError | ErrorCode::UnsupportedSource
                ) =>
            {
                fields["annotations"] = json!([]);
                fields["loop"] = Value::Null;
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        let new = self.library.render_snapshot(current)?;
        let b = self.geometry(current)?;
        let compatible = geometry_fingerprint(&a.pages) == geometry_fingerprint(&b.pages);
        if old.source_hash() == new.source_hash() {
            if let Some(items) = fields["annotations"].as_array_mut().filter(|_| !compatible) {
                for item in items {
                    item["boxes"] = json!([]);
                }
            }
            return Ok(compatible);
        }
        let measures = matching_measures(&self.score_index(&old), &self.score_index(&new));
        if let Some(items) = fields["annotations"].as_array() {
            let rebound = items
                .iter()
                .filter_map(|v| {
                    let annotation = serde_json::from_value(v.clone()).ok()?;
                    rebind_annotation(
                        &annotation,
                        (&a.pages, old.source()),
                        (&b.pages, new.source()),
                        &measures,
                        compatible,
                    )
                })
                .collect::<Vec<_>>();
            fields["annotations"] = json!(rebound);
        }
        if !fields["loop"].is_null() {
            fields["loop"] = self
                .cached_playback(previous)
                .ok()
                .zip(self.cached_playback(current).ok())
                .and_then(|(left, right)| rebind_loop(&fields["loop"], &left, &right, &measures))
                .unwrap_or(Value::Null);
        }
        Ok(compatible)
    }
}

fn reset_position(fields: &mut Value) {
    if fields["view"].is_object() {
        fields["view"]["x"] = json!(0);
        fields["view"]["y"] = json!(0);
    }
}

#[cfg(test)]
#[path = "../../tests/core/memory.rs"]
mod tests;
