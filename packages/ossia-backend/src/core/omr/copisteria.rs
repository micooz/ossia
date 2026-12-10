//! Supervise the local Copisteria worker for an OMR job.
use crate::{AppError, ErrorCode, Result};
use ossia_engine::RunContext;
use ossia_types::{Diagnostic, OmrSourceFormat, Severity};
use std::{
    fs, io,
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
    time::Duration,
};

static WORKER: Mutex<()> = Mutex::new(());
const MAX_OUTPUT: u64 = 128 * 1024 * 1024;
const MAX_LOG: u64 = 1024 * 1024;

pub(super) fn transcribe(
    home: &Path,
    format: OmrSourceFormat,
    input: &[u8],
    context: &RunContext,
) -> Result<(Vec<u8>, Vec<Diagnostic>)> {
    let _lease = crate::model_lease::shared(home, "copisteria").map_err(crate::storage)?;
    let model = crate::copisteria::active(home);
    context.check()?;
    ossia_models::formats::validate(format, None, None, input)?;
    if matches!(format, OmrSourceFormat::Tiff) {
        return Err(crate::invalid("Copisteria does not yet support TIFF input"));
    }
    let preferences = crate::preferences::load(home)?;
    if !preferences.copisteria_enabled || !crate::copisteria::installed(home) {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Copisteria is not enabled and installed",
        ));
    }
    if context.model_service_config.as_ref()
        != Some(&super::services::copisteria_release_fingerprint(model))
    {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "Copisteria model changed; submit the operation again",
        ));
    }
    context.report_progress("waiting-for-score-model", None);
    let _guard = loop {
        context.check()?;
        match WORKER.try_lock() {
            Ok(guard) => break guard,
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(_) => {
                return Err(AppError::new(
                    ErrorCode::RuntimeUnavailable,
                    "Copisteria worker is unavailable",
                ))
            }
        }
    };
    context.report_progress("preparing-score-model", None);
    crate::copisteria::verify_release_with(home, model, &|| {
        context.check().map_err(|e| io::Error::other(e.message))
    })
    .map_err(|error| {
        context
            .check()
            .err()
            .unwrap_or_else(|| crate::storage(error))
    })?;
    context.check()?;
    let root = home.join("omr/jobs");
    fs::create_dir_all(&root).map_err(crate::storage)?;
    let job = tempfile::Builder::new()
        .prefix("copisteria-")
        .tempdir_in(&root)
        .map_err(crate::storage)?;
    let extension = match format {
        OmrSourceFormat::Pdf => "pdf",
        OmrSourceFormat::Png => "png",
        OmrSourceFormat::Jpeg => "jpg",
        OmrSourceFormat::Tiff => unreachable!(),
    };
    let source = job.path().join(format!("input.{extension}"));
    fs::write(&source, input).map_err(crate::storage)?;
    let out = job.path().join("out");
    fs::create_dir(&out).map_err(crate::storage)?;
    let output = out.join("result.xml");
    let log_path = job.path().join("worker.log");
    let progress_path = job.path().join("progress.json");
    let log = fs::File::create(&log_path).map_err(crate::storage)?;
    let mut command = Command::new(std::env::current_exe().map_err(crate::storage)?);
    command
        .arg("__copisteria_worker")
        .arg(crate::copisteria::release_dir(home, model))
        .arg(&output)
        .arg(&source)
        .env(
            ossia_models::score_progress::PROGRESS_FILE_ENV,
            &progress_path,
        )
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(crate::storage)?)
        .stderr(log);
    context.report_progress("preparing-score-pages", None);
    let mut child = ossia_process::ProcessTree::spawn(&mut command).map_err(|e| {
        AppError::new(
            ErrorCode::RuntimeUnavailable,
            format!("Cannot start Copisteria worker: {e}"),
        )
    })?;
    wait_worker(&mut child, &log_path, &progress_path, context, "Copisteria")?;
    child.terminate();
    if fs::metadata(&output).map_err(crate::storage)?.len() > MAX_OUTPUT {
        return Err(crate::invalid("Copisteria output is too large"));
    }
    context.report_progress("validating-score", None);
    let xml = fs::read(output).map_err(crate::storage)?;
    ossia_models::musicxml::validate_score(&xml)?;
    let diagnostics = vec![Diagnostic {
        severity: Severity::Warning,
        message:
            "Copisteria recognition may omit beams and other notation; review the imported score"
                .into(),
        raw_position: None,
        position: None,
    }];
    Ok((xml, diagnostics))
}

pub(super) fn wait_worker(
    child: &mut ossia_process::ProcessTree,
    log_path: &Path,
    progress_path: &Path,
    context: &RunContext,
    model: &str,
) -> Result<()> {
    use ossia_models::score_progress::{ScorePhase, ScoreProgress};
    let mut last: Option<ScoreProgress> = None;
    let status = loop {
        if let Err(error) = context.check() {
            child.terminate();
            return Err(error);
        }
        if fs::metadata(log_path).is_ok_and(|m| m.len() > MAX_LOG) {
            child.terminate();
            return Err(AppError::new(
                ErrorCode::CompileFailed,
                format!("{model} worker log exceeded its limit"),
            ));
        }
        // Reads can overlap a worker write; retry incomplete snapshots.
        if fs::metadata(progress_path).is_ok_and(|m| m.len() <= 256) {
            if let Ok(bytes) = fs::read(progress_path) {
                if let Ok(progress) = serde_json::from_slice::<ScoreProgress>(&bytes) {
                    let counts = match (progress.phase, progress.completed, progress.total) {
                        (ScorePhase::RecognizingScore, Some(done), Some(total))
                            if total > 0 && total <= 256 && done <= total =>
                        {
                            Some(Some((done, total)))
                        }
                        (
                            ScorePhase::PreparingScorePages
                            | ScorePhase::LoadingScoreModel
                            | ScorePhase::WritingScore,
                            None,
                            None,
                        ) => Some(None),
                        _ => None,
                    };
                    let monotonic = last.as_ref().is_none_or(|p| {
                        progress.phase > p.phase
                            || (progress.phase == p.phase
                                && progress.total == p.total
                                && progress.completed >= p.completed)
                    });
                    if let Some(counts) =
                        counts.filter(|_| monotonic && last.as_ref() != Some(&progress))
                    {
                        let phase = match progress.phase {
                            ScorePhase::PreparingScorePages => "preparing-score-pages",
                            ScorePhase::LoadingScoreModel => "loading-score-model",
                            ScorePhase::RecognizingScore => "recognizing-score",
                            ScorePhase::WritingScore => "writing-score",
                        };
                        context.report_progress(phase, counts);
                        if context.progress().is_some_and(|p| {
                            p.phase == phase
                                && p.completed == progress.completed
                                && p.total == progress.total
                        }) {
                            last = Some(progress);
                        }
                    }
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                child.terminate();
                return Err(crate::storage(error));
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    context.check()?;
    if !status.success() {
        let message = fs::read_to_string(log_path).unwrap_or_default();
        return Err(AppError::new(
            ErrorCode::CompileFailed,
            format!(
                "{model} worker failed: {}",
                message.chars().take(2000).collect::<String>().trim()
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/core/omr/copisteria.rs"]
mod tests;
