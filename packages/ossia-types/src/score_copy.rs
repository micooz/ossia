//! Versioned score transfer records, independent of the SQLite schema.
use crate::*;
use ts_rs::TS;

/// Metadata for the immutable source blobs followed by the imported original.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScoreSnapshot {
    pub format_version: u32,
    pub title: String,
    pub input_format: InputFormat,
    pub initial_hash: ContentHash,
    pub workspace_hash: ContentHash,
    pub head_version_id: Option<VersionId>,
    pub versions: Vec<Version>,
    pub drawing: Option<Drawing>,
    pub settings: Option<ScoreSettings>,
    pub annotations: Vec<SelectionAnnotation>,
    pub annotation_regions: Vec<SelectionRegion>,
}

/// A short-lived drag offer. The source address is only used for LAN reads.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScoreOffer {
    pub source: Uuid,
    pub ticket: Uuid,
    pub origin: String,
}

/// The receiver keeps the same claim for the entire transfer.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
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
    Append {
        request: ScoreClaim,
        chunk: ScoreChunk,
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
    Relay,
    Progress {
        offset: u64,
        total: u64,
    },
    Copied {
        document_id: DocumentId,
        title: String,
    },
}
