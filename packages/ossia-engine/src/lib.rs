#![doc = include_str!("../README.md")]
mod audio;
pub use audio::render_wav;
mod cache;
mod compile;
mod ossia_notation;
pub use compile::render_options_hash;
pub use ossia_notation::synthesize as render_beat_input;
mod diagnostics;
mod duet_notation;
mod musicxml;
pub use ossia_ly2xml::ExportResult as MusicXmlExport;
mod musicxml_direct;
mod musicxml_overlap;
pub use musicxml_direct::run_worker as run_musicxml_worker;
mod mxl;
mod pdf;
mod process;
mod raster;
mod resources;
mod source;
mod verify;

pub use ossia_types::*;
pub use pdf::{overlay_pdf_drawing, protect_pdf, select_pdf_pages};
use process::{executable_path, run, tool_path, Scratch};
pub use process::{Cancellation, RunContext};
use resources::{resource_files, Inventory, Target};
use serde::Serialize;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub(crate) fn failure(reason: &str, message: &str) -> AppError {
    AppError {
        code: ErrorCode::CompileFailed,
        message: message.into(),
        detail: Some(serde_json::json!({"reason":reason})),
    }
}
pub(crate) fn io_error(error: std::io::Error) -> AppError {
    failure(
        &format!("io-{:?}", error.kind()),
        "engine resource or artifact I/O failed",
    )
}

#[derive(Clone, Debug)]
pub struct Engine {
    root: PathBuf,
    scratch_root: PathBuf,
    log_root: Option<PathBuf>,
    version: String,
    target: Target,
    audio_root: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompileOptions {
    pub formats: Vec<RenderFormat>,
    pub point_and_click: bool,
}
impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            formats: vec![RenderFormat::Svg],
            point_and_click: true,
        }
    }
}

/// Options for MusicXML conversion.
#[derive(Debug, Clone, Copy, Default)]
pub struct ConvertOptions {
    /// Discard imported page layout and break information.
    pub ignore_page_layout: bool,
    /// Let LilyPond infer beams when the recognition model does not supply them.
    pub infer_beaming: bool,
}

#[derive(Default)]
struct ConversionSettings<'a> {
    options: ConvertOptions,
    performance_audio: Option<&'a [u8]>,
    migrate_lilypond: bool,
}

pub fn host_target() -> Result<&'static str, AppError> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("darwin-arm64"),
        ("macos", "x86_64") => Ok("darwin-x86_64"),
        ("windows", "x86_64") => Ok("mingw-x86_64"),
        // Ubuntu CI runs score verification with the locked Linux engine.
        ("linux", "x86_64") => Ok("linux-x86_64"),
        _ => Err(AppError::new(
            ErrorCode::RuntimeIncompatible,
            "unsupported engine target",
        )),
    }
}

impl Engine {
    /// Verifies prepared, immutable resources and runs native converter/version and SVG smoke probes.
    pub fn verify(
        root: &Path,
        scratch_root: &Path,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        Self::verify_with_log_root(root, scratch_root, None, context)
    }

    /// Verify resources and tool versions on every backend start. Reuse a successful
    /// SVG probe in the private runtime directory while the engine stays unchanged.
    pub fn verify_for_startup(
        root: &Path,
        run_root: &Path,
        log_root: Option<PathBuf>,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        Self::verify_inner(
            root,
            &run_root.join("scratch"),
            log_root,
            Some(&run_root.join("engine-svg.sha256")),
            context,
        )
    }

    /// Verify the engine and place temporary process logs in the supplied directory.
    pub fn verify_with_log_root(
        root: &Path,
        scratch_root: &Path,
        log_root: Option<PathBuf>,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        Self::verify_inner(root, scratch_root, log_root, None, context)
    }

    fn verify_inner(
        root: &Path,
        scratch_root: &Path,
        log_root: Option<PathBuf>,
        svg_marker: Option<&Path>,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        context.check()?;
        let lock = resources::load_lock()?;
        if lock.schema_version != 1 || lock.version != ossia_convert_ly::TARGET {
            return Err(failure("engine-lock", "unsupported engine lock"));
        }
        let target_name = host_target()?;
        let target = lock
            .targets
            .get(target_name)
            .ok_or_else(|| failure("target", "engine target is not locked"))?
            .clone();
        let archive = target.archive.as_ref().ok_or_else(|| {
            AppError::new(
                ErrorCode::RuntimeIncompatible,
                "engine target has not been built and locked",
            )
        })?;
        let root = root.canonicalize().map_err(io_error)?;
        let inventory_bytes =
            fs::read(cache::confined(&root, "resources.json")?).map_err(io_error)?;
        let inventory: Inventory = serde_json::from_slice(&inventory_bytes).map_err(|_| {
            failure(
                "integrity",
                "invalid engine resource inventory; prepare the engine again",
            )
        })?;
        if inventory.schema_version != 1
            || inventory.target != target_name
            || inventory.engine_build_id != target.engine_build_id
            || inventory.archive_sha256 != archive.sha256
        {
            return Err(failure(
                "integrity",
                "engine resources do not match the locked build",
            ));
        }
        let paths = verify::resources(&root, &inventory.files, context)?;
        let mut actual = BTreeSet::new();
        resource_files(&root, &root, &mut actual)?;
        if actual != paths {
            return Err(failure(
                "integrity",
                "engine resource inventory is incomplete",
            ));
        }
        for required in &target.required_directories {
            let path = cache::confined(&root, required)?;
            if !path.is_dir() || fs::read_dir(path).map_err(io_error)?.next().is_none() {
                return Err(failure(
                    "missing-resource",
                    "engine dependency directory is missing or empty",
                ));
            }
        }
        for name in ["lilypond", "musicxml2ly"] {
            let tool = target
                .tools
                .get(name)
                .ok_or_else(|| failure("missing-tool", "engine tool is not declared"))?;
            tool_path(&root, &tool.program)?;
            for arg in &tool.args {
                tool_path(&root, arg)?;
            }
        }
        fs::create_dir_all(scratch_root).map_err(io_error)?;
        let scratch_root = executable_path(&scratch_root.canonicalize().map_err(io_error)?);
        let engine = Self {
            root,
            scratch_root,
            log_root,
            version: lock.version,
            target,
            audio_root: None,
        };
        verify::probes(&engine, context, svg_marker, &inventory_bytes)?;
        Ok(engine)
    }
    /// Configure the shared audio resource directory used for WAV export.
    pub fn with_audio_root(mut self, root: PathBuf) -> Self {
        self.audio_root = Some(root);
        self
    }

    /// Render audio using the configured shared resource directory.
    pub fn render_wav(
        &self,
        playback: &ScorePlayback,
        context: &RunContext,
    ) -> Result<Vec<u8>, AppError> {
        let root = self
            .audio_root
            .as_deref()
            .ok_or_else(|| AppError::invalid("audio resource directory is not configured"))?;
        audio::render_wav(playback, root, context)
    }
    /// `resources` is resolved by the executable/bundle owner, never from the process cwd.
    pub fn from_resources(
        resources: &Path,
        scratch_root: &Path,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        Ok(
            Self::verify(&resources.join("engine"), scratch_root, context)?
                .with_audio_root(resources.join("ui/audio")),
        )
    }
    pub fn build_id(&self) -> &str {
        &self.target.engine_build_id
    }
    fn run(
        &self,
        name: &str,
        args: &[&str],
        scratch: &Scratch,
        context: &RunContext,
    ) -> Result<process::Output, AppError> {
        let tool = &self.target.tools[name];
        let prefix: Vec<_> = tool
            .args
            .iter()
            .map(|arg| {
                cache::confined(&self.root, arg)
                    .map(|p| executable_path(&p).to_string_lossy().into_owned())
            })
            .collect::<Result<_, _>>()?;
        run(
            &tool_path(&self.root, &tool.program)?,
            &prefix,
            args,
            scratch,
            self.log_root.as_deref(),
            context,
        )
    }

    pub fn convert(
        &self,
        input: &[u8],
        format: InputFormat,
        confirmation: Option<&ContentHash>,
        context: &RunContext,
    ) -> Result<ImportReport, AppError> {
        self.convert_with_options(
            input,
            format,
            confirmation,
            context,
            ConvertOptions::default(),
        )
    }

    /// Migrate a LilyPond input in memory and return the candidate without publishing it.
    pub fn migrate_lilypond(
        &self,
        input: &[u8],
        context: &RunContext,
    ) -> Result<ImportReport, AppError> {
        self.convert_input(
            input,
            InputFormat::Ly,
            None,
            context,
            ConversionSettings {
                migrate_lilypond: true,
                ..Default::default()
            },
        )
    }

    /// Convert with options that do not affect LilyPond or MIDI inputs.
    pub fn convert_with_options(
        &self,
        input: &[u8],
        format: InputFormat,
        confirmation: Option<&ContentHash>,
        context: &RunContext,
        options: ConvertOptions,
    ) -> Result<ImportReport, AppError> {
        self.convert_input(
            input,
            format,
            confirmation,
            context,
            ConversionSettings {
                options,
                ..Default::default()
            },
        )
    }

    /// Convert transcribed MIDI using the original recording for beat detection.
    pub fn convert_performance_midi(
        &self,
        midi: &[u8],
        wav: &[u8],
        context: &RunContext,
    ) -> Result<ImportReport, AppError> {
        self.convert_input(
            midi,
            InputFormat::Midi,
            None,
            context,
            ConversionSettings {
                performance_audio: Some(wav),
                ..Default::default()
            },
        )
    }

    fn convert_input(
        &self,
        input: &[u8],
        format: InputFormat,
        confirmation: Option<&ContentHash>,
        context: &RunContext,
        settings: ConversionSettings<'_>,
    ) -> Result<ImportReport, AppError> {
        let ConversionSettings {
            options,
            performance_audio,
            migrate_lilypond,
        } = settings;
        context.check()?;
        if let Some(notation) = &context.midi_notation {
            notation.validate()?;
        }
        let input_hash = ContentHash::of(input);
        let mut losses = Vec::new();
        let mut blocking = Vec::new();
        let mut diagnostics = Vec::new();
        let mut musicxml_converter = None;
        let mut models_used = Vec::new();
        let mut lilypond_version = None;
        let text = match format {
            InputFormat::Ly => {
                let source = std::str::from_utf8(input).map_err(|_| {
                    AppError::new(ErrorCode::InvalidEncoding, "LilyPond source must be UTF-8")
                })?;
                match source::check_version(source, &self.version) {
                    Err(reason) if migrate_lilypond => return Err(AppError::invalid(reason)),
                    Err(reason) => {
                        blocking.push(reason);
                        source.to_owned()
                    }
                    Ok((version, value)) if !migrate_lilypond && version >= [2, 24, 0] => {
                        lilypond_version = Some(value);
                        source.to_owned()
                    }
                    Ok(_) => {
                        // Keep the original bytes for hashing and confirmation. Only the
                        // candidate goes through validation, indexing and rendering.
                        let migration = ossia_convert_ly::migrate_with_cancel(source, || {
                            context.check().is_err()
                        });
                        context.check()?;
                        let migration = migration.map_err(AppError::invalid)?;
                        for message in migration.warnings {
                            losses.push(message.clone());
                            diagnostics.push(Diagnostic {
                                severity: Severity::Warning,
                                message,
                                raw_position: None,
                                position: None,
                            });
                        }
                        if let Some(message) = migration.failure {
                            blocking.push(message.clone());
                            diagnostics.push(Diagnostic {
                                severity: Severity::Error,
                                message,
                                raw_position: None,
                                position: None,
                            });
                        }
                        lilypond_version = Some(migration.version);
                        migration.source
                    }
                }
            }
            InputFormat::MusicXml | InputFormat::Mxl | InputFormat::Midi => {
                let midi = (format == InputFormat::Midi)
                    .then(|| ossia_score::parse_midi(input))
                    .transpose()?;
                let extracted = if format == InputFormat::Mxl {
                    Some(mxl::extract(input)?)
                } else {
                    None
                };
                let scratch = Scratch::new(&self.scratch_root)?;
                let mut notation_instrument = None;
                let mut notation_tempos = None;
                let mut lead_in_ms = 0;
                let midi_xml = if let Some(midi) = midi {
                    if midi.format > 1
                        || !matches!(midi.division, ossia_score::MidiDivision::Ppqn { .. })
                    {
                        return Err(AppError::invalid(
                                    "automatic notation requires format 0 or 1 MIDI with ticks-per-quarter timing",
                                ));
                    }
                    let engine = context
                        .midi_notation
                        .as_ref()
                        .map(|n| n.engine)
                        .unwrap_or_default();
                    match engine {
                        MidiNotationEngine::Ossia => {
                            let result = ossia_notation::convert(
                                input,
                                performance_audio,
                                self.audio_root.as_deref(),
                                &scratch,
                                context,
                            )?;
                            models_used.extend(result.models_used);
                            lead_in_ms = result.lead_in_ms;
                            notation_instrument = Some((result.instruments, result.pedal));
                            notation_tempos = Some(result.tempos);
                            losses.extend(result.losses);
                            Some(result.xml)
                        }
                        MidiNotationEngine::Duet => {
                            let result = duet_notation::convert(input, &scratch, context)?;
                            lead_in_ms = result.lead_in_ms;
                            models_used.push("duet".into());
                            // A single attack has no inter-onset interval. Use the
                            // MIDI initial tempo (500,000 µs/quarter if absent).
                            let mut tempos = result.tempos;
                            if tempos.is_empty() {
                                let micros = midi
                                    .tempos
                                    .first()
                                    .filter(|t| t.tick == 0)
                                    .map_or(500_000, |t| t.microseconds_per_quarter);
                                tempos.push((0, 60_000_000.0 / f64::from(micros)));
                            }
                            notation_tempos = Some(tempos);
                            losses.extend(result.losses);
                            Some(result.xml)
                        }
                    }
                } else {
                    None
                };
                let converter = context.musicxml_converter.unwrap_or_default();
                musicxml_converter = Some(converter);
                let direct_musicxml = converter == MusicXmlConverter::Ossia;
                let xml = midi_xml
                    .as_deref()
                    .or(extracted.as_deref())
                    .unwrap_or(input);
                // Preflight and source-path removal must see the same Unicode
                // document as the worker, including for compressed scores.
                let decoded;
                let xml = if direct_musicxml {
                    decoded = musicxml_direct::decode_input(xml)?;
                    decoded.as_bytes()
                } else {
                    xml
                };
                let input = source::strip_musicxml_source_paths(xml);
                let overfull = musicxml_direct::overfull_measures(&input, context)?;
                if !overfull.is_empty() {
                    let shown = overfull
                        .iter()
                        .take(8)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ");
                    losses.push(format!(
                        "MusicXML measures exceed the time signature ({shown}); timing and page layout may be incorrect"
                    ));
                }
                if direct_musicxml {
                    let overlaps = musicxml_overlap::overlapping_notes(&input, context)?;
                    if !overlaps.is_empty() {
                        losses.push(format!("Overlapping notes of the same pitch on one staff may have incorrect MIDI durations (measures: {})", overlaps.join(", ")));
                    }
                    if !overfull.is_empty() {
                        losses.push("Overfull measures may use hidden temporary time signatures and padding to align the staves and playback; correct their rhythm when proofreading".into());
                    }
                    let features = musicxml_direct::unsupported_features(&input, context)?;
                    if !features.is_empty() {
                        losses.push(format!(
                            "The Ossia MusicXML converter may not fully preserve: {}",
                            features.join(", ")
                        ));
                    }
                }
                let (tool, name, conversion_format) =
                    ("musicxml2ly", "input.musicxml", InputFormat::MusicXml);
                fs::write(scratch.path().join(name), &input).map_err(io_error)?;
                let mut args = vec!["-o", "converted.ly"];
                if options.ignore_page_layout
                    && matches!(format, InputFormat::MusicXml | InputFormat::Mxl)
                {
                    args.push("--npl");
                }
                if options.infer_beaming {
                    args.push("--nb");
                }
                args.push(name);
                let output = if direct_musicxml {
                    let executable = std::env::current_exe().map_err(io_error)?;
                    let mut worker_args = vec!["__musicxml_worker"];
                    if options.ignore_page_layout {
                        worker_args.push("--ignore-page-layout");
                    }
                    process::run(
                        &executable,
                        &[],
                        &worker_args,
                        &scratch,
                        self.log_root.as_deref(),
                        context,
                    )?
                } else {
                    self.run(tool, &args, &scratch, context)?
                };
                diagnostics =
                    diagnostics::parse(&output.log, scratch.path(), &self.root, None, None);
                for line in output.log.lines() {
                    context.check()?;
                    let lower = line.to_lowercase();
                    if [
                        "warning",
                        "error",
                        "not supported",
                        "ignoring",
                        "skipping element",
                        "unknown",
                    ]
                    .iter()
                    .any(|s| lower.contains(s))
                    {
                        losses.push(diagnostics::redact(line, scratch.path(), &self.root));
                    }
                }
                if !output.success {
                    blocking.push("converter failed".into());
                }
                match fs::read_to_string(scratch.path().join("converted.ly")) {
                    Ok(text) => {
                        let text = if direct_musicxml {
                            text
                        } else {
                            source::normalize_conversion(&text, scratch.path(), conversion_format)?
                        };
                        let text = if let Some((instruments, pedal)) = notation_instrument {
                            ossia_notation::set_instruments_and_pedal(text, &instruments, &pedal)?
                        } else {
                            text
                        };
                        let text = if let Some(tempos) = notation_tempos.as_deref() {
                            ossia_notation::set_playback_tempos(text, tempos, lead_in_ms)?
                        } else {
                            text
                        };
                        text
                    }
                    Err(_) if !output.success => String::new(),
                    Err(_) => {
                        blocking.push("converter produced no valid UTF-8 source".into());
                        String::new()
                    }
                }
            }
            InputFormat::Wav
            | InputFormat::Pdf
            | InputFormat::Png
            | InputFormat::Jpeg
            | InputFormat::Tiff => {
                return Err(AppError::unsupported(
                    "PDF and image imports require the remote OMR engine backend",
                ));
            }
        };
        if !text.is_empty() {
            source::validate(&text, &self.root, &self.version)?;
        } else {
            blocking.push("empty input or converted source".into());
        }
        let index = ossia_score::build_index(&text);
        if (musicxml_converter == Some(MusicXmlConverter::Ossia) || format == InputFormat::Midi)
            && index.measure_count().is_err()
            && ossia_score::tokenize(&text).iter().any(|token| {
                matches!(
                    token.kind,
                    ossia_score::TokenKind::Note | ossia_score::TokenKind::Drum
                )
            })
        {
            losses.push("The converted source cannot yet be indexed by voice or measure; score editing and navigation may be limited".into());
        }
        losses.sort();
        losses.dedup();
        blocking.sort();
        blocking.dedup();
        let status = if !blocking.is_empty() {
            ImportStatus::Refused
        } else if !losses.is_empty() {
            ImportStatus::NeedsConfirmation
        } else {
            ImportStatus::Clean
        };
        let source_hash = (!text.is_empty()).then(|| ContentHash::of(text.as_bytes()));
        let token = if status == ImportStatus::NeedsConfirmation {
            Some(ContentHash::of(
                &serde_json::to_vec(&(
                    &input_hash,
                    self.build_id(),
                    &context.midi_notation,
                    &musicxml_converter,
                    &source_hash,
                    &losses,
                ))
                .unwrap(),
            ))
        } else {
            None
        };
        if let Some(supplied) = confirmation {
            if status == ImportStatus::Refused {
                return Err(AppError::new(
                    ErrorCode::ImportRefused,
                    "blocking conversion errors cannot be confirmed",
                ));
            }
            if token.as_ref() != Some(supplied) {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "import confirmation does not match this input and loss report",
                ));
            }
        }
        let (measures, measure_count_reason) = match index.measure_count() {
            Ok(count) => (Some(count), None),
            Err(reason) => (None, Some(reason)),
        };
        Ok(ImportReport {
            model_service: None,
            musicxml_converter,
            midi_notation: (format == InputFormat::Midi)
                .then(|| context.midi_notation.clone())
                .flatten(),
            models_used: Some(models_used),
            status,
            input_hash,
            engine_build_id: self.build_id().into(),
            omr_source: None,
            audio_original: None,
            audio_source: None,
            audio_source_format: None,
            audio_model: None,
            source: (!text.is_empty()).then_some(text),
            source_hash,
            lilypond_version,
            playback_error: None,
            confirmed: token.is_some() && confirmation == token.as_ref(),
            confirmation: token,
            measures,
            measure_count_reason,
            voices: index.voices.len(),
            note_events: ossia_score::tokenize(index.source())
                .iter()
                .filter(|t| {
                    matches!(
                        t.kind,
                        ossia_score::TokenKind::Note | ossia_score::TokenKind::Drum
                    )
                })
                .count(),
            losses,
            blocking,
            diagnostics,
        })
    }
}
