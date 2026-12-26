//! Verified snapshots of the community directory. Only the two built-in origins serve files.
use crate::{download_source::OSSIA_SOURCE, update::fetch};
use base64::{engine::general_purpose::STANDARD, Engine};
use ossia_types::UpdateSource;
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime},
};

const MANIFEST: &str = "community.json";
const MAX_CONFIG: u64 = 140 * 1024;
const MAX_IMAGE: u64 = 1024 * 1024;
const KEY: &str = include_str!("../../../../community/public.pem");
static INSTALL: Mutex<()> = Mutex::new(());

#[derive(Deserialize)]
struct Envelope {
    payload: String,
    signature: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Directory {
    schema_version: u32,
    revision: u64,
    channels: Vec<Value>,
}

fn text(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|s| !s.trim().is_empty() && s.encode_utf16().count() <= 512)
}

fn translated(value: &Value) -> bool {
    text(&value["zh-CN"]) && text(&value["en-US"])
}

fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn decode(bytes: &[u8], key: &[u8]) -> io::Result<Directory> {
    let envelope: Envelope = serde_json::from_slice(bytes)?;
    let payload = STANDARD
        .decode(envelope.payload)
        .map_err(io::Error::other)?;
    let signature = STANDARD
        .decode(envelope.signature)
        .map_err(io::Error::other)?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(&payload, &signature)
        .map_err(|_| io::Error::other("Invalid community signature"))?;
    let mut directory: Directory = serde_json::from_slice(&payload)?;
    if directory.schema_version != 1
        || !(1..=(1_u64 << 53) - 1).contains(&directory.revision)
        || directory.channels.len() > 64
    {
        return Err(io::Error::other("Invalid community directory"));
    }
    directory
        .channels
        .retain(|c| matches!(c["type"].as_str(), Some("link" | "qrcode")));
    let mut ids = std::collections::HashSet::new();
    for c in &directory.channels {
        let id = c["id"].as_str().unwrap_or_default();
        if !valid_id(id)
            || !ids.insert(id)
            || !translated(&c["title"])
            || ["description", "name", "hint"]
                .iter()
                .any(|k| c.get(k).is_some_and(|v| !translated(v)))
            || ["startsAt", "expiresAt"].iter().any(|k| {
                c.get(k)
                    .is_some_and(|v| v.as_u64().is_none_or(|t| t > 8_640_000_000_000_000))
            })
            || matches!((c["startsAt"].as_u64(),c["expiresAt"].as_u64()),(Some(start),Some(end)) if start >= end)
        {
            return Err(io::Error::other("Invalid channel"));
        }
        if c["type"] == "link" {
            if !text(&c["label"]) || !text(&c["url"]) {
                return Err(io::Error::other("Invalid channel label"));
            }
            fetch::ensure_public_https(c["url"].as_str().unwrap_or_default())
                .map_err(|e| io::Error::other(e.to_string()))?;
        } else {
            image_path(c)?;
        }
    }
    Ok(directory)
}

fn verified(bytes: &[u8]) -> io::Result<Directory> {
    // The final 32 bytes of the pinned Ed25519 SubjectPublicKeyInfo are the raw public key.
    let der = STANDARD
        .decode(KEY.lines().nth(1).unwrap_or_default())
        .map_err(io::Error::other)?;
    decode(
        bytes,
        der.get(12..)
            .ok_or_else(|| io::Error::other("Invalid community key"))?,
    )
}

fn image_path(channel: &Value) -> io::Result<&str> {
    let path = channel["image"].as_str().unwrap_or_default();
    if !path
        .strip_prefix("images/")
        .and_then(|s| s.strip_suffix(".png"))
        .is_some_and(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    {
        return Err(io::Error::other("Invalid QR path"));
    }
    Ok(path)
}

fn matches_image(path: &str, bytes: &[u8]) -> bool {
    let hash = crate::transfer::hex(&Sha256::digest(bytes));
    format!("images/{hash}.png") == path
}

fn active(channel: &Value, now: u64) -> bool {
    channel["startsAt"].as_u64().is_none_or(|t| now >= t)
        && channel["expiresAt"].as_u64().is_none_or(|t| now < t)
}

fn now() -> u64 {
    SystemTime::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_millis() as u64
}

fn bounded(reader: impl Read, limit: u64) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    reader.take(limit + 1).read_to_end(&mut data)?;
    if data.len() > limit as usize {
        return Err(io::Error::other("Community file too large"));
    }
    Ok(data)
}

fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing cache directory"))?;
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.persist(path)?;
    Ok(())
}

pub(crate) struct Community {
    cache: PathBuf,
    origin: &'static str,
}

impl Community {
    pub(crate) fn new(home: &Path, source: UpdateSource) -> Self {
        let (name, origin) = match source {
            UpdateSource::Github => ("github", "https://ossia.apporz.com"),
            UpdateSource::Ossia => ("ossia", OSSIA_SOURCE),
        };
        Self {
            cache: home.join("cache/community").join(name),
            origin,
        }
    }

    fn download(&self, path: &str, limit: u64) -> io::Result<Vec<u8>> {
        let response = fetch::client()
            .map_err(|e| io::Error::other(e.to_string()))?
            .get(format!("{}/community/{path}", self.origin))
            .timeout(Duration::from_secs(12))
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(io::Error::other)?;
        bounded(response, limit)
    }

    fn cached(&self) -> io::Result<Directory> {
        verified(&bounded(
            fs::File::open(self.cache.join(MANIFEST))?,
            MAX_CONFIG,
        )?)
    }

    pub(crate) fn channels(&self, refresh: bool) -> io::Result<Vec<Value>> {
        if !refresh {
            return Ok(self.cached()?.channels);
        }
        let bytes = self.download(MANIFEST, MAX_CONFIG)?;
        let next = verified(&bytes)?;
        let _guard = INSTALL
            .lock()
            .map_err(|_| io::Error::other("Cache lock failed"))?;
        if let Ok(current) = self.cached() {
            if current.revision >= next.revision {
                return Ok(current.channels);
            }
        }
        save(&self.cache.join(MANIFEST), &bytes)?;
        Ok(next.channels)
    }

    pub(crate) fn qrcode(&self, id: &str) -> io::Result<String> {
        let directory = self.cached()?;
        let channel = directory
            .channels
            .iter()
            .find(|c| c["id"] == id && c["type"] == "qrcode" && active(c, now()))
            .ok_or_else(|| io::Error::other("QR channel unavailable"))?;
        let path = image_path(channel)?;
        let file = self.cache.join(path);
        let cached = fs::File::open(&file)
            .and_then(|f| bounded(f, MAX_IMAGE))
            .ok()
            .filter(|data| matches_image(path, data));
        let bytes = if let Some(bytes) = cached {
            bytes
        } else {
            let bytes = self.download(path, MAX_IMAGE)?;
            if !matches_image(path, &bytes) {
                return Err(io::Error::other("QR digest mismatch"));
            }
            save(&file, &bytes)?;
            bytes
        };
        if !active(channel, now()) {
            return Err(io::Error::other("QR expired"));
        }
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
    }
}

#[cfg(test)]
#[path = "../tests/community.rs"]
mod tests;
