use crate::*;
use schemars::JsonSchema;
use ts_rs::TS;

mod marks;
pub use marks::*;
mod output;
mod parts;
mod preferences;
mod update;

pub use output::*;
pub use parts::*;
pub use preferences::*;
pub use update::*;

/// Acoustic spaces for the late stereo return.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum Reverb {
    PracticeRoom,
    RecitalHall,
    ConcertHall,
    Church,
}

impl Reverb {
    /// Decay time to -60 dB in seconds and wet level.
    pub fn parameters(self) -> (f64, f64) {
        match self {
            Self::PracticeRoom => (0.55, 0.141254),
            Self::RecitalHall => (1.2, 0.268609),
            Self::ConcertHall => (1.9, 0.419005),
            Self::Church => (3.2, 0.732780),
        }
    }
}

/// Settings shared by all versions of one score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScoreSettings {
    pub revision: u64,
    #[serde(default)]
    pub instruments: std::collections::BTreeMap<String, SampleInstrument>,
    /// Optional late reverberation for score playback and WAV output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reverb: Option<Reverb>,
}

// Only scores without a saved settings row get the initial room. A saved
// settings object without a reverb field represents an explicit dry mix.
impl Default for ScoreSettings {
    fn default() -> Self {
        Self {
            revision: 0,
            instruments: Default::default(),
            reverb: Some(Reverb::RecitalHall),
        }
    }
}

/// A freehand drawing attached to a document, independent of score versions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Drawing {
    pub revision: u64,
    pub strokes: Vec<DrawingStroke>,
}

/// A stroke in normalized page coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawingStroke {
    pub page: u32,
    pub width: f64,
    /// Ink color; defaults to black when omitted.
    #[serde(default)]
    pub color: DrawingColor,
    pub points: Vec<DrawingPoint>,
}

/// The fixed ink colors available in the score editor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum DrawingColor {
    #[default]
    Black,
    Blue,
    Green,
    Yellow,
    Red,
}

impl DrawingColor {
    /// Return the sRGB components of the preset.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Black => [0, 0, 0],
            Self::Blue => [0, 122, 255],
            Self::Green => [52, 199, 89],
            Self::Yellow => [255, 204, 0],
            Self::Red => [255, 59, 48],
        }
    }
}

/// A point relative to the page width and height.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DrawingPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub runtime_version: String,
    pub protocol_version: u32,
    pub schema_version: u32,
    pub instance_id: String,
    pub home: String,
    pub web_base_url: String,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub document_id: DocumentId,
    pub source_hash: ContentHash,
    pub targets: Vec<SelectionTarget>,
    #[serde(default)]
    pub annotations: Vec<SelectionAnnotation>,
}

/// One user-authored change request attached to score elements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct SelectionAnnotation {
    /// Client-generated identity used while editing or deleting the whole group.
    pub id: String,
    /// User-authored change request shown by the numbered pins.
    pub text: String,
    /// Primary score objects clicked for this annotation group.
    #[serde(default)]
    pub targets: Vec<SelectionTarget>,
    /// Persisted marquee rectangles; empty means the group uses per-target pins.
    #[serde(default)]
    pub boxes: Vec<AnnotationBox>,
}

/// One page fragment of a marquee selection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationBox {
    /// One-based rendered page containing this marquee fragment.
    pub page: u32,
    /// Marquee fragment in that page's SVG viewBox coordinates.
    pub bounds: GeometryBounds,
    /// Only one fragment per marquee gesture owns the group pin.
    #[serde(default = "default_annotation_pin")]
    pub pin: bool,
}

fn default_annotation_pin() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct RenderReference {
    pub render_key: ContentHash,
    pub manifest: RenderManifest,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct DocumentContext {
    pub instance_id: String,
    pub seq: u64,
    pub document: DocumentState,
    pub selection: Option<Selection>,
    pub regions: Vec<SelectionRegion>,
    pub annotation_regions: Vec<SelectionRegion>,
    pub render: Option<RenderReference>,
    pub edit_activity: Option<EditActivity>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeEvent {
    pub instance_id: String,
    pub seq: u64,
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub document_id: Option<DocumentId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source_hash: Option<ContentHash>,
    pub payload: serde_json::Value,
}

/// Optional inputs for audio transcription, subject to the selected service's capabilities.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AudioOptions {
    /// Complete set of instrument categories present in the audio.
    pub instruments: Option<Vec<String>>,
}

/// MIDI notation conversion engine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum MidiNotationEngine {
    #[default]
    Ossia,
    /// Piano performance MIDI interpreted by the DuET score model.
    Duet,
}

/// MusicXML-to-LilyPond converter. Defaults to Ossia. Select lilypond for musicxml2ly.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum MusicXmlConverter {
    LilyPond,
    #[default]
    Ossia,
}

/// Options for converting MIDI to notation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MidiNotation {
    pub engine: MidiNotationEngine,
    /// Select output parts without changing audio model conditioning. Defaults to all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part_selection: Option<PartSelection>,
    /// Timing grid source; defaults to automatic model selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub beat_source: Option<MidiBeatSource>,
    /// Use this fixed time signature instead of the inferred or MIDI signatures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub time_signature: Option<MidiTimeSignature>,
    /// Time in the original MIDI/audio, in milliseconds, corresponding to the score start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start_offset_ms: Option<u64>,
    /// Length of the opening pickup in sixteenth notes; zero means a complete first bar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pickup_sixteenths: Option<u16>,
}

/// Source of the beat grid used by Ossia MIDI notation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "kebab-case")]
pub enum MidiBeatSource {
    #[default]
    Auto,
    Midi,
    BeatThis,
}

/// Fixed written time signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MidiTimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl MidiNotation {
    /// Validate options that do not depend on the input's inferred meter.
    pub fn validate(&self) -> Result<(), AppError> {
        if let Some(parts) = &self.part_selection {
            parts.validate()?;
        }
        if self.engine == MidiNotationEngine::Duet
            && (self
                .part_selection
                .as_ref()
                .is_some_and(|s| *s != PartSelection::All)
                || self.beat_source.is_some()
                || self.time_signature.is_some()
                || self.start_offset_ms.is_some()
                || self.pickup_sixteenths.is_some())
        {
            return Err(AppError::invalid(
                "DuET does not support part selection, beat, meter, start or pickup overrides",
            ));
        }
        if let Some(meter) = self.time_signature {
            if meter.numerator == 0 || !matches!(meter.denominator, 1 | 2 | 4 | 8 | 16) {
                return Err(AppError::invalid(
                    "timeSignature requires a positive numerator and denominator 1, 2, 4, 8 or 16",
                ));
            }
            if self.pickup_sixteenths.is_some_and(|pickup| {
                u32::from(pickup) * u32::from(meter.denominator) >= u32::from(meter.numerator) * 16
            }) {
                return Err(AppError::invalid(
                    "pickup must be shorter than a full measure",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportArgs {
    /// Converter for MusicXML, including transcription and notation intermediates.
    #[serde(default)]
    #[ts(optional)]
    pub musicxml_converter: Option<MusicXmlConverter>,
    /// Optional MIDI notation conversion settings, also used for audio transcription.
    #[serde(default)]
    #[ts(optional)]
    pub midi_notation: Option<MidiNotation>,
    /// Selected enabled model service for transcription inputs.
    #[serde(default)]
    #[ts(optional)]
    pub model_service: Option<String>,
    /// Optional audio transcription parameters supported by the selected service.
    #[serde(default)]
    #[ts(optional)]
    pub audio_options: Option<AudioOptions>,
    pub title: Option<String>,
    pub format: Option<InputFormat>,
    pub path: String,
    pub confirmation: Option<ContentHash>,
    pub author: Option<String>,
    pub expect: Option<MusicExpectation>,
    pub reference: Option<ReferenceExpectation>,
    pub wait_ms: Option<u64>,
}

/// Inspect one local input through the native converter without publishing it.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConvertArgs {
    /// Converter for MusicXML, including transcription and notation intermediates.
    #[serde(default)]
    #[ts(optional)]
    pub musicxml_converter: Option<MusicXmlConverter>,
    /// Optional MIDI notation conversion settings, also used for audio transcription.
    #[serde(default)]
    #[ts(optional)]
    pub midi_notation: Option<MidiNotation>,
    /// Selected enabled model service for transcription inputs.
    #[serde(default)]
    #[ts(optional)]
    pub model_service: Option<String>,
    /// Optional audio transcription parameters supported by the selected service.
    #[serde(default)]
    #[ts(optional)]
    pub audio_options: Option<AudioOptions>,
    /// Absolute input file path; maximum size 128 MiB.
    pub path: String,
    /// Inferred from the file extension when omitted.
    pub format: Option<InputFormat>,
    /// Check SVG and MIDI by default; set false for conversion only.
    #[serde(default = "default_verify_render")]
    pub verify_render: bool,
    /// Include candidate source, including refused candidates.
    #[serde(default)]
    pub include_source: bool,
    /// Require LilyPond input and return invalid version declarations as errors.
    /// All supported LilyPond inputs migrate automatically to the bundled version.
    #[serde(default)]
    pub migrate_lilypond: bool,
    /// Wait up to 30 seconds for the conversion job.
    pub wait_ms: Option<u64>,
}

fn default_verify_render() -> bool {
    true
}

/// Identify one document for a context read.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContextArgs {
    pub document_id: DocumentId,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "kebab-case")]
pub enum EditAction {
    Begin,
    Resume,
    Focus,
    End,
    Discard,
    ResolveRecoveryConflict,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EditArgs {
    pub action: EditAction,
    /// On begin, resume or focus, omit for whole-score edits or supply only
    /// local targets (zero-based staff, one-based inclusive measures). Each
    /// list replaces the previous targets. Use [] to hide all highlights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub target_measures: Option<Vec<Locator>>,
    pub document_id: DocumentId,
    pub base_version_id: Option<VersionId>,
    pub expected_source_hash: ContentHash,
    pub edit_id: Option<EditId>,
    #[serde(default)]
    pub adopt_workspace: bool,
    #[serde(default = "default_author")]
    pub author: String,
}
/// Attribution used when an operation omits its author.
pub const DEFAULT_AUTHOR: &str = "Ossia";
fn default_author() -> String {
    DEFAULT_AUTHOR.into()
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CheckArgs {
    #[serde(default)]
    pub expect: Option<MusicExpectation>,
    #[serde(default)]
    pub reference: Option<ReferenceExpectation>,
    pub document_id: Option<DocumentId>,
    pub edit_id: Option<EditId>,
    pub expected_source_hash: ContentHash,
    pub wait_ms: Option<u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommitArgs {
    pub edit_id: EditId,
    pub expected_source_hash: ContentHash,
    pub summary: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryArgs {
    pub document_id: DocumentId,
    pub limit: Option<usize>,
    #[serde(default)]
    pub offset: usize,
}
/// Historical version identifiers to remove from one document.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeleteVersionsArgs {
    pub version_ids: Vec<VersionId>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RestoreArgs {
    pub version_id: VersionId,
    /// Current document head.
    pub base_version_id: VersionId,
    pub expected_source_hash: ContentHash,
    /// Allow discarding the current workspace and ending its edit when restoring.
    #[serde(default)]
    pub discard_current_edit: bool,
    pub author: Option<String>,
    pub summary: String,
    pub wait_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "kebab-case")]
pub enum JobAction {
    Get,
    Cancel,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JobArgs {
    #[serde(default)]
    pub detail: DetailLevel,
    pub job_id: JobId,
    pub action: JobAction,
    pub wait_ms: Option<u64>,
    pub section: Option<AnalysisSection>,
    #[serde(default)]
    pub offset: usize,
    pub limit: Option<usize>,
    pub measure_range: Option<MeasureRange>,
    pub voice: Option<String>,
    pub track: Option<usize>,
    pub channel: Option<u8>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocateArgs {
    pub source_hash: ContentHash,
    pub page: u32,
    pub x: f64,
    pub y: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LocateOutcome {
    pub capability: LocationCapability,
    pub reason: Option<String>,
    pub region: Option<SelectionRegion>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmptyArgs {}

/// Browser failure categories accepted by the local diagnostics endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "kebab-case")]
pub enum BrowserFailure {
    ResourceLoad,
    SvgParse,
    EventStream,
    EventConnect,
    EventRead,
    EventParse,
    EventOversize,
    EventResync,
    EventRecovered,
    SnapshotLoad,
    AudioContext,
    AudioCatalog,
    AudioFetch,
    AudioDecode,
    PlaybackLoad,
    PlaybackMapping,
    PlaybackSlow,
    AudioInit,
    AudioSample,
}

/// Browser sample encoding, without any resource URL.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum SampleEncoding {
    Ogg,
    Mp3,
}

/// Minimal browser-side diagnostic event.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BrowserDiagnostic {
    pub failure: BrowserFailure,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub format: Option<SampleEncoding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub duration_ms: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cached_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unmapped_count: Option<u32>,
    pub document_id: Option<DocumentId>,
    pub request_id: Option<uuid::Uuid>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct RpcRequest {
    pub method: String,
    pub params: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub request_id: Option<uuid::Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<RpcSource>,
}

/// Origin of a local IPC request.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "kebab-case")]
pub enum RpcSource {
    Cli,
    Mcp,
    Desktop,
    Backend,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct RpcResponse {
    #[serde(
        default,
        deserialize_with = "deserialize_rpc_result",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<AppError>,
}

// Ending an edit returns JSON null. Only a missing field means no result.
fn deserialize_rpc_result<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<serde_json::Value>, D::Error> {
    serde_json::Value::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct EditActivity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub focus: Option<EditFocus>,
    pub author: String,
    pub status: EditStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct GeometryBounds {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct GeometryRegion {
    pub locator: Locator,
    pub system_index: usize,
    pub bounds: GeometryBounds,
}
/// One visible staff row's engraved bounds within a system.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct GeometryStaff {
    pub system_index: usize,
    pub staff_index: usize,
    pub bounds: GeometryBounds,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct GeometryPage {
    pub page: u32,
    pub view_box: Option<GeometryBounds>,
    pub capability: LocationCapability,
    pub reason: Option<String>,
    pub regions: Vec<GeometryRegion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub staves: Option<Vec<GeometryStaff>>,
    pub elements: Vec<GeometryElement>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct RenderGeometry {
    pub render_key: ContentHash,
    pub source_hash: ContentHash,
    pub pages: Vec<GeometryPage>,
}

/// Differences between two immutable render snapshots.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ScoreComparison {
    pub left_key: ContentHash,
    pub right_key: ContentHash,
    pub status: AnalysisStatus,
    pub differences: Vec<MeasureDifference>,
    #[serde(default)]
    pub page_differences: Vec<PageDifference>,
}

/// Visible text or notation, with an optional index into the matching measure changes.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PageDifference {
    pub kind: DifferenceKind,
    pub element_kind: String,
    pub left: Option<PageMark>,
    pub right: Option<PageMark>,
    pub measure_index: Option<usize>,
}

/// The printed extent of a changed page element in SVG coordinates.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PageMark {
    pub page: u32,
    pub bounds: GeometryBounds,
}

/// A contiguous change. A missing side uses its adjacent measure as a navigation anchor.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct MeasureDifference {
    pub kind: DifferenceKind,
    pub left: MeasureRange,
    pub right: MeasureRange,
    pub staves: Vec<usize>,
}

/// Left and right refer to display order, independent of version chronology.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum DifferenceKind {
    Modified,
    LeftOnly,
    RightOnly,
}

/// Piano sample envelope for a stroke of an engraved tremolo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PianoTremolo {
    /// Linear gain relative to the MIDI velocity layer.
    pub gain: f64,
    /// Skip the hammer transient on resonant strokes, in playback seconds.
    pub offset_seconds: f64,
    /// Ramp into a sample started inside its waveform.
    pub fade_seconds: f64,
}

/// Continuous dynamics and slur connection for sustained sample banks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct NoteExpression {
    /// Linear amplitude at release relative to the unmodified attack.
    pub end_gain: f64,
    /// The next pitch in this voice continues the same slur.
    pub legato: bool,
}

/// One scheduled MIDI note in wall-clock seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackNote {
    /// Applied only by sustained instruments during score playback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub expression: Option<NoteExpression>,
    /// Delay the piano attack without moving the release, except in strict practice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub piano_delay_seconds: Option<f64>,
    /// Linear gain for piano accompaniment during score playback only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub piano_balance_gain: Option<f64>,
    /// Present only for piano strokes matched to a LilyPond tremolo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tremolo: Option<PianoTremolo>,
    /// For unpitched sounds, pitch is a trigger key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unpitched: Option<UnpitchedSound>,
    /// Playback velocity including shared piano dynamics. The source MIDI remains unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub velocity: Option<u8>,
    pub pitch: u8,
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub part_id: String,
    pub instrument: SampleInstrument,
    /// Printed notehead that owns this ornament attack.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ornament_anchor: Option<String>,
}

impl PlaybackNote {
    /// Include slur overlap for the selected sample bank.
    pub fn sounding_duration_seconds(&self) -> f64 {
        if self.ornament_anchor.is_none() && self.expression.is_some_and(|e| e.legato) {
            self.duration_seconds + self.instrument.legato_seconds()
        } else {
            self.duration_seconds
        }
    }
}

/// One independently assignable sounding part in a score render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackPart {
    /// Melodic program at the first attack. The sample bank may be a substitute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub midi_program: Option<u8>,
    pub id: String,
    pub name: String,
    pub instrument: SampleInstrument,
}

/// Source noteheads sharing one sounding pitch at a playback step, or rests.
///
/// Staff and voice identify the navigation scope; fallback-only groups may not
/// resolve either value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackNoteGroup {
    pub element_ids: Vec<String>,
    pub pitches: Vec<u8>,
    pub staff_index: Option<usize>,
    pub voice: Option<String>,
    pub start_seconds: Option<f64>,
    pub duration_seconds: Option<f64>,
    /// Display time for this printed head when a grace note and its beat need separate steps.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub playhead_seconds: Option<f64>,
    pub part_id: Option<String>,
}

/// One level of a written repeat at a particular performance position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackRepeatPass {
    /// First printed bar of this section, including on later visits.
    pub start_measure: u32,
    /// One-based visit within the enclosing pass.
    pub pass: usize,
    pub count: usize,
}

/// One measure's playhead rectangle within a rendered system.
///
/// A measure span starts at its first notehead, not at the preceding
/// barline, clef or signature space.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSystemSpan {
    /// Active repeat sections, outermost first. Omitted outside repeats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repeat_passes: Option<Vec<PlaybackRepeatPass>>,
    pub page: u32,
    pub system_index: usize,
    pub measure_start: u32,
    pub measure_end: u32,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

/// One metronome pulse on the expressive playback timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackBeat {
    pub start_seconds: f64,
    pub bpm: f64,
    /// Zero-based pulse within the bar, including missing beats of a pickup.
    pub index: u8,
    pub count: u8,
    pub denominator: u32,
    pub dotted: bool,
}

/// One visit to a printed rhythmic column. The anchor identifies visible
/// geometry independently of the notes that happen to sound at this time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackColumn {
    /// Distinguishes multiple printed occurrences of one semantic element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub graphic_id: Option<String>,
    /// Horizontal position in page units for displaced or centered symbols.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub x: Option<f64>,
    pub start_seconds: f64,
    pub element_id: String,
}

/// Browser playback data derived from one immutable render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ScorePlayback {
    pub render_key: ContentHash,
    pub source_hash: ContentHash,
    pub duration_seconds: f64,
    pub parts: Vec<PlaybackPart>,
    pub notes: Vec<PlaybackNote>,
    pub groups: Vec<PlaybackNoteGroup>,
    /// Ordered by performance time, including repeat visits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub columns: Option<Vec<PlaybackColumn>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub beats: Option<Vec<PlaybackBeat>>,
    pub systems: Vec<PlaybackSystemSpan>,
}

/// One rendered staff within a system, in SVG user units.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LayoutStaff {
    pub top: f64,
    pub bot: f64,
    pub x0: f64,
    pub x1: f64,
}

/// One rendered system and its staves.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LayoutSystem {
    pub top: f64,
    pub bot: f64,
    pub bars: usize,
    pub measure_start: Option<u32>,
    pub measure_end: Option<u32>,
    pub staves: Vec<LayoutStaff>,
}

/// Reliability of source-measure mapping for rendered pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "kebab-case")]
pub enum MeasurementCapability {
    None,
    Partial,
    Complete,
}

/// Rendered page structure independent of measure regions.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LayoutPage {
    pub page: u32,
    pub view_box: Option<GeometryBounds>,
    pub staff_space: f64,
    pub systems: Vec<LayoutSystem>,
    pub capability: LocationCapability,
    pub measure_mapping: MeasurementCapability,
    pub reason: Option<String>,
}

/// Page, system and staff structure from one immutable score snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LayoutOutcome {
    pub job_id: JobId,
    pub document_id: DocumentId,
    pub source_hash: ContentHash,
    pub page_count: usize,
    pub system_count: usize,
    pub staff_count: usize,
    pub measure_mapping: MeasurementCapability,
    pub offset: usize,
    pub next_offset: Option<usize>,
    pub pages: Vec<LayoutPage>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LayoutArgs {
    pub job_id: JobId,
    #[serde(default)]
    pub offset: usize,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct EngineHealth {
    pub ok: bool,
    pub build_id: Option<String>,
    pub error: Option<AppError>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeHealth {
    pub ok: bool,
    pub info: Option<RuntimeInfo>,
    pub error: Option<AppError>,
}
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct DoctorReport {
    #[serde(default)]
    pub documentation: Option<DocumentationStatus>,
    pub home: String,
    pub engine: EngineHealth,
    pub runtime: RuntimeHealth,
}
