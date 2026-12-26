use super::*;
use ossia_library::{ImportRequest, RestoreRequest};
use serde_json::json;

impl Runtime {
    pub(super) fn run(&self, task: Pending) -> Result<()> {
        if self.library.get_job(task.job.job_id)?.state != JobState::Queued {
            return Ok(());
        }
        if matches!(task.work, Work::Check) {
            if let Err(error) =
                self.library
                    .run_check(self.engine.as_ref(), task.job.job_id, &task.context)
            {
                if self.library.get_job(task.job.job_id).map_or(true, |job| {
                    matches!(job.state, JobState::Queued | JobState::Running)
                }) {
                    crate::diagnostics::event(
                        "warn",
                        "job.check_failed",
                        json!({"jobId":task.job.job_id,"documentId":task.job.document_id,"errorCode":error.code}),
                    );
                }
            }
            return Ok(());
        }
        self.library.transition_job(
            task.job.job_id,
            JobState::Queued,
            JobState::Running,
            "execute",
            None,
            None,
        )?;
        let result: Result<Value> = (|| {
            task.context.check()?;
            match task.work {
                Work::EnhanceImage {
                    path,
                    output_path,
                    model,
                    bytes,
                } => crate::utils::image_enhance::run(
                    self.library.home(),
                    &path,
                    &output_path,
                    model,
                    &bytes,
                    &task.context,
                ),
                Work::SeparateAudio {
                    path,
                    output_dir,
                    model,
                    stems,
                    bytes,
                } => crate::utils::audio_separate::run(
                    self.library.home(),
                    &path,
                    &output_dir,
                    model,
                    &stems,
                    &bytes,
                    &task.context,
                ),
                Work::Check => unreachable!(),
                Work::Evidence => {
                    let snapshot = self
                        .library
                        .job_snapshot(task.job.job_id)?
                        .ok_or_else(|| storage("evidence job has no snapshot"))?;
                    let (report, cacheable) = self.library.derive_evidence(
                        self.engine.as_ref(),
                        &snapshot,
                        &task.context,
                    )?;
                    if cacheable {
                        self.library.save_evidence(&report)?;
                    }
                    value(report)
                }
                Work::VersionRender(document, version) => value(self.library.render_version(
                    self.engine.as_ref(),
                    document,
                    version,
                    &task.context,
                )?),
                Work::Convert(args) => {
                    if args.format.is_omr() || args.format.is_audio() {
                        self.library.transition_job(
                            task.job.job_id,
                            JobState::Running,
                            JobState::Running,
                            if args.format.is_audio() {
                                "audio-transcription"
                            } else {
                                "omr"
                            },
                            None,
                            None,
                        )?;
                    }
                    value(self.convert_candidate(
                        args.args,
                        args.bytes,
                        args.format,
                        &task.context,
                    )?)
                }
                Work::Import(args) => {
                    let mut import_context = task.context.clone();
                    import_context.notation_title = Some(args.title.clone());
                    if args.format.is_omr() || args.format.is_audio() {
                        self.library.transition_job(
                            task.job.job_id,
                            JobState::Running,
                            JobState::Running,
                            if args.format.is_audio() {
                                "audio-transcription"
                            } else {
                                "omr"
                            },
                            None,
                            None,
                        )?;
                    }
                    let request = ImportRequest {
                        title: &args.title,
                        input: &args.bytes,
                        format: args.format,
                        confirmation: args.confirmation.as_ref(),
                        author: &args.author,
                    };
                    let outcome = if let Some(website) = args.website.as_ref() {
                        self.library.import_website(
                            self.engine.as_ref(),
                            request,
                            website,
                            &import_context,
                        )?
                    } else if let Some(reference) = args.reference.as_ref() {
                        self.library.import_with_reference(
                            self.engine.as_ref(),
                            request,
                            Some(reference),
                            &import_context,
                        )?
                    } else {
                        self.library.import_with_expect(
                            self.engine.as_ref(),
                            request,
                            args.expect.as_ref(),
                            &import_context,
                        )?
                    };
                    crate::diagnostics::event(
                        "info",
                        "import.result",
                        json!({"jobId":task.job.job_id,"status":outcome.report.status,"format":args.format}),
                    );
                    if let Some(document) = &outcome.document {
                        if let Some(website) = args.website {
                            self.restore_website_snapshot(document.document_id, website.snapshot)?;
                        }
                        self.emit(
                            "document-created",
                            Some(document.document_id),
                            Some(document.source_hash.clone()),
                            json!({}),
                        );
                    }
                    value(outcome)
                }
                Work::Restore(args) => value(self.library.restore(
                    self.engine.as_ref(),
                    RestoreRequest {
                        target_version_id: args.version_id,
                        base_version_id: Some(args.base_version_id),
                        expected_source_hash: &args.expected_source_hash,
                        discard_current_edit: args.discard_current_edit,
                        author: args.author.as_deref().unwrap_or(DEFAULT_AUTHOR),
                        summary: &args.summary,
                    },
                    &task.context,
                )?),
                Work::Output(args, destination, drawing, settings) => {
                    crate::diagnostics::event(
                        "info",
                        "output.started",
                        json!({"jobId":task.job.job_id,"format":args.format}),
                    );
                    task.context.report_progress("preparing", None);
                    let mut fields =
                        json!({"jobId":task.job.job_id, "format":args.format, "phase":"export"});
                    let result = (|| match destination {
                        OutputDestination::File(destination) => {
                            let outcome = self.library.output_with_settings(
                                self.engine.as_ref(),
                                &args,
                                &destination,
                                &task.context,
                                drawing.as_ref(),
                                settings.as_ref(),
                            )?;
                            if args.format == OutputFormat::MusicXml {
                                record_musicxml_warnings(
                                    &mut fields,
                                    outcome.diagnostics.as_deref().unwrap_or_default(),
                                    args.omit_unpaired_slurs == Some(true),
                                );
                            }
                            value(outcome)
                        }
                        OutputDestination::CropFile(destination) => {
                            value(self.library.crop_output_file_with_drawing(
                                self.engine.as_ref(),
                                &args,
                                &destination,
                                &task.context,
                                drawing.as_ref(),
                            )?)
                        }
                        OutputDestination::PageBatch {
                            parent,
                            directory_name,
                        } => value(self.library.page_output_with_drawing(
                            self.engine.as_ref(),
                            &args,
                            &parent,
                            &directory_name,
                            &task.context,
                            drawing.as_ref(),
                        )?),
                        OutputDestination::Batch {
                            parent,
                            directory_name,
                        } => value(self.library.crop_output_with_drawing(
                            self.engine.as_ref(),
                            &args,
                            &parent,
                            &directory_name,
                            &task.context,
                            drawing.as_ref(),
                        )?),
                    })();
                    fields["success"] = json!(result.is_ok());
                    fields["errorCode"] = json!(result.as_ref().err().map(|e: &AppError| e.code));
                    crate::diagnostics::event(
                        if result.is_ok() { "info" } else { "warn" },
                        "output.finished",
                        fields,
                    );
                    result
                }
            }
        })();
        let current = self.library.get_job(task.job.job_id)?;
        if current.state != JobState::Running {
            return Ok(());
        }
        match result {
            Ok(result) => {
                self.library.transition_job(
                    task.job.job_id,
                    JobState::Running,
                    JobState::Done,
                    "finished",
                    Some(result),
                    None,
                )?;
            }
            Err(error) => {
                if error.code != ErrorCode::Cancelled {
                    if let Some(phase) = task.context.current_stage() {
                        crate::diagnostics::event(
                            "warn",
                            "job.stage_failed",
                            json!({"phase":phase,"errorCode":error.code}),
                        );
                    }
                }
                let state = if error.code == ErrorCode::Cancelled {
                    JobState::Cancelled
                } else {
                    JobState::Error
                };
                self.library.transition_job(
                    task.job.job_id,
                    JobState::Running,
                    state,
                    "finished",
                    None,
                    Some(error),
                )?;
            }
        }
        Ok(())
    }
}

fn record_musicxml_warnings(
    fields: &mut Value,
    diagnostics: &[ossia_types::MusicXmlDiagnostic],
    omit_slurs: bool,
) {
    let mut kinds = std::collections::BTreeMap::new();
    let mut recovered = false;
    for entry in diagnostics {
        if entry.kind == ossia_types::MusicXmlWarningKind::Slur && omit_slurs {
            recovered = true;
        }
        if let Value::String(kind) = json!(entry.kind) {
            *kinds.entry(kind).or_insert(0usize) += 1;
        }
    }
    fields["warningCount"] = json!(diagnostics.len());
    fields["warningKinds"] = json!(kinds);
    fields["recoveryApplied"] = json!(recovered);
}

#[cfg(test)]
#[path = "../../../tests/core/jobs/worker.rs"]
mod tests;
