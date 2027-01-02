use crate::{Result, UiPreferences, storage};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

const FILE: &str = "preferences.json";
const SCHEMA_VERSION: u64 = 3;
const LEGACY_OMR_FIELDS: [(&str, &str); 5] = [
    ("omrService", "ossiaOmrProvider"),
    ("omrEnabled", "ossiaOmrEnabled"),
    ("omrUrl", "ossiaOmrUrl"),
    ("omrToken", "ossiaOmrToken"),
    ("omrCustomToken", "ossiaOmrCustomToken"),
];

fn path(home: &Path) -> PathBuf {
    home.join(FILE)
}

/// Normalize an optional GitHub token used by the desktop updater.
pub fn normalize_github_token(raw: &str) -> Result<String> {
    normalize_secret(raw, "GitHub token")
}

pub fn masked_token(token: Option<&str>) -> Option<String> {
    token.map(|token| {
        let suffix = token
            .chars()
            .rev()
            .take(4)
            .collect::<String>()
            .chars()
            .rev()
            .collect::<String>();
        format!("••••••••{suffix}")
    })
}

fn normalize_secret(raw: &str, name: &str) -> Result<String> {
    let token = raw.trim();
    if token.is_empty() {
        return Err(crate::invalid(format!("{name} is required")));
    }
    if token.len() > 4096
        || token
            .bytes()
            .any(|byte| byte.is_ascii_control() || byte.is_ascii_whitespace())
    {
        return Err(crate::invalid(format!(
            "{name} contains invalid characters"
        )));
    }
    Ok(token.to_string())
}

/// Load the data-directory-scoped UI preferences, or defaults when they do not exist.
pub fn load(home: &Path) -> Result<UiPreferences> {
    let path = path(home);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(UiPreferences::default());
        }
        Err(error) => return Err(storage(error)),
    };
    decode(&bytes)
        .map(|(preferences, _)| preferences)
        .map_err(|error| {
            storage(format!(
                "cannot parse UI preferences at {}: {error}",
                path.display()
            ))
        })
}

fn decode(bytes: &[u8]) -> std::result::Result<(UiPreferences, bool), String> {
    let (value, version) = normalize(bytes)?;
    let preferences = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok((preferences, version < SCHEMA_VERSION))
}

fn normalize(bytes: &[u8]) -> std::result::Result<(serde_json::Value, u64), String> {
    let mut value: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let object = value
        .as_object_mut()
        .ok_or("preferences must be an object")?;
    let version = match object.remove("schemaVersion") {
        None => 0,
        Some(value) => value.as_u64().ok_or("invalid preferences schema version")?,
    };
    let mut current = version;
    while current < SCHEMA_VERSION {
        match current {
            0 => migrate_v0(object)?,
            1 => {
                for (legacy, current) in LEGACY_OMR_FIELDS {
                    object.remove(legacy);
                    object.remove(current);
                }
            }
            2 => {
                object.remove("allowLanScoreCopy");
            }
            _ => {
                return Err(format!(
                    "missing preferences migration for version {current}"
                ));
            }
        }
        current += 1;
    }
    Ok((value, version))
}

fn migrate_v0(
    object: &mut serde_json::Map<String, serde_json::Value>,
) -> std::result::Result<(), String> {
    if object.get("storageCacheLimit").and_then(|v| v.as_str()) == Some("gib2") {
        object.insert("storageCacheLimit".into(), "gib3".into());
    }
    let legacy_model = object
        .get("muscriptorModel")
        .cloned()
        .map(serde_json::from_value::<ossia_types::MuscriptorVariant>)
        .transpose()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    if object
        .get("muscriptorModels")
        .is_none_or(|value| value.is_null())
    {
        let enabled = object.get("muscriptorEnabled").and_then(|v| v.as_bool()) == Some(true);
        let models = if enabled {
            vec![legacy_model]
        } else {
            Vec::new()
        };
        object.insert(
            "muscriptorModels".into(),
            serde_json::to_value(models).map_err(|e| e.to_string())?,
        );
    }
    Ok(())
}

/// Migrate persisted preferences under the shared preferences lock.
pub fn migrate(home: &Path) -> Result<()> {
    let _guard = lock(home)?;
    let bytes = match std::fs::read(path(home)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(storage(error)),
    };
    let (preferences, changed) = decode(&bytes).map_err(storage)?;
    if changed {
        save(home, &preferences)?;
    }
    Ok(())
}

/// Serialize preference read-modify-write transactions across desktop and backend processes.
pub fn lock(home: &Path) -> Result<std::fs::File> {
    use fs2::FileExt;
    std::fs::create_dir_all(home).map_err(storage)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(home.join("preferences.lock"))
        .map_err(storage)?;
    file.lock_exclusive().map_err(storage)?;
    Ok(file)
}

/// Atomically replace the data-directory-scoped UI preferences.
pub fn save(home: &Path, preferences: &UiPreferences) -> Result<()> {
    std::fs::create_dir_all(home).map_err(storage)?;
    let mut temporary = tempfile::NamedTempFile::new_in(home).map_err(storage)?;
    let (mut value, version) = match std::fs::read(path(home)) {
        Ok(bytes) => {
            decode(&bytes).map_err(storage)?;
            normalize(&bytes).map_err(storage)?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (serde_json::json!({}), 0),
        Err(error) => return Err(storage(error)),
    };
    let object = value.as_object_mut().expect("preferences are an object");
    let known = serde_json::to_value(preferences).map_err(storage)?;
    object.extend(
        known
            .as_object()
            .expect("preferences serialize as an object")
            .clone(),
    );
    if version <= SCHEMA_VERSION
        && object.contains_key("muscriptorModel")
        && let Some(model) = object["muscriptorModels"]
            .as_array()
            .and_then(|models| models.first())
            .cloned()
    {
        object.insert("muscriptorModel".into(), model);
    }
    object.insert("schemaVersion".into(), version.max(SCHEMA_VERSION).into());
    serde_json::to_writer_pretty(&mut temporary, &value).map_err(storage)?;
    temporary.write_all(b"\n").map_err(storage)?;
    temporary.as_file().sync_all().map_err(storage)?;
    temporary
        .persist(path(home))
        .map_err(|error| storage(error.error))?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/runtime/preferences.rs"]
mod tests;
