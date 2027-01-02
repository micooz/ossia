//! Versioned score transfer records, independent of the SQLite schema.
use crate::*;
use ts_rs::TS;

/// Compare format versions within one container (legacy gzip or ZIP).
pub fn check_package_version(version: u32, supported: u32) -> Result<(), AppError> {
    let reason = match version.cmp(&supported) {
        std::cmp::Ordering::Equal => return Ok(()),
        std::cmp::Ordering::Less => "packageTooOld",
        std::cmp::Ordering::Greater => "packageTooNew",
    };
    let mut error = AppError::unsupported(format!(
        "Ossia package version {version} (supported version: {supported})"
    ));
    error.detail = Some(serde_json::json!({
        "reason": reason, "version": version, "supportedVersion": supported
    }));
    Err(error)
}

/// Maximum bytes for the archive and, separately, all uncompressed entries.
pub const MAX_PACKAGE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Maximum bytes of any single UTF-8 source in a score package.
pub const MAX_PACKAGE_SOURCE_BYTES: u64 = 16 * 1024 * 1024;
/// Limits shared by the v2 reader and published score exports.
pub const MAX_PACKAGE_RECORD_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_PACKAGE_ANNOTATIONS: usize = 2048;
pub const MAX_PACKAGE_TARGETS: usize = 4096;
pub const MAX_PACKAGE_TEXT_BYTES: usize = 65536;
pub const MAX_DRAWING_STROKES: usize = 100_000;
pub const MAX_STROKE_POINTS: usize = 100_000;
/// Public scores carry only the title, source hash and instrument assignments.
pub const MAX_WEBSITE_MANIFEST_BYTES: u64 = 1024 * 1024;
/// Reserve an additional MiB for ZIP overhead on incompressible public scores.
pub const MAX_WEBSITE_PACKAGE_BYTES: u64 =
    MAX_PACKAGE_SOURCE_BYTES + MAX_WEBSITE_MANIFEST_BYTES + 1024 * 1024;

/// A short-lived drag offer. The source address is only used for LAN reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScoreOffer {
    pub source: Uuid,
    pub ticket: Uuid,
    pub origin: String,
    /// PEM root pinned by the receiving backend for a one-time HTTPS transfer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ca: Option<String>,
}

/// The receiver keeps the same claim for the entire transfer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScoreClaim {
    pub offer: ScoreOffer,
    pub target: Uuid,
    pub claim: Uuid,
    pub offset: u64,
}

/// A bounded block from a single immutable export.
#[derive(Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScoreChunk {
    pub data: String,
    pub total: u64,
}

/// Management commands available over IPC and from the library page.
#[derive(Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ScoreCopyRequest {
    Prepare {
        offer: ScoreOffer,
        document_id: DocumentId,
    },
    Receive {
        request: ScoreClaim,
    },
    Cancel {
        ticket: Uuid,
    },
}

/// Progress or the published document after the final block.
#[derive(Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ScoreCopyResult {
    Ready,
    Waiting,
    Progress {
        offset: u64,
        total: u64,
    },
    Copied {
        document_id: DocumentId,
        title: String,
    },
}
