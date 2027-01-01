use super::*;

/// Persistent user marks only. Transient selection targets stay on the desktop.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScoreMarks {
    pub annotations: Vec<SelectionAnnotation>,
    pub strokes: Vec<DrawingStroke>,
}

/// Current workspace marks and the last accepted operation for the requesting device.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MarkSnapshot {
    pub render_key: ContentHash,
    pub head_version_id: Option<VersionId>,
    pub revision: ContentHash,
    pub receipt: Option<Uuid>,
    pub marks: ScoreMarks,
}

/// Replace only the two mark collections read at the expected revision.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MarkWrite {
    pub expected: ContentHash,
    pub operation: Uuid,
    pub marks: ScoreMarks,
}
