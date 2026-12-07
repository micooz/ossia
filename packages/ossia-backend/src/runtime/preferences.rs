use crate::{storage, Result, UiPreferences};
use std::{
    io::Write,
    net::Ipv4Addr,
    path::{Path, PathBuf},
};

const FILE: &str = "preferences.json";
const SCHEMA_VERSION: u64 = 1;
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

/// Validate a custom remote OMR URL, optionally with a path prefix.
pub fn validate_ossia_omr_url(raw: &str) -> Result<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(crate::invalid("Remote OMR URL is required"));
    }
    if raw.ends_with('/') {
        return Err(crate::invalid("Remote OMR URL must not end with a slash"));
    }
    let url = reqwest::Url::parse(raw)
        .map_err(|_| crate::invalid("Remote OMR URL is not a valid URL"))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(crate::invalid(
            "Remote OMR URL must not contain credentials",
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(crate::invalid(
            "Remote OMR URL must not contain a query or fragment",
        ));
    }
    if url.path() != "/"
        && url.path_segments().is_none_or(|mut segments| {
            segments.any(|segment| segment.is_empty() || segment == "." || segment == "..")
        })
    {
        return Err(crate::invalid(
            "Remote OMR URL must use a clean path prefix",
        ));
    }
    let https = url.scheme() == "https";
    let loopback_http = url.scheme() == "http"
        && url.host_str().is_some_and(|host| {
            host == "localhost"
                || host == "::1"
                || host
                    .parse::<Ipv4Addr>()
                    .is_ok_and(|address| address.is_loopback())
        });
    if !https && !loopback_http {
        return Err(crate::invalid(
            "Remote OMR URL must use HTTPS unless it targets loopback",
        ));
    }
    Ok(raw.to_string())
}

/// Normalize a remote OMR bearer token without accepting line breaks.
pub fn normalize_ossia_omr_token(raw: &str) -> Result<String> {
    normalize_secret(raw, "Remote OMR token")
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
            _ => {
                return Err(format!(
                    "missing preferences migration for version {current}"
                ))
            }
        }
        current += 1;
    }
    Ok((value, version))
}

fn migrate_v0(
    object: &mut serde_json::Map<String, serde_json::Value>,
) -> std::result::Result<(), String> {
    for (old, new) in LEGACY_OMR_FIELDS {
        if let Some(value) = object.get(old).cloned() {
            object.entry(new).or_insert(value);
        }
    }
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
    if version <= SCHEMA_VERSION {
        for (old, new) in LEGACY_OMR_FIELDS {
            if object.contains_key(old) {
                object.insert(old.into(), object[new].clone());
            }
        }
        if object.contains_key("muscriptorModel") {
            if let Some(model) = object["muscriptorModels"]
                .as_array()
                .and_then(|models| models.first())
                .cloned()
            {
                object.insert("muscriptorModel".into(), model);
            }
        }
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
