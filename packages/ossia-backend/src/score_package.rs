//! Shared validation for offline files and source-free website handshakes.
use crate::{AppError, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Read;

/// Leave room for IPC framing below the 64 MiB frame limit.
pub const MAX_FILE_BYTES: usize = 56 * 1024 * 1024;
/// Deflate can add framing overhead to incompressible inputs.
pub const MAX_COMPRESSED_BYTES: usize = MAX_FILE_BYTES + 1024 * 1024;

/// A validated v1 envelope. Offline packages must carry embedded source.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    v: u32,
    pub slug: String,
    pub revision: String,
    pub snapshot: Value,
    pub embedded: Option<Value>,
}

/// Validate the publication identifier and revision shared by links and files.
pub fn valid_score(slug: &str, revision: &str) -> bool {
    slug.len() <= 128
        && slug.split('-').all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
        && revision.len() == 64
        && revision
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

impl Package {
    /// Forward the validated envelope without its wire version.
    pub fn into_request(self) -> Value {
        json!({
            "slug": self.slug, "revision": self.revision,
            "snapshot": self.snapshot, "embedded": self.embedded
        })
    }

    /// The website handshake listener accepts only source-free references.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        Self::decode_payload(bytes, false)
    }

    /// Accept one complete gzip member only. Bound expansion independently of the trailer.
    pub fn decode_file(bytes: &[u8], limit: usize) -> Result<Self> {
        if bytes.len() > MAX_COMPRESSED_BYTES || limit > MAX_FILE_BYTES {
            return Err(AppError::invalid("oversized Ossia file"));
        }
        let mut decoder = flate2::bufread::GzDecoder::new(bytes);
        let mut payload = Vec::new();
        decoder
            .by_ref()
            .take(limit as u64 + 1)
            .read_to_end(&mut payload)
            .map_err(|_| AppError::invalid("invalid compressed Ossia file"))?;
        if payload.len() > limit || !decoder.into_inner().is_empty() {
            return Err(AppError::invalid(
                "oversized Ossia file or unexpected trailing data",
            ));
        }
        Self::decode_payload(&payload, true)
    }

    fn decode_payload(bytes: &[u8], offline: bool) -> Result<Self> {
        let package: Self = serde_json::from_slice(bytes)
            .map_err(|_| AppError::invalid("invalid Ossia import package"))?;
        if package.v != 1 {
            return Err(AppError::unsupported("unsupported Ossia import version"));
        }
        if !valid_score(&package.slug, &package.revision)
            || !package.snapshot.is_object()
            || (!offline && package.embedded.is_some())
            || (offline
                && !package
                    .embedded
                    .as_ref()
                    .is_some_and(|file| file["ly"].is_string()))
        {
            return Err(AppError::invalid("invalid Ossia import data"));
        }
        Ok(package)
    }
}
