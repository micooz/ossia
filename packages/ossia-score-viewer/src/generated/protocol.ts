// Generated from ossia-types by pnpm generate:types. Do not edit.

export type AnalysisStatus = "complete" | "partial" | "unavailable";

export type AnnotationBox = {
/**
 * One-based rendered page containing this marquee fragment.
 */
page: number,
/**
 * Marquee fragment in that page's SVG viewBox coordinates.
 */
bounds: GeometryBounds,
/**
 * Only one fragment per marquee gesture owns the group pin.
 */
pin: boolean, };

export type AppError = { code: ErrorCode, message: string, detail?: JsonValue, };

export type ArtifactRef = {
/**
 * Relative to the artifact root supplied by the caller.
 */
path: string, sha256: ContentHash, bytes: number, };

export type BrowserDiagnostic = { failure: BrowserFailure, format?: SampleEncoding, durationMs?: number, count?: number, cachedCount?: number, unmappedCount?: number, documentId: DocumentId | null, requestId: string | null, };

export type BrowserFailure = "resource-load" | "svg-parse" | "event-stream" | "event-connect" | "event-read" | "event-parse" | "event-oversize" | "event-resync" | "event-recovered" | "snapshot-load" | "audio-context" | "audio-catalog" | "audio-fetch" | "audio-decode" | "playback-load" | "playback-mapping" | "playback-slow" | "audio-init" | "audio-sample";

export type ContentHash = string;

export type Diagnostic = { severity: Severity, message: string, rawPosition: EnginePosition | null, position: SourcePosition | null, };

export type DifferenceKind = "modified" | "leftOnly" | "rightOnly";

export type DocumentId = string;

export type Drawing = { revision: number, strokes: Array<DrawingStroke>, };

export type DrawingColor = "black" | "blue" | "green" | "yellow" | "red";

export type DrawingPoint = { x: number, y: number, };

export type DrawingStroke = { page: number, width: number,
/**
 * Ink color; defaults to black when omitted.
 */
color: DrawingColor, points: Array<DrawingPoint>, };

export type EditFocus = {
/**
 * The score displayed before the intended changes.
 */
sourceHash: ContentHash,
/**
 * Printed staff and measure ranges. An empty list in an active focus covers all pages.
 */
targetMeasures: Array<Locator>, };

export type EnginePosition = {
/**
 * A normalized source name, never the machine's absolute path.
 */
file: string, line: number, column: number, charOffset: number | null, };

export type ErrorCode = "invalid-request" | "invalid-encoding" | "invalid-input" | "not-found" | "conflict" | "edit-busy" | "dirty-workspace" | "stale-selection" | "compile-failed" | "unsupported-source" | "import-confirm-required" | "import-refused" | "cancelled" | "runtime-incompatible" | "storage-error" | "library-busy" | "unauthorized" | "forbidden" | "runtime-unavailable" | "omr-not-configured" | "omr-configuration-invalid";

export type FormatError = { format: RenderFormat, error: AppError, };

export type GeometryBounds = { x0: number, y0: number, x1: number, y1: number, };

export type GeometryElement = { region: SelectionRegion, bounds: GeometryBounds,
/**
 * System containing this occurrence, when its association is unambiguous.
 */
systemIndex: number | null,
/**
 * Local symbols precede spanning symbols during hit testing.
 */
priority: number,
/**
 * Ink hit regions for curves; empty means the element's full bounds.
 */
hitBounds: Array<GeometryBounds>,
/**
 * SVG groups colored on selection. The occurrence’s own graphic comes first,
 * followed by related graphics that may be shared with other occurrences.
 */
graphicIds: Array<string>,
/**
 * Authoritative note-chain and attachment selection, including this target.
 */
linkedTargets: Array<SelectionTarget>, };

export type GeometryPage = { page: number, viewBox: GeometryBounds | null, capability: LocationCapability, reason: string | null, regions: Array<GeometryRegion>, staves?: Array<GeometryStaff>, elements: Array<GeometryElement>, };

export type GeometryRegion = { locator: Locator, systemIndex: number, bounds: GeometryBounds, };

export type GeometryStaff = { systemIndex: number, staffIndex: number, bounds: GeometryBounds, };

export type JsonValue = number | string | boolean | Array<JsonValue> | { [key in string]: JsonValue } | null;

export type LocationCapability = "measure" | "anchor-only" | "none";

export type Locator = { staffIndex: number, measureStart: number, measureEnd: number, voice: string | null, };

export type MeasureDifference = { kind: DifferenceKind, left: MeasureRange, right: MeasureRange, staves: Array<number>, };

export type MeasureRange = { start: number, end: number, };

export type NoteExpression = {
/**
 * Linear amplitude at release relative to the unmodified attack.
 */
endGain: number,
/**
 * The next pitch in this voice continues the same slur.
 */
legato: boolean, };

export type PageDifference = { kind: DifferenceKind, elementKind: string, left: PageMark | null, right: PageMark | null, measureIndex: number | null, };

export type PageMark = { page: number, bounds: GeometryBounds, };

export type PianoTremolo = {
/**
 * Linear gain relative to the MIDI velocity layer.
 */
gain: number,
/**
 * Skip the hammer transient on resonant strokes, in playback seconds.
 */
offsetSeconds: number,
/**
 * Ramp into a sample started inside its waveform.
 */
fadeSeconds: number, };

export type PlaybackBeat = { startSeconds: number, bpm: number,
/**
 * Zero-based pulse within the bar, including missing beats of a pickup.
 */
index: number, count: number, denominator: number, dotted: boolean, };

export type PlaybackColumn = {
/**
 * Distinguishes multiple printed occurrences of one semantic element.
 */
graphicId?: string,
/**
 * Horizontal position in page units for displaced or centered symbols.
 */
x?: number, startSeconds: number, elementId: string, };

export type PlaybackNote = {
/**
 * Applied only by sustained instruments during score playback.
 */
expression?: NoteExpression,
/**
 * Delay the piano attack without moving the release, except in strict practice.
 */
pianoDelaySeconds?: number,
/**
 * Linear gain for piano accompaniment during score playback only.
 */
pianoBalanceGain?: number,
/**
 * Present only for piano strokes matched to a LilyPond tremolo.
 */
tremolo?: PianoTremolo,
/**
 * For unpitched sounds, pitch is a trigger key.
 */
unpitched?: UnpitchedSound,
/**
 * Playback velocity including shared piano dynamics. The source MIDI remains unchanged.
 */
velocity?: number, pitch: number, startSeconds: number, durationSeconds: number, partId: string, instrument: SampleInstrument,
/**
 * Printed notehead that owns this ornament attack.
 */
ornamentAnchor?: string, };

export type PlaybackNoteGroup = { elementIds: Array<string>, pitches: Array<number>, staffIndex: number | null, voice: string | null, startSeconds: number | null, durationSeconds: number | null,
/**
 * Display time for this printed head when a grace note and its beat need separate steps.
 */
playheadSeconds?: number, partId: string | null, };

export type PlaybackPart = {
/**
 * Melodic program at the first attack. The sample bank may be a substitute.
 */
midiProgram?: number, id: string, name: string, instrument: SampleInstrument, };

export type PlaybackRepeatPass = {
/**
 * First printed bar of this section, including on later visits.
 */
startMeasure: number,
/**
 * One-based visit within the enclosing pass.
 */
pass: number, count: number, };

export type PlaybackSystemSpan = {
/**
 * Active repeat sections, outermost first. Omitted outside repeats.
 */
repeatPasses?: Array<PlaybackRepeatPass>, page: number, systemIndex: number, measureStart: number, measureEnd: number, startSeconds: number, endSeconds: number, x0: number, x1: number, y0: number, y1: number, };

export type RenderFormat = "svg" | "pdf" | "midi";

export type RenderGeometry = { renderKey: ContentHash, sourceHash: ContentHash, pages: Array<GeometryPage>, };

export type RenderManifest = { sourceHash: ContentHash, engineBuildId: string, optionsHash: ContentHash, pages: Array<RenderPage>, pdf: ArtifactRef | null, midi: ArtifactRef | null, diagnostics: Array<Diagnostic>, formatErrors: Array<FormatError>, };

export type RenderPage = { page: number,
/**
 * Relative to the artifact root supplied by the caller.
 */
path: string, sha256: ContentHash, bytes: number, };

export type RenderReference = { renderKey: ContentHash, manifest: RenderManifest, };

export type Reverb = "practiceRoom" | "recitalHall" | "concertHall" | "church";

export type SampleEncoding = "ogg" | "mp3";

export type SampleInstrument = "piano" | "guitar" | "ukulele" | "harp" | "violin" | "viola" | "cello" | "contrabass" | "strings" | "piccolo" | "flute" | "oboe" | "clarinet" | "bassoon" | "horn" | "trumpet" | "trombone" | "tuba" | "celesta" | "timpani" | "glockenspiel" | "xylophone" | "marimba" | "vibraphone" | "tubularbells" | "drums" | "erhu" | "guzheng";

export type ScoreComparison = { leftKey: ContentHash, rightKey: ContentHash, status: AnalysisStatus, differences: Array<MeasureDifference>, pageDifferences: Array<PageDifference>, };

export type ScoreMarks = { annotations: Array<SelectionAnnotation>, strokes: Array<DrawingStroke>, };

export type ScorePlayback = { renderKey: ContentHash, sourceHash: ContentHash, durationSeconds: number, parts: Array<PlaybackPart>, notes: Array<PlaybackNote>, groups: Array<PlaybackNoteGroup>,
/**
 * Ordered by performance time, including repeat visits.
 */
columns?: Array<PlaybackColumn>, beats?: Array<PlaybackBeat>, systems: Array<PlaybackSystemSpan>, };

export type ScoreSettings = { revision: number, instruments: { [key in string]: SampleInstrument },
/**
 * Optional late reverberation for score playback and WAV output.
 */
reverb?: Reverb, };

export type Selection = { documentId: DocumentId, sourceHash: ContentHash, targets: Array<SelectionTarget>, annotations: Array<SelectionAnnotation>, };

export type SelectionAnnotation = {
/**
 * Client-generated identity used while editing or deleting the whole group.
 */
id: string,
/**
 * User-authored change request shown by the numbered pins.
 */
text: string,
/**
 * Primary score objects clicked for this annotation group.
 */
targets: Array<SelectionTarget>,
/**
 * Persisted marquee rectangles; empty means the group uses per-target pins.
 */
boxes: Array<AnnotationBox>, };

export type SelectionOccurrence = { page: number, staffIndex: number | null, bounds: GeometryBounds, };

export type SelectionRegion = { target: SelectionTarget, label: string, elementKind: string | null, spans: Array<SourceSpan>, insertionAnchor: SourceSpan | null, staffIndex: number | null, voice: string | null, reason: string | null, occurrences: Array<SelectionOccurrence>, };

export type SelectionTarget = { "kind": "measure", locator: Locator, } | { "kind": "element", elementId: string, };

export type Severity = "info" | "warning" | "error";

export type SourcePosition = { byte: number,
/**
 * One-based line and Unicode scalar column, including a retained BOM or CR.
 */
line: number, column: number, };

export type SourceSpan = {
/**
 * Half-open byte range. Consumers must validate it against the same source snapshot.
 */
byteStart: number, byteEnd: number, start: SourcePosition, end: SourcePosition, };

export type UiLanguage = "en-US" | "zh-CN";

export type UiTheme = "system" | "light" | "dark";

export type UnpitchedSound = { id: string, name: string, nameZh?: string, };

export type WavReverb = "off" | Reverb;

export const sampleOverrides = {"bassoon":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"celesta":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"cello":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"clarinet":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"contrabass":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"drums":[],"erhu":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"flute":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"glockenspiel":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"guitar":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"guzheng":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"harp":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"horn":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"marimba":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"oboe":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"piano":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"piccolo":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"strings":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"timpani":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"trombone":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"trumpet":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"tuba":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"tubularbells":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"ukulele":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"vibraphone":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"viola":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"violin":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"],"xylophone":["piano","guitar","ukulele","harp","violin","viola","cello","contrabass","strings","piccolo","flute","oboe","clarinet","bassoon","horn","trumpet","trombone","tuba","celesta","timpani","glockenspiel","xylophone","marimba","vibraphone","tubularbells","erhu","guzheng"]} as const;

export const legatoSeconds = {"bassoon":0.018,"celesta":0.0,"cello":0.038,"clarinet":0.018,"contrabass":0.038,"drums":0.0,"erhu":0.038,"flute":0.018,"glockenspiel":0.0,"guitar":0.0,"guzheng":0.0,"harp":0.0,"horn":0.026,"marimba":0.0,"oboe":0.018,"piano":0.0,"piccolo":0.018,"strings":0.038,"timpani":0.0,"trombone":0.026,"trumpet":0.026,"tuba":0.026,"tubularbells":0.0,"ukulele":0.0,"vibraphone":0.0,"viola":0.038,"violin":0.038,"xylophone":0.0} as const;

export const reverbPresets = [["practiceRoom",[0.55,0.141254]],["recitalHall",[1.2,0.268609]],["concertHall",[1.9,0.419005]],["church",[3.2,0.73278]]] as const;

export const packageLimits = {"annotations":2048,"archive":2147483648,"points":100000,"record":67108864,"source":16777216,"strokes":100000,"targets":4096,"text":65536,"websiteArchive":18874368,"websiteManifest":1048576} as const;
