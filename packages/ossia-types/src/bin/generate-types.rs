use ossia_types::*;
use std::{collections::BTreeMap, path::PathBuf};
use ts_rs::TS;

fn main() {
    let cfg = ts_rs::Config::new().with_large_int("number");
    let mut viewer = BTreeMap::new();
    let mut ui = BTreeMap::new();
    macro_rules! register {
        ($target:ident, $($ty:ty),+ $(,)?) => {
            $($target.insert(<$ty>::ident(&cfg), <$ty>::decl(&cfg));)+
        };
    }
    // The checked-in viewer protocol must stand alone in a Node-only website build.
    register!(
        viewer,
        UnpitchedSound,
        SampleInstrument,
        ScoreSettings,
        AnalysisStatus,
        MeasureRange,
        DocumentId,
        ContentHash,
        SourcePosition,
        SourceSpan,
        Locator,
        LocationCapability,
        ErrorCode,
        AppError,
        RenderFormat,
        Severity,
        EnginePosition,
        Diagnostic,
        ArtifactRef,
        RenderPage,
        FormatError,
        RenderManifest,
        EditFocus,
        Drawing,
        DrawingColor,
        DrawingStroke,
        DrawingPoint,
        Selection,
        AnnotationBox,
        SelectionAnnotation,
        SelectionTarget,
        SelectionRegion,
        SelectionOccurrence,
        GeometryElement,
        RenderReference,
        UiTheme,
        UiLanguage,
        GeometryBounds,
        GeometryRegion,
        GeometryStaff,
        GeometryPage,
        RenderGeometry,
        ScoreComparison,
        MeasureDifference,
        PageDifference,
        PageMark,
        DifferenceKind,
        PianoTremolo,
        NoteExpression,
        PlaybackNote,
        PlaybackPart,
        PlaybackNoteGroup,
        PlaybackColumn,
        PlaybackBeat,
        PlaybackRepeatPass,
        PlaybackSystemSpan,
        ScorePlayback,
        BrowserFailure,
        SampleEncoding,
        BrowserDiagnostic,
        serde_json::Value,
    );
    register!(
        ui,
        ScoreOffer,
        ScoreClaim,
        ScoreChunk,
        ScoreCopyRequest,
        ScoreCopyResult,
        AgentSkillSummary,
        AgentSkillFilter,
        AgentSkillsListArgs,
        AgentSkillReadArgs,
        AgentSkillDetail,
        AgentSkillChange,
        InstrumentFamily,
        PartCriteria,
        PartFilter,
        PartSelection,
        SoundSource,
        SoundStatus,
        SoundAction,
        DocsRequest,
        DocsHit,
        DocsOutcome,
        DocsMatchMode,
        DocumentationStatus,
        DetailLevel,
        ListArgs,
        UpdateMetadataArgs,
        DocumentSummary,
        DocumentPage,
        VersionPage,
        AgentStatus,
        AgentDependencyUpdate,
        DependencyDescriptionKey,
        DependencySettings,
        AgentDocument,
        AgentMusicSummary,
        AgentCheckSummary,
        AgentRender,
        AgentDocumentContext,
        JobOutcome,
        DeleteArgs,
        DocumentIdArgs,
        TrashArgs,
        TrashedDocumentSummary,
        TrashPage,
        PurgedDocument,
        AnalysisSection,
        AnalysisPage,
        WriteSourceArgs,
        WriteSourceOutcome,
        SourceReadStart,
        ReadSourceArgs,
        ReadSourceOutcome,
        SourceEdit,
        SourceWriteChange,
        QuarterTime,
        WrittenEvent,
        SourceAnalysis,
        PerformedNote,
        PerformanceAnalysis,
        MusicReport,
        ExpectedNote,
        TrackExpectation,
        MusicExpectation,
        EvidenceSource,
        EvidenceSection,
        EvidenceSummary,
        EvidenceReport,
        EvidenceArgs,
        EvidencePage,
        EvidenceOutcome,
        ComparisonMode,
        ReferenceExpectation,
        ReferenceMusic,
        ReferenceVerification,
        VerificationStatus,
        VerificationDifferenceKind,
        VerificationDifference,
        Verification,
        CheckResult,
        VersionId,
        EditId,
        JobId,
        SourceSnapshot,
        LocatedRegion,
        InputFormat,
        OmrSourceFormat,
        OssiaOmrProvider,
        OmrJob,
        OmrCapabilities,
        OssiaOmrSettingsChange,
        AudiverisInstallStatus,
        CopisteriaStatus,
        HomrStatus,
        MuscriptorInstallStatus,
        MobimmlPianoStatus,
        BeatThisStatus,
        AudioBundleStatus,
        AudioSeparationModel,
        AudioStem,
        MuscriptorModelStatus,
        MuscriptorVariant,
        RealEsrganVariant,
        RealEsrganModelStatus,
        RealEsrganInstallStatus,
        AudioTranscriptionModel,
        AudiverisLanguage,
        AudiverisLanguageStatus,
        ImportStatus,
        ImportReport,
        EditStatus,
        EditSession,
        DocumentEditState,
        DocumentState,
        VersionOrigin,
        Version,
        JobState,
        Job,
        ImportOutcome,
        CheckOutcome,
        RuntimeInfo,
        AgentUpdate,
        ReadDrawingArgs,
        IndexedDrawingStroke,
        ReadDrawingOutcome,
        DrawingEdit,
        DrawingChange,
        WriteDrawingArgs,
        WriteDrawingOutcome,
        DocumentContext,
        EditActivity,
        EngineHealth,
        RuntimeHealth,
        DoctorReport,
        ManagementSnapshot,
        CustomSkill,
        SkillCategory,
        SkillExampleText,
        SkillExampleFilePreview,
        SkillExampleTurn,
        BuiltinSkillExample,
        BuiltinSkillGroup,
        SkillsSnapshot,
        SkillsChange,
        TrayClickAction,
        StartupAction,
        UiPreferences,
        StorageCacheLimit,
        StorageStatus,
        StorageCleanupReport,
        ManagementPreferences,
        ManagementPreferencesChange,
        UpdateState,
        UpdateSource,
        UpdateChannel,
        UpdateChannelPreference,
        ReleaseNote,
        UpdateNotes,
        UpdateSnapshot,
        LayoutStaff,
        LayoutSystem,
        LayoutPage,
        MeasurementCapability,
        LayoutOutcome,
        RuntimeEvent,
        AudioOptions,
        MusicXmlConverter,
        MidiNotationEngine,
        MidiBeatSource,
        MidiTimeSignature,
        MidiNotation,
        ImportArgs,
        ConvertArgs,
        ContextArgs,
        EditAction,
        EditArgs,
        CheckArgs,
        CommitArgs,
        HistoryArgs,
        DeleteVersionsArgs,
        RestoreArgs,
        OutputSource,
        OutputFormat,
        OutputCrop,
        OutputArgs,
        MusicXmlWarningKind,
        MusicXmlDiagnostic,
        OutputOutcome,
        OutputFile,
        OutputBatchOutcome,
        JobProgress,
        JobAction,
        JobArgs,
        LayoutArgs,
        LocateArgs,
        LocateOutcome,
        EmptyArgs,
        RpcRequest,
        RpcSource,
        RpcResponse,
        InstallMethod,
        AgentState,
        AgentConflict,
        AgentNotice,
        AgentHost,
        AgentIntegration,
        AgentsSnapshot,
        AgentManualIntegration,
        AgentsChange,
        AgentProblem,
        AgentsMutation,
        ManagementScoreSummary,
        ManagementScorePage,
        ManagementScorePreviewArgs,
        ManagementScorePreview,
    );
    let mut text = declarations(&viewer);
    let banks: BTreeMap<_, _> = SampleInstrument::ALL
        .iter()
        .map(|bank| {
            let overrides = SampleInstrument::ALL
                .iter()
                .copied()
                .filter(|&candidate| bank.compatible_with(candidate))
                .collect::<Vec<_>>();
            let overrides = if overrides.len() > 1 {
                overrides
            } else {
                Vec::new()
            };
            (bank.catalog_key(), overrides)
        })
        .collect();
    text.push_str("export const sampleOverrides = ");
    text.push_str(&serde_json::to_string(&banks).unwrap());
    text.push_str(" as const;\n\n");
    let overlaps: BTreeMap<_, _> = SampleInstrument::ALL
        .iter()
        .map(|bank| (bank.catalog_key(), bank.legato_seconds()))
        .collect();
    text.push_str("export const legatoSeconds = ");
    text.push_str(&serde_json::to_string(&overlaps).unwrap());
    text.push_str(" as const;\n\n");
    let check = std::env::args().any(|arg| arg == "--check");
    output("ossia-score-viewer", &text, check);
    if std::env::args().any(|arg| arg == "--viewer-only") {
        return;
    }

    // Preserve the existing UI imports without duplicating the public contracts.
    let mut text = declarations(&ui);
    for name in viewer.keys() {
        text.push_str(&format!(
            "export type {name} = import('@ossia/viewer/protocol').{name};\n"
        ));
    }
    text.push_str("export { sampleOverrides } from '@ossia/viewer/protocol';\n\n");
    let shared_messages: serde_json::Value =
        serde_json::from_str(include_str!("../../resources/i18n.json")).unwrap();
    text.push_str("export const sharedMessages = ");
    text.push_str(&shared_messages.to_string());
    text.push_str(" as const;\n\n");
    output("ui", &text, check);
}

fn declarations(types: &BTreeMap<String, String>) -> String {
    let mut text =
        String::from("// Generated from ossia-types by pnpm generate:types. Do not edit.\n\n");
    for declaration in types.values() {
        text.push_str("export ");
        text.push_str(declaration);
        text.push_str("\n\n");
    }
    text
}

fn output(package: &str, text: &str, check: bool) {
    let text = format!(
        "{}\n",
        text.lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end()
    );
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../packages/{package}/src/generated/protocol.ts"
    ));
    // Concurrent builds must not trigger a Vite reload of an unchanged module.
    if std::fs::read_to_string(&path).ok().as_deref() == Some(&text) {
        return;
    }
    if check {
        eprintln!("{package} protocol types differ; run pnpm generate:types");
        std::process::exit(1);
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}
