use crate::{AppError, ErrorCode, Result};
use ossia_engine::RunContext;
use ossia_types::{Diagnostic, OmrSourceFormat, Severity};
use std::{fs, path::Path, sync::Mutex, time::Duration};

static LOCAL_WORKER: Mutex<()> = Mutex::new(());

pub(super) fn transcribe(
    home: &Path,
    format: OmrSourceFormat,
    input: &[u8],
    context: &RunContext,
) -> Result<(Vec<u8>, Vec<Diagnostic>)> {
    ossia_models::formats::validate(format, None, None, input)?;
    context.timing_stage(Some("waiting-for-model"));
    let _guard = loop {
        context.check()?;
        match LOCAL_WORKER.try_lock() {
            Ok(guard) => break guard,
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(_) => {
                return Err(AppError::new(
                    ErrorCode::RuntimeUnavailable,
                    "Local transcription worker is unavailable",
                ))
            }
        }
    };
    context.timing_stage(Some("preparing-model"));
    let _lease = crate::model_lease::shared(home, "audiveris").map_err(crate::storage)?;
    let preferences = crate::preferences::load(home)?;
    let executable = super::services::executable(home).ok_or_else(|| {
        AppError::new(
            ErrorCode::OmrConfigurationInvalid,
            "Audiveris is not installed or not supported on this platform",
        )
    })?;
    let languages = super::services::languages(home, &preferences);
    fs::create_dir_all(crate::model_paths::tessdata(home)).map_err(crate::storage)?;
    let jobs = home.join("omr/jobs");
    fs::create_dir_all(&jobs).map_err(crate::storage)?;
    let job = tempfile::Builder::new()
        .prefix("local-")
        .tempdir_in(&jobs)
        .map_err(crate::storage)?;
    let extension = match format {
        OmrSourceFormat::Pdf => "pdf",
        OmrSourceFormat::Png => "png",
        OmrSourceFormat::Jpeg => "jpg",
        OmrSourceFormat::Tiff => "tiff",
    };
    let source = job.path().join(format!("input.{extension}"));
    fs::write(&source, input).map_err(crate::storage)?;
    let tessdata = if languages.is_empty() {
        let path = job.path().join("tessdata");
        fs::create_dir_all(&path).map_err(crate::storage)?;
        path
    } else {
        crate::model_paths::tessdata(home)
    };
    let config = ossia_models::audiveris::process::ProcessConfig {
        audiveris_bin: executable,
        tessdata_dir: tessdata,
        languages: languages.iter().map(|s| (*s).to_string()).collect(),
        max_job_seconds: 30 * 60,
        log_limit_bytes: 4 * 1024 * 1024,
        temporary_log: true,
    };
    context.timing_stage(Some("model-inference"));
    let (_, mut diagnostics) = ossia_models::audiveris::transcribe(
        job.path(),
        &source,
        &config,
        &|| context.check(),
        &|| {},
    )?;
    context.timing_stage(Some("validating-model-output"));
    if languages.is_empty() {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message:
                "No OCR language data is enabled and installed; text recognition is unavailable"
                    .into(),
            raw_position: None,
            position: None,
        });
    } else if languages.len() < preferences.audiveris_languages.len() {
        diagnostics.push(Diagnostic {
            severity: Severity::Warning,
            message: "Some enabled OCR languages are not installed; their text may be missing"
                .into(),
            raw_position: None,
            position: None,
        });
    }
    let bytes = fs::read(job.path().join("out/result.xml")).map_err(crate::storage)?;
    Ok((bytes, diagnostics))
}
