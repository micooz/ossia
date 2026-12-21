use super::omr;
use crate::{invalid, Result};
use ossia_engine::{CompileOptions, ConvertOptions, Engine, RunContext};
use ossia_library::EngineBackend;
use ossia_types::*;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

/// Routes score conversion between the local engine and transcription services.
///
/// Rendering, rasterization and audio generation always delegate to the local engine.
pub(crate) struct RuntimeEngine {
    engine: Engine,
    home: PathBuf,
    build_id: String,
    audio_root: Option<PathBuf>,
}

impl RuntimeEngine {
    pub fn new(engine: Engine, home: PathBuf, audio_root: Option<PathBuf>) -> Self {
        let build_id = format!("{}+omr.1", engine.build_id());
        let engine = match &audio_root {
            Some(root) => engine.with_audio_root(root.clone()),
            None => engine,
        };
        Self {
            engine,
            home,
            build_id,
            audio_root,
        }
    }

    fn report(
        &self,
        mut report: ImportReport,
        input: &[u8],
        confirmation: Option<&ContentHash>,
        diagnostics: Vec<Diagnostic>,
        context: &RunContext,
    ) -> Result<ImportReport> {
        report.input_hash = ContentHash::of(input);
        report.engine_build_id = self.build_id.clone();
        report.model_service.clone_from(&context.model_service);
        report.midi_notation.clone_from(&context.midi_notation);
        if report.status == ImportStatus::Refused && confirmation.is_some() {
            return Err(AppError::new(
                ErrorCode::ImportRefused,
                "blocking conversion errors cannot be confirmed",
            ));
        }
        let token = if report.status == ImportStatus::NeedsConfirmation {
            let payload = if let Some(model) = &report.audio_model {
                serde_json::to_vec(&(
                    &report.input_hash,
                    &self.build_id,
                    &context.model_service,
                    &context.midi_notation,
                    &report.musicxml_converter,
                    &report.source_hash,
                    &report.losses,
                    model,
                ))
            } else {
                serde_json::to_vec(&(
                    &report.input_hash,
                    &self.build_id,
                    &context.model_service,
                    &context.midi_notation,
                    &report.musicxml_converter,
                    &report.source_hash,
                    &report.losses,
                ))
            };
            Some(ContentHash::of(&payload.map_err(|error| {
                invalid(format!("cannot encode import confirmation: {error}"))
            })?))
        } else {
            None
        };
        if let Some(supplied) = confirmation {
            if token.as_ref() != Some(supplied) {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "import confirmation does not match this input and loss report",
                ));
            }
        }
        report.confirmed = token.is_some() && confirmation == token.as_ref();
        report.confirmation = token;
        let mut seen = report
            .diagnostics
            .iter()
            .map(|diagnostic| {
                (
                    format!("{:?}", diagnostic.severity),
                    diagnostic.message.clone(),
                )
            })
            .collect::<HashSet<_>>();
        for diagnostic in diagnostics {
            if seen.insert((
                format!("{:?}", diagnostic.severity),
                diagnostic.message.clone(),
            )) {
                report.diagnostics.push(diagnostic);
            }
        }
        if report.diagnostics.len() > 128 {
            report.diagnostics.truncate(128);
        }
        Ok(report)
    }
}

impl EngineBackend for RuntimeEngine {
    fn render_musicxml(
        &self,
        snapshot: &SourceSnapshot,
        context: &RunContext,
        omit_unpaired_slurs: bool,
    ) -> Result<ossia_engine::MusicXmlExport> {
        self.engine
            .export_musicxml_report(snapshot, context, omit_unpaired_slurs)
    }

    fn migrate_lilypond(&self, input: &[u8], context: &RunContext) -> Result<ImportReport> {
        let report = self.engine.migrate_lilypond(input, context)?;
        self.report(report, input, None, Vec::new(), context)
    }
    fn render_wav(&self, playback: &ScorePlayback, context: &RunContext) -> Result<Vec<u8>> {
        let root = self.audio_root.as_deref().ok_or_else(|| {
            invalid("WAV export requires a static UI directory containing audio samples")
        })?;
        let mut context = context.clone();
        let _sounds = crate::sounds::attach(
            &self.home,
            &mut context,
            playback.notes.iter().map(|note| note.instrument),
            false,
        )?;
        ossia_engine::render_wav(playback, root, &context)
    }

    fn rasterize_svg(
        &self,
        svg: &[u8],
        width: u32,
        root: &Path,
        context: &RunContext,
    ) -> Result<ArtifactRef> {
        self.engine.rasterize_svg(svg, width, root, context)
    }

    fn rasterize_svg_with_options(
        &self,
        svg: &[u8],
        width: u32,
        quality: Option<u8>,
        transparent: bool,
        root: &Path,
        context: &RunContext,
    ) -> Result<ArtifactRef> {
        self.engine
            .rasterize_svg_with_options(svg, width, quality, transparent, root, context)
    }

    fn build_id(&self) -> &str {
        &self.build_id
    }

    fn convert(
        &self,
        input: &[u8],
        format: InputFormat,
        confirmation: Option<&ContentHash>,
        context: &RunContext,
    ) -> Result<ImportReport> {
        let duet_selected = (format == InputFormat::Midi || format.is_audio())
            && context
                .midi_notation
                .as_ref()
                .is_some_and(|options| options.engine == MidiNotationEngine::Duet);
        let _duet_lease = if duet_selected {
            Some(crate::model_lease::shared(&self.home, "duet").map_err(crate::storage)?)
        } else {
            None
        };
        let _beat_lease = if (format == InputFormat::Midi || format.is_audio())
            && !duet_selected
            && context
                .midi_notation
                .as_ref()
                .and_then(|options| options.beat_source)
                .unwrap_or_default()
                != MidiBeatSource::Midi
        {
            Some(crate::model_lease::shared(&self.home, "beat-this").map_err(crate::storage)?)
        } else {
            None
        };
        let _sounds;
        let mut automatic_context;
        let context =
            if format == InputFormat::Midi || format.is_audio() {
                automatic_context = context.clone();
                if duet_selected {
                    if !crate::preferences::load(&self.home)?.duet_enabled
                        || !crate::duet::installed_release(&self.home).is_some_and(|release| {
                            crate::dependency_updates::duet_error(&self.home, release).is_none()
                        })
                    {
                        return Err(AppError::new(
                            ErrorCode::RuntimeUnavailable,
                            "DuET must be enabled and downloaded before use",
                        ));
                    }
                    automatic_context.duet_model_dir = Some(crate::duet::model_dir(&self.home));
                }
                let source = context
                    .midi_notation
                    .as_ref()
                    .and_then(|n| n.beat_source)
                    .unwrap_or_default();
                let available = !duet_selected
                    && source != MidiBeatSource::Midi
                    && crate::preferences::load(&self.home)?.beat_this_enabled
                    && crate::beat_this::installed_release(&self.home).is_some_and(|release| {
                        crate::dependency_updates::beat_this_error(&self.home, release).is_none()
                    });
                if available {
                    if format == InputFormat::Midi {
                        _sounds = crate::sounds::attach(
                            &self.home,
                            &mut automatic_context,
                            SampleInstrument::ALL.iter().copied(),
                            false,
                        )?;
                    }
                    automatic_context.beat_this_model_dir =
                        Some(crate::beat_this::model_dir(&self.home));
                } else {
                    automatic_context.beat_this_model_dir = None;
                    if !duet_selected && source == MidiBeatSource::BeatThis {
                        return Err(AppError::new(ErrorCode::RuntimeUnavailable,
                        "Beat This! must be enabled and downloaded for the selected beat source"));
                    }
                }
                &automatic_context
            } else {
                context
            };
        if format.is_audio() {
            let started = std::time::Instant::now();
            let output = super::audio::transcribe(&self.home, input, format, confirmation, context);
            let wav = hound::WavReader::new(std::io::Cursor::new(input)).ok();
            let audio_ms = wav.as_ref().and_then(|r| {
                (u64::from(r.duration()) * 1000).checked_div(u64::from(r.spec().sample_rate))
            });
            let progress = context.progress();
            let tool = match context.model_service.as_deref() {
                Some(
                    id @ ("dettato" | "mobimml-piano" | "transkun" | "basic-pitch" | "rosvot"),
                ) => Some(id),
                Some(service) if super::model_services::muscriptor_variant(service).is_some() => {
                    Some("muscriptor")
                }
                _ => None,
            };
            crate::diagnostics::event(
                if output.is_ok() { "info" } else { "warn" },
                "audio.transcription",
                serde_json::json!({
                    "tool":tool,"model":output.as_ref().ok().and_then(|o|o.model.variant.as_ref()),
                    "audioDurationMs":audio_ms,"durationMs":started.elapsed().as_millis() as u64,
                    "cached":progress.as_ref().and_then(|p|p.audio_transcription_reused).unwrap_or(false),
                    "phase":context.current_stage(),"success":output.is_ok(),"errorCode":output.as_ref().err().map(|e|e.code),
                }),
            );
            let output = output?;
            context.report_progress("converting-score", None);
            let mut report = if output.format == InputFormat::Midi {
                self.engine
                    .convert_performance_midi(&output.bytes, input, context)?
            } else {
                self.engine
                    .convert(&output.bytes, output.format, None, context)?
            };
            report.audio_original = Some(path_text(&output.original));
            report.audio_source = Some(path_text(&output.retained));
            report.audio_source_format = Some(output.format);
            let model_id = tool.ok_or_else(|| invalid("unknown audio transcription service"))?;
            if model_id == "dettato" && wav.is_some_and(|reader| reader.spec().sample_rate < 40_000)
            {
                report.losses.push(
                    "Dettato skipped drum detection because the WAV sample rate is below 40 kHz"
                        .into(),
                );
            }
            report
                .models_used
                .get_or_insert_default()
                .insert(0, model_id.into());
            report.audio_model = Some(output.model);
            let report = self.report(report, input, confirmation, Vec::new(), context)?;
            if let Some(token) = &report.confirmation {
                let cache = output
                    .retained
                    .parent()
                    .ok_or_else(|| invalid("invalid audio cache path"))?;
                std::fs::write(cache.join(format!("confirmation-{token}")), b"")
                    .map_err(crate::storage)?;
            }
            Ok(report)
        } else if format.is_omr() {
            crate::diagnostics::event("info", "omr.started", serde_json::json!({"format":format}));
            let started = std::time::Instant::now();
            let outcome = omr::transcribe(&self.home, format.try_into()?, input, context);
            crate::diagnostics::event(
                if outcome.is_err() { "warn" } else { "info" },
                "omr.finished",
                serde_json::json!({"errorCode":outcome.as_ref().err().map(|error| error.code),"durationMs":started.elapsed().as_millis() as u64}),
            );
            let (musicxml, mut diagnostics) = outcome?;
            context.report_progress("converting-score", None);
            let mut report = self.engine.convert_with_options(
                &musicxml,
                InputFormat::MusicXml,
                None,
                context,
                ConvertOptions {
                    ignore_page_layout: true,
                    infer_beaming: context.model_service.as_deref() == Some("homr"),
                },
            )?;
            report.models_used = if context.model_service.as_deref() == Some("copisteria") {
                Some(vec!["copisteria".into()])
            } else if context.model_service.as_deref() == Some("homr") {
                Some(vec!["homr".into()])
            } else {
                None
            };
            match omr::retain_musicxml(
                &self.home,
                input,
                &musicxml,
                context.model_service.as_deref().unwrap_or("unknown"),
            ) {
                Ok(path) => report.omr_source = Some(path_text(&path)),
                Err(error) => diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    message: format!("could not retain OMR MusicXML: {error}"),
                    raw_position: None,
                    position: None,
                }),
            }
            self.report(report, input, confirmation, diagnostics, context)
        } else {
            let report = self.engine.convert(input, format, None, context)?;
            self.report(report, input, confirmation, Vec::new(), context)
        }
    }

    fn compile(
        &self,
        snapshot: &SourceSnapshot,
        options: &CompileOptions,
        artifact_root: &Path,
        context: &RunContext,
    ) -> Result<RenderManifest> {
        let mut render = self
            .engine
            .compile(snapshot, options, artifact_root, context)?;
        render.engine_build_id = self.build_id.clone();
        Ok(render)
    }
}
