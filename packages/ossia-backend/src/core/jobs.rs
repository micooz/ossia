use super::*;
use ossia_engine::CompileOptions;
use ossia_library::CheckRequest;
use serde_json::json;
use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    time::{Duration, Instant},
};

mod work;
mod worker;

#[cfg(test)]
#[path = "../../tests/core/jobs.rs"]
mod tests;

use work::{output_destination, ConvertWork, ImportWork, OutputDestination};
pub(super) use work::{Pending, Work};

fn validate_midi_notation(options: Option<&MidiNotation>, format: InputFormat) -> Result<()> {
    if options.is_some() && format != InputFormat::Midi && !format.is_audio() {
        return Err(invalid("midiNotation requires MIDI or audio input"));
    }
    if let Some(options) = options {
        options.validate()?;
    }
    Ok(())
}

fn validate_musicxml_converter(
    converter: Option<MusicXmlConverter>,
    _notation: Option<&MidiNotation>,
    format: InputFormat,
) -> Result<()> {
    if converter.is_none() {
        return Ok(());
    }
    if matches!(format, InputFormat::Ly) {
        return Err(invalid("musicxmlConverter requires a MusicXML conversion"));
    }
    Ok(())
}

// The target parts filter the decoded MIDI. MuScriptor conditioning still
// describes the entire recording and is shared across output selections.
fn select_audio_service(
    home: &std::path::Path,
    requested: Option<&str>,
    notation: Option<&MidiNotation>,
    format: InputFormat,
) -> Result<String> {
    if !requires_multitrack(notation) {
        return model_services::select_audio(home, requested, format);
    }
    model_services::select_multitrack_audio(home, requested)
}

fn requires_multitrack(notation: Option<&MidiNotation>) -> bool {
    notation
        .and_then(|options| options.part_selection.as_ref())
        .is_some_and(|selection| *selection != ossia_types::PartSelection::All)
}

fn validate_audio_options(
    options: Option<&mut ossia_types::AudioOptions>,
    format: InputFormat,
    service: Option<&str>,
) -> Result<()> {
    let Some(options) = options else {
        return Ok(());
    };
    if !format.is_audio() {
        return Err(invalid("audioOptions requires an audio input"));
    }
    if let Some(instruments) = &mut options.instruments {
        if instruments.is_empty() {
            return Err(invalid("instruments must not be empty"));
        }
        for name in instruments.iter() {
            if !ossia_types::MUSCRIPTOR_INSTRUMENT_GROUPS
                .iter()
                .any(|(valid, _)| valid == name)
            {
                return Err(invalid(format!("unknown instrument category '{name}'")));
            }
        }
        instruments.sort_unstable();
        instruments.dedup();
        if service
            .and_then(super::model_services::muscriptor_variant)
            .is_none()
        {
            return Err(invalid(format!(
                "Audio transcription service '{}' does not support audioOptions.instruments",
                service.unwrap_or("unknown")
            )));
        }
    }
    Ok(())
}

fn job_timeout(work: &Work) -> Duration {
    match work {
        Work::EnhanceImage { .. } | Work::SeparateAudio { .. } => Duration::from_secs(30 * 60),
        Work::Import(ImportWork { format, .. }) if format.is_omr() || format.is_audio() => {
            Duration::from_secs(30 * 60)
        }
        Work::Import(_) => Duration::from_secs(8 * 60),
        Work::Convert(args) if args.format.is_omr() || args.format.is_audio() => {
            Duration::from_secs(30 * 60)
        }
        Work::Convert(_) => Duration::from_secs(180),
        Work::Output(
            OutputArgs {
                format: OutputFormat::Wav,
                ..
            },
            _,
            _,
            _,
        ) => Duration::from_secs(10 * 60),
        _ => Duration::from_secs(120),
    }
}

impl Runtime {
    /// Queue an image enhancement using an enabled Real-ESRGAN model.
    pub fn enhance_image(
        &self,
        path: String,
        output_path: String,
        model: ossia_types::RealEsrganVariant,
        bytes: Vec<u8>,
    ) -> Result<Job> {
        self.available()?;
        crate::utils::image_enhance::validate(
            self.library.home(),
            &path,
            &output_path,
            model,
            &bytes,
        )?;
        let job = self.library.create_job("enhance-image", None, None)?;
        self.enqueue(
            job,
            Work::EnhanceImage {
                path,
                output_path,
                model,
                bytes,
            },
            false,
        )
    }

    /// Queue audio source separation using an enabled separation model.
    pub fn separate_audio(
        &self,
        path: String,
        output_dir: String,
        model: ossia_types::AudioSeparationModel,
        stems: Option<Vec<ossia_types::AudioStem>>,
        bytes: Vec<u8>,
    ) -> Result<Job> {
        self.available()?;
        let stems = crate::utils::audio_separate::resolve_stems(stems)?;
        crate::utils::audio_separate::validate(
            self.library.home(),
            &path,
            &output_dir,
            model,
            &stems,
            &bytes,
        )?;
        let job = self.library.create_job("separate-audio", None, None)?;
        self.enqueue(
            job,
            Work::SeparateAudio {
                path,
                output_dir,
                model,
                stems,
                bytes,
            },
            false,
        )
    }
    pub(super) fn enqueue(&self, job: Job, work: Work, preview: bool) -> Result<Job> {
        let mut state = self.state();
        if let Err(mut error) = self.available() {
            let _ = self.library.transition_job(
                job.job_id,
                JobState::Queued,
                JobState::Cancelled,
                "runtime-stopping",
                None,
                None,
            );
            error.detail = Some(json!({"jobId": job.job_id}));
            return Err(error);
        }
        if let Some(document) = job.document_id {
            if state.lifecycle_documents.contains(&document) {
                self.library.transition_job(
                    job.job_id,
                    JobState::Queued,
                    JobState::Cancelled,
                    "document-lifecycle",
                    None,
                    None,
                )?;
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "document is being removed or restored",
                ));
            }
        }
        if preview {
            let mut retained = VecDeque::new();
            while let Some(old) = state.pending.pop_front() {
                if old.preview && old.job.document_id == job.document_id {
                    crate::diagnostics::with_job(old.job.job_id.to_string(), || {
                        old.context.timing_stage(None)
                    });
                    self.library.transition_job(
                        old.job.job_id,
                        JobState::Queued,
                        JobState::Cancelled,
                        "superseded",
                        None,
                        None,
                    )?;
                    crate::diagnostics::event(
                        "info",
                        "job.superseded",
                        json!({"jobId":old.job.job_id,"documentId":old.job.document_id}),
                    );
                    self.emit_locked(
                        &mut state,
                        "job-changed",
                        old.job.document_id,
                        old.job.source_hash,
                        json!({"jobId":old.job.job_id,"state":"cancelled"}),
                    );
                } else {
                    retained.push_back(old);
                }
            }
            state.pending = retained;
        }
        let timeout = job_timeout(&work);
        let mut context = RunContext::new(timeout);
        if let Work::Import(args) = &work {
            context.midi_notation.clone_from(&args.midi_notation);
            context.musicxml_converter = args.musicxml_converter;
            context.model_service.clone_from(&args.model_service);
            context.audio_options.clone_from(&args.audio_options);
            context
                .model_service_config
                .clone_from(&args.model_service_config);
        }
        if let Work::Convert(args) = &work {
            context.midi_notation.clone_from(&args.args.midi_notation);
            context.musicxml_converter = args.args.musicxml_converter;
            context.model_service.clone_from(&args.model_service);
            context.audio_options.clone_from(&args.args.audio_options);
            context
                .model_service_config
                .clone_from(&args.model_service_config);
        }
        context.timing_stage(Some("queued"));
        state.pending.push_back(Pending {
            job: job.clone(),
            work,
            preview,
            context,
            request_id: crate::diagnostics::request_id(),
        });
        crate::diagnostics::event(
            "info",
            "job.queued",
            json!({"jobId":job.job_id,"documentId":job.document_id,"kind":job.kind,"preview":preview}),
        );
        self.emit_locked(
            &mut state,
            "job-changed",
            job.document_id,
            job.source_hash.clone(),
            json!({"jobId":job.job_id,"state":"queued"}),
        );
        self.changed.notify_one();
        Ok(job)
    }

    pub fn check(&self, args: CheckArgs, preview: bool) -> Result<Job> {
        self.available()?;
        if args.expect.is_some() && args.reference.is_some() {
            return Err(invalid("expect and reference cannot be used together"));
        }
        let wait_ms = validate_wait_ms(args.wait_ms)?;
        let reference = args
            .reference
            .as_ref()
            .map(|reference| self.resolve_reference(reference))
            .transpose()?;
        let document_id = if let Some(edit_id) = args.edit_id {
            let edit = self.edit_capability(edit_id)?;
            if args
                .document_id
                .is_some_and(|document| document != edit.document_id)
            {
                return Err(forbidden());
            }
            edit.document_id
        } else {
            args.document_id
                .ok_or_else(|| invalid("check requires documentId or editId"))?
        };
        let _mutation = self.begin_document_mutation(document_id)?;
        self.observe(document_id)?;
        let job = self.library.queue_check(CheckRequest {
            expect: args.expect.as_ref(),
            reference: reference.as_ref(),
            document_id,
            edit_id: args.edit_id,
            expected_source_hash: &args.expected_source_hash,
            options: &CompileOptions {
                formats: if preview {
                    vec![RenderFormat::Svg]
                } else {
                    vec![RenderFormat::Svg, RenderFormat::Midi]
                },
                point_and_click: true,
            },
        })?;
        let job = self.enqueue(job, Work::Check, preview)?;
        self.wait_for_job(job.job_id, Some(wait_ms))
    }

    /// Queue a conversion without publishing a document.
    pub fn convert(&self, mut args: ConvertArgs, bytes: Vec<u8>) -> Result<Job> {
        self.available()?;
        let wait_ms = validate_wait_ms(args.wait_ms)?;
        let format = args
            .format
            .or_else(|| input_format_from_path(&args.path))
            .ok_or_else(|| invalid("convert format is required when it cannot be inferred"))?;
        validate_midi_notation(args.midi_notation.as_ref(), format)?;
        validate_musicxml_converter(args.musicxml_converter, args.midi_notation.as_ref(), format)?;
        if args.migrate_lilypond && format != InputFormat::Ly {
            return Err(invalid("migrateLilypond requires LilyPond input"));
        }
        let model_service = if format.is_audio() {
            Some(select_audio_service(
                self.library.home(),
                args.model_service.as_deref(),
                args.midi_notation.as_ref(),
                format,
            )?)
        } else if format.is_omr() {
            Some(model_services::select(
                self.library.home(),
                args.model_service.as_deref(),
            )?)
        } else {
            if args.model_service.is_some() {
                return Err(invalid("modelService requires a transcription input"));
            }
            None
        };
        validate_audio_options(
            args.audio_options.as_mut(),
            format,
            model_service.as_deref(),
        )?;
        let model_service_config = match model_service.as_deref() {
            Some(service) => model_services::fingerprint(self.library.home(), service)?,
            None => None,
        };
        let job = self.library.create_job("convert", None, None)?;
        let job = self.enqueue(
            job,
            Work::Convert(ConvertWork {
                args,
                format,
                model_service,
                model_service_config,
                bytes,
            }),
            false,
        )?;
        self.wait_for_job(job.job_id, Some(wait_ms))
    }

    pub fn import(&self, args: ImportArgs, bytes: Vec<u8>) -> Result<Job> {
        self.enqueue_import(args, bytes, None)
    }

    pub(super) fn enqueue_import(
        &self,
        mut args: ImportArgs,
        bytes: Vec<u8>,
        website: Option<Box<ossia_library::WebsiteImport>>,
    ) -> Result<Job> {
        self.available()?;
        if args.expect.is_some() && args.reference.is_some() {
            return Err(invalid("expect and reference cannot be used together"));
        }
        let wait_ms = validate_wait_ms(args.wait_ms)?;
        let reference = args
            .reference
            .as_ref()
            .map(|reference| self.resolve_reference(reference))
            .transpose()?;
        let format = args
            .format
            .or_else(|| input_format_from_path(&args.path))
            .ok_or_else(|| {
                invalid("import format is required when it cannot be inferred from the path")
            })?;
        validate_midi_notation(args.midi_notation.as_ref(), format)?;
        validate_musicxml_converter(args.musicxml_converter, args.midi_notation.as_ref(), format)?;
        if let Some(instruments) = args
            .audio_options
            .as_mut()
            .and_then(|o| o.instruments.as_mut())
        {
            instruments.sort_unstable();
            instruments.dedup();
        }
        let model_service =
            if format.is_audio() {
                let confirmed = args.confirmation.as_ref().and_then(|token| {
                    super::audio::confirmed_variant(
                        self.library.home(),
                        &bytes,
                        token,
                        args.audio_options.as_ref(),
                    )
                });
                if let Some(service) = args.confirmation.as_ref().and_then(|token| {
                    super::audio::confirmed_local(self.library.home(), &bytes, token)
                }) {
                    if args
                        .model_service
                        .as_deref()
                        .is_some_and(|id| id != service)
                    {
                        return Err(invalid("confirmation belongs to a different audio model"));
                    }
                    Some(service.to_string())
                } else if let Some(variant) = confirmed {
                    let service = model_services::muscriptor_service(variant).0;
                    if !crate::preferences::load(self.library.home())?.muscriptor_enabled {
                        return Err(AppError::new(
                            ErrorCode::RuntimeUnavailable,
                            "MuScriptor is not enabled",
                        ));
                    }
                    if args
                        .model_service
                        .as_deref()
                        .is_some_and(|id| id != "muscriptor" && id != service)
                    {
                        return Err(invalid("confirmation belongs to a different audio model"));
                    }
                    Some(service.to_string())
                } else {
                    Some(select_audio_service(
                        self.library.home(),
                        args.model_service.as_deref(),
                        args.midi_notation.as_ref(),
                        format,
                    )?)
                }
            } else if format.is_omr() {
                Some(model_services::select(
                    self.library.home(),
                    args.model_service.as_deref(),
                )?)
            } else {
                if args.model_service.is_some() {
                    return Err(invalid("modelService requires a transcription input"));
                }
                None
            };
        validate_audio_options(
            args.audio_options.as_mut(),
            format,
            model_service.as_deref(),
        )?;
        let model_service_config = match model_service.as_deref() {
            Some(service) => model_services::fingerprint(self.library.home(), service)?,
            None => None,
        };
        let title = args
            .title
            .filter(|title| !title.is_empty())
            .or_else(|| {
                PathBuf::from(&args.path)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "Untitled".into());
        let author = args
            .author
            .filter(|author| !author.is_empty())
            .unwrap_or_else(|| DEFAULT_AUTHOR.into());
        let job = self.library.create_job("import-request", None, None)?;
        let job = self.enqueue(
            job,
            Work::Import(ImportWork {
                website,
                midi_notation: args.midi_notation,
                musicxml_converter: args.musicxml_converter,
                audio_options: args.audio_options,
                model_service,
                model_service_config,
                title,
                format,
                author,
                confirmation: args.confirmation,
                expect: args.expect,
                reference,
                bytes,
            }),
            false,
        )?;
        self.wait_for_job(job.job_id, Some(wait_ms))
    }

    pub fn restore(&self, args: RestoreArgs) -> Result<Job> {
        self.available()?;
        let wait_ms = validate_wait_ms(args.wait_ms)?;
        let snapshot = self.library.version_snapshot(args.version_id)?;
        let document_id = snapshot.document_id();
        let _mutation = self.begin_document_mutation(document_id)?;
        self.library.get_version(document_id, args.version_id)?;
        let job = self
            .library
            .create_job("restore", Some(document_id), None)?;
        let job = self.enqueue(job, Work::Restore(args), false)?;
        self.wait_for_job(job.job_id, Some(wait_ms))
    }

    pub fn render_version(&self, document: DocumentId, version: VersionId) -> Result<Job> {
        self.available()?;
        let _mutation = self.begin_document_mutation(document)?;
        self.library.get_version(document, version)?;
        let snapshot = self.library.version_snapshot(version)?;
        let job = self
            .library
            .create_job("version-render", Some(document), Some(&snapshot))?;
        self.enqueue(job, Work::VersionRender(document, version), false)
    }

    pub fn output(&self, args: OutputArgs) -> Result<Job> {
        self.available()?;
        let wait_ms = validate_wait_ms(args.wait_ms)?;
        let snapshot = match &args.source {
            OutputSource::Job { job_id } => {
                let (job, _) = self.library.checked_job(*job_id)?;
                self.library
                    .job_snapshot(job.job_id)?
                    .ok_or_else(|| invalid("output source job has no snapshot"))?
            }
            OutputSource::Version { version_id } => self.library.version_snapshot(*version_id)?,
        };
        let document_id = snapshot.document_id();
        let _mutation = self.begin_document_mutation(document_id)?;
        if let OutputSource::Version { version_id } = &args.source {
            self.library.get_version(document_id, *version_id)?;
        }
        if args.include_drawing == Some(true)
            && !matches!(
                args.format,
                OutputFormat::Pdf | OutputFormat::Png | OutputFormat::Svg
            )
        {
            return Err(invalid("includeDrawing supports only PDF, PNG and SVG"));
        }
        let drawing = if args.include_drawing == Some(true) {
            Some(
                self.library
                    .drawing_for_snapshot(self.engine.as_ref(), &snapshot)?,
            )
        } else {
            None
        };
        let destination = output_destination(&args, document_id)?;
        let settings = if args.format == OutputFormat::Wav {
            Some(self.library.score_settings(document_id)?)
        } else {
            None
        };
        let job = self
            .library
            .create_job("output", Some(document_id), Some(&snapshot))?;
        let job = self.enqueue(
            job,
            Work::Output(args, destination, drawing, settings),
            false,
        )?;
        self.wait_for_job(job.job_id, Some(wait_ms))
    }

    pub(crate) fn job_progress(&self, job: &Job) -> Option<JobProgress> {
        if !matches!(job.kind.as_str(), "output" | "convert" | "import-request")
            || job.state != JobState::Running
            || job.phase == "cancelling"
        {
            return None;
        }
        self.state()
            .running
            .get(&job.job_id)
            .and_then(|running| running.context.progress())
    }

    /// Wait for a job to leave queued/running, bounded to the caller's timeout.
    pub fn wait_for_job(&self, id: JobId, wait_ms: Option<u64>) -> Result<Job> {
        let wait_ms = validate_wait_ms(wait_ms)?;
        if wait_ms == 0 {
            return self.library.get_job(id);
        }
        let deadline = Instant::now() + Duration::from_millis(wait_ms);
        loop {
            let job = self.library.get_job(id)?;
            if !matches!(job.state, JobState::Queued | JobState::Running)
                || Instant::now() >= deadline
            {
                return Ok(job);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn cancel(&self, id: JobId) -> Result<Job> {
        let mut state = self.state();
        let mut job = self.library.get_job(id)?;
        if !matches!(job.state, JobState::Queued | JobState::Running) {
            return Ok(job);
        }
        if let Some(running) = state.running.get(&id) {
            running.context.cancellation.cancel();
        }
        state.pending.retain(|p| {
            if p.job.job_id == id {
                crate::diagnostics::with_job(id.to_string(), || p.context.timing_stage(None));
                false
            } else {
                true
            }
        });
        for _ in 0..2 {
            if !matches!(job.state, JobState::Queued | JobState::Running)
                || job.phase == "cancelling"
            {
                break;
            }
            // Running operations acknowledge cancellation after cleanup. A completed durable write wins.
            let next = if job.state == JobState::Queued {
                JobState::Cancelled
            } else {
                JobState::Running
            };
            let phase = if next == JobState::Cancelled {
                "cancelled"
            } else {
                "cancelling"
            };
            match self
                .library
                .transition_job(id, job.state, next, phase, None, None)
            {
                Ok(updated) => {
                    job = updated;
                    break;
                }
                Err(error) if error.code == ErrorCode::Conflict => {
                    job = self.library.get_job(id)?;
                }
                Err(error) => return Err(error),
            }
        }
        self.emit_locked(
            &mut state,
            "job-changed",
            job.document_id,
            job.source_hash.clone(),
            json!({"jobId":id,"state":job.state,"phase":job.phase}),
        );
        crate::diagnostics::event(
            "info",
            "job.cancel",
            json!({"jobId":id,"documentId":job.document_id,"state":job.state,"phase":job.phase}),
        );
        Ok(job)
    }

    pub fn stop(&self) -> Result<()> {
        self.stopping.store(true, Ordering::Release);
        self.stop_maintenance.notify_one();
        for job in self.library.list_active_jobs()? {
            self.cancel(job.job_id)?;
        }
        self.changed.notify_waiters();
        Ok(())
    }

    pub async fn schedule(self: Arc<Self>) {
        loop {
            let notified = self.changed.notified();
            let tasks = {
                let mut state = self.state();
                if self.maintenance.load(Ordering::Acquire) {
                    None
                } else {
                    let mut occupied: HashSet<_> = state
                        .running
                        .values()
                        .filter_map(|running| running.document)
                        .collect();
                    let mut tasks = Vec::new();
                    let mut remaining = VecDeque::new();
                    while let Some(task) = state.pending.pop_front() {
                        if state.running.len() < 2
                            && task
                                .job
                                .document_id
                                .is_none_or(|id| !occupied.contains(&id))
                        {
                            if let Some(id) = task.job.document_id {
                                occupied.insert(id);
                            }
                            state.running.insert(
                                task.job.job_id,
                                RunningJob {
                                    document: task.job.document_id,
                                    context: task.context.clone(),
                                    preview: task.preview,
                                },
                            );
                            tasks.push(task);
                        } else {
                            remaining.push_back(task);
                        }
                    }
                    state.pending = remaining;
                    Some(tasks)
                }
            };
            let Some(tasks) = tasks else {
                tokio::select! {_=notified=>{},_=tokio::time::sleep(Duration::from_millis(50))=>{}}
                continue;
            };
            for task in tasks {
                let runtime = self.clone();
                tokio::spawn(async move {
                    let id = task.job.job_id;
                    let document = task.job.document_id;
                    let request_id = task.request_id.clone();
                    crate::diagnostics::with_request(request_id.clone(), || {
                        crate::diagnostics::event(
                            "info",
                            "job.started",
                            json!({"jobId":id,"documentId":document}),
                        )
                    });
                    let started = Instant::now();
                    let worker = runtime.clone();
                    let worker_request_id = request_id.clone();
                    let result = tokio::task::spawn_blocking(move || {
                        crate::diagnostics::with_request(worker_request_id, || {
                            crate::diagnostics::with_job(id.to_string(), || {
                                task.context.timing_stage(Some("executing"));
                                let context = task.context.clone();
                                let result = worker.run(task);
                                context.timing_stage(None);
                                result
                            })
                        })
                    })
                    .await;
                    match result {
                        Err(error) => {
                            crate::diagnostics::event(
                                "error",
                                "job.worker_panicked",
                                json!({"jobId":id,"documentId":document}),
                            );
                            let _ = runtime.library.transition_job(
                                id,
                                JobState::Running,
                                JobState::Error,
                                "panic",
                                None,
                                Some(storage(error)),
                            );
                        }
                        Ok(Err(error)) => crate::diagnostics::event(
                            "error",
                            "job.worker_failed",
                            json!({"jobId":id,"documentId":document,"errorCode":error.code}),
                        ),
                        Ok(Ok(())) => {}
                    }
                    crate::diagnostics::with_request(request_id, || {
                        match runtime.library.get_job(id) {
                            Ok(job)
                                if matches!(job.state, JobState::Queued | JobState::Running) =>
                            {
                                crate::diagnostics::event(
                                    "error",
                                    "job.unsettled",
                                    json!({"jobId":id,"documentId":document,"state":job.state,"phase":job.phase,"durationMs":started.elapsed().as_millis() as u64}),
                                )
                            }
                            Ok(job) => crate::diagnostics::event(
                                if job.state == JobState::Error {
                                    "warn"
                                } else {
                                    "info"
                                },
                                "job.finished",
                                json!({"jobId":id,"documentId":document,"state":job.state,"phase":job.phase,"errorCode":job.error.map(|error| error.code),"durationMs":started.elapsed().as_millis() as u64}),
                            ),
                            Err(_) => crate::diagnostics::event(
                                "error",
                                "job.lookup_failed",
                                json!({"jobId":id}),
                            ),
                        }
                    });
                    runtime.state().running.remove(&id);
                    runtime.emit("job-changed", document, None, json!({"jobId":id}));
                    if let Some(document) = document {
                        let _ = runtime.observe(document);
                    }
                    runtime.maybe_cleanup_storage();
                    runtime.changed.notify_one();
                });
            }
            if self.stopping.load(Ordering::Acquire) && self.state().running.is_empty() {
                break;
            }
            tokio::select! {_=notified=>{},_=tokio::time::sleep(Duration::from_millis(50))=>{}}
        }
    }
}
