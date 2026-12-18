//! Snapshots for user-initiated diagnostic exports.
use super::{
    allowed_field, ensure_directory,
    files::{checked_open, dated_files, open_file, MAX_SIZE, MAX_TOTAL},
};
use fs2::FileExt;
use serde_json::Value;
use std::{
    io::{self, Read},
    path::Path,
};

fn recent(day: chrono::NaiveDate, today: chrono::NaiveDate) -> bool {
    (0..7).contains(&(today - day).num_days())
}

/// Revalidate the last seven UTC dates of structured events. Exclude auxiliary
/// files and unknown fields, even when reading logs from another app version.
pub fn recent_records(home: &Path) -> io::Result<Vec<u8>> {
    super::flush();
    let directory = ensure_directory(home)?;
    let today = chrono::Utc::now().date_naive();
    let mut snapshots = Vec::new();
    {
        let lock = open_file(&directory.join(".ossia.lock"))?;
        lock.lock_exclusive()?;
        let mut remaining = MAX_TOTAL;
        for (day, _, path, size) in dated_files(&directory)?.into_iter().rev() {
            if !recent(day, today) || size == 0 || size > MAX_SIZE {
                continue;
            }
            if size > remaining {
                break;
            }
            let mut data = Vec::new();
            checked_open(&path, std::fs::OpenOptions::new())?
                .take(size)
                .read_to_end(&mut data)?;
            remaining -= size;
            snapshots.push(data);
        }
    }
    let mut output = Vec::new();
    for bytes in snapshots.iter().rev() {
        for line in bytes.split(|&b| b == b'\n') {
            if let Some(record) = filtered_record(line, today) {
                serde_json::to_writer(&mut output, &record)?;
                output.push(b'\n');
            }
        }
    }
    Ok(output)
}

fn token(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 80
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_+.".contains(&b))
}

fn filtered_record(line: &[u8], today: chrono::NaiveDate) -> Option<Value> {
    let mut record: Value = serde_json::from_slice(line).ok()?;
    let fields = record.as_object_mut()?;
    // The writer may drain an event on a later UTC day.
    let timestamp =
        chrono::DateTime::parse_from_rfc3339(fields.get("timestamp")?.as_str()?).ok()?;
    if !recent(timestamp.naive_utc().date(), today) {
        return None;
    }
    uuid::Uuid::parse_str(fields.get("sessionId")?.as_str()?).ok()?;
    if !token(fields.get("event")?.as_str()?) {
        return None;
    }
    fields.retain(|key, value| {
        let name = key.as_str();
        match name {
            "timestamp" | "sessionId" | "event" => true,
            "role" | "level" | "version" => value.as_str().is_some_and(token),
            _ if !allowed_field(name) => false,
            _ if value.is_null() => true,
            _ if name.ends_with("Id") => value
                .as_str()
                .is_some_and(|s| uuid::Uuid::parse_str(s).is_ok()),
            "preview" | "success" | "recoveryApplied" | "cached" | "beatThis" => value.is_boolean(),
            "exitCode" => value.is_i64(),
            "status" if value.is_u64() => true,
            "kind" | "state" | "phase" | "errorCode" | "operation" | "source" | "status"
            | "mode" | "action" | "failure" | "format" | "tool" | "channel" | "notation" | "os"
            | "arch" | "engineVersion" | "model" => value.as_str().is_some_and(token),
            "warningKinds" => value.as_object().is_some_and(|map| {
                map.iter()
                    .all(|(kind, count)| token(kind) && count.is_u64())
            }),
            _ => value.is_u64(),
        }
    });
    Some(record)
}

#[cfg(test)]
#[path = "../tests/export.rs"]
mod tests;
