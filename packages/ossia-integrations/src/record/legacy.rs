//! Schema 1 only tracked Codex and DSH. Unknown hosts must never be cleaned up.
use super::*;

#[cfg(test)]
#[path = "../../tests/record/legacy.rs"]
mod tests;

#[derive(Debug, Clone)]
pub struct LegacyRecord {
    pub agent_id: String,
    pub profile: String,
    pub mode: String,
    pub entries: Vec<ManagedEntry>,
}

pub(super) fn records(value: &Value) -> Result<Vec<LegacyRecord>, AppError> {
    let mut records = Vec::new();
    let Some(items) = value.get("records").and_then(Value::as_object) else {
        return Ok(records);
    };
    for record in items.values() {
        let Some(object) = record.as_object() else {
            continue;
        };
        let agent_id = match object.get("host").and_then(Value::as_str) {
            Some("codex") => "codex",
            Some("dsh") => "dsh",
            _ => continue,
        };
        let profile = object
            .get("profile")
            .and_then(Value::as_str)
            .unwrap_or("default");
        let mode = object
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("plugin");
        let entries = object
            .get("entries")
            .cloned()
            .map(serde_json::from_value::<Vec<ManagedEntry>>)
            .transpose()
            .map_err(|error| {
                AppError::new(
                    ErrorCode::StorageError,
                    format!("invalid legacy integration entries: {error}"),
                )
            })?
            .unwrap_or_default();
        records.push(LegacyRecord {
            agent_id: agent_id.into(),
            profile: profile.into(),
            mode: mode.into(),
            entries,
        });
    }
    Ok(records)
}
