//! Supervise the local homr ONNX worker.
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

pub(super) fn transcribe(
    home: &Path,
    format: OmrSourceFormat,
    input: &[u8],
    context: &RunContext,
) -> Result<(Vec<u8>, Vec<Diagnostic>)> {
    ossia_models::formats::validate(format, None, None, input)?;
    if format == OmrSourceFormat::Tiff {
        return Err(crate::invalid("homr does not support TIFF input"));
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
                    "homr worker is unavailable",
                ))
            }
        }
    };
    let _lease = crate::model_lease::shared(home, "homr").map_err(crate::storage)?;
    let release = crate::homr::active(home);
    if release.models.len() != 3 {
        return Err(crate::storage("invalid homr model release"));
    }
    if !crate::preferences::load(home)?.homr_enabled || !crate::homr::installed(home) {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "homr is not enabled and installed",
        ));
    }
    if context.model_service_config.as_ref()
        != Some(&ossia_types::ContentHash::of(release.revision.as_bytes()))
    {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "homr model changed; submit the operation again",
        ));
    }
    context.report_progress("preparing-score-model", None);
    crate::homr::verify_with(home, &|| {
        context
            .check()
            .map_err(|error| io::Error::other(error.message))
    })
    .map_err(|error| {
        context
            .check()
            .err()
            .unwrap_or_else(|| crate::storage(error))
    })?;
    let jobs = home.join("omr/jobs");
    fs::create_dir_all(&jobs).map_err(crate::storage)?;
    let job = tempfile::Builder::new()
        .prefix("homr-")
        .tempdir_in(jobs)
        .map_err(crate::storage)?;
    let extension = match format {
        OmrSourceFormat::Pdf => "pdf",
        OmrSourceFormat::Png => "png",
        OmrSourceFormat::Jpeg => "jpg",
        OmrSourceFormat::Tiff => unreachable!(),
    };
    let source = job.path().join(format!("input.{extension}"));
    fs::write(&source, input).map_err(crate::storage)?;
    let output = job.path().join("result.musicxml");
    let log_path = job.path().join("worker.log");
    let progress_path = job.path().join("progress.json");
    let log = fs::File::create(&log_path).map_err(crate::storage)?;
    let mut command = Command::new(std::env::current_exe().map_err(crate::storage)?);
    command
        .arg("__homr_worker")
        .arg(crate::homr::release_path(home, release))
        .arg(&output)
        .args(release.models.iter().map(|model| model.file))
        .arg(&source)
        .env(
            ossia_models::score_progress::PROGRESS_FILE_ENV,
            &progress_path,
        )
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(crate::storage)?)
        .stderr(log);
    context.report_progress("preparing-score-pages", None);
    let mut child = ossia_process::ProcessTree::spawn(&mut command).map_err(|error| {
        AppError::new(
            ErrorCode::RuntimeUnavailable,
            format!("Cannot start homr worker: {error}"),
        )
    })?;
    super::copisteria::wait_worker(&mut child, &log_path, &progress_path, context, "homr")?;
    child.terminate();
    if fs::metadata(&output).map_err(crate::storage)?.len() > 128 * 1024 * 1024 {
        return Err(crate::invalid("homr output is too large"));
    }
    context.report_progress("validating-score", None);
    let xml = fs::read(output).map_err(crate::storage)?;
    ossia_models::musicxml::validate_score(&xml)?;
    Ok((
        xml,
        vec![Diagnostic {
            severity: Severity::Warning,
            message: "homr does not recognize every notation symbol; review the imported score"
                .into(),
            raw_position: None,
            position: None,
        }],
    ))
}
