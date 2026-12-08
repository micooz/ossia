use super::muscriptor::{atomic_write, discard_corrupt, WORKER};
use crate::{AppError, ErrorCode, Result};
use ossia_engine::RunContext;
use ossia_types::ContentHash;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

fn cache(model: &crate::mobimml_piano::Release, root: &Path, hash: &ContentHash) -> PathBuf {
    root.join(format!(
        "{hash}-{}-{}-{}",
        model.revision, model.adapter_version, model.sha256
    ))
}

pub(super) fn confirmed(home: &Path, input: &[u8], confirmation: &ContentHash) -> bool {
    confirmed_cache(home, input, confirmation).is_some()
}

fn confirmed_cache(
    home: &Path,
    input: &[u8],
    confirmation: &ContentHash,
) -> Option<(&'static crate::mobimml_piano::Release, PathBuf)> {
    let root = home.join("imports/audio/mobimml-piano");
    let hash = ContentHash::of(input);
    crate::mobimml_piano::RELEASES
        .iter()
        .rev()
        .find_map(|model| {
            let path = cache(model, &root, &hash);
            path.join(format!("confirmation-{confirmation}"))
                .is_file()
                .then_some((model, path))
        })
}

pub(super) fn transcribe(
    home: &Path,
    model: &'static crate::mobimml_piano::Release,
    input: &[u8],
    confirmation: Option<&ContentHash>,
    context: &RunContext,
) -> Result<(
    Vec<u8>,
    PathBuf,
    PathBuf,
    &'static crate::mobimml_piano::Release,
)> {
    let preferences = crate::preferences::load(home)?;
    if !preferences.mobimml_piano_enabled
        || (confirmation.is_none() && !crate::mobimml_piano::installed(home))
    {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Piano transcription is not enabled and installed",
        ));
    }
    if context.model_service_config.as_ref()
        != Some(&super::super::model_services::mobimml_piano_release_fingerprint(model))
    {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "Piano model changed; submit the operation again",
        ));
    }
    context.report_progress("waiting-for-audio-model", None);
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
                    "Audio worker is unavailable",
                ))
            }
        }
    };
    context.report_progress("preparing-audio-transcription", None);
    let root = home.join("imports/audio/mobimml-piano");
    fs::create_dir_all(&root).map_err(crate::storage)?;
    let hash = ContentHash::of(input);
    let source = root.join(format!("{hash}.wav"));
    if !source.exists() {
        atomic_write(&source, input)?;
    }
    if ContentHash::of(&fs::read(&source).map_err(crate::storage)?) != hash {
        discard_corrupt(&root, &source)?;
        return Err(crate::storage(
            "Retained audio was damaged; retry to transcribe again",
        ));
    }
    let (cache_model, cache) = if let Some(token) = confirmation {
        confirmed_cache(home, input, token).ok_or_else(|| {
            AppError::new(
                ErrorCode::Conflict,
                "Audio confirmation result is unavailable; convert again",
            )
        })?
    } else {
        (model, cache(model, &root, &hash))
    };
    let retained = cache.join("output.mid");
    if retained.exists() {
        if fs::metadata(&retained).map_err(crate::storage)?.len() > 32 * 1024 * 1024 {
            discard_corrupt(&root, &cache)?;
            return Err(crate::storage("Retained audio MIDI exceeds the size limit"));
        }
        let midi = fs::read(&retained).map_err(crate::storage)?;
        if fs::read_to_string(cache.join("output.sha256")).unwrap_or_default()
            != ContentHash::of(&midi).as_str()
            || ossia_score::parse_midi(&midi).is_err()
        {
            discard_corrupt(&root, &cache)?;
            return Err(crate::storage(
                "Retained audio MIDI was damaged; retry to transcribe again",
            ));
        }
        fs::File::options()
            .write(true)
            .open(&retained)
            .and_then(|f| f.set_modified(std::time::SystemTime::now()))
            .map_err(crate::storage)?;
        context.report_progress("reusing-audio-transcription", None);
        return Ok((midi, retained, source, cache_model));
    }
    if cache.exists() {
        discard_corrupt(&root, &cache)?;
        return Err(crate::storage(
            "Retained audio MIDI was incomplete; retry to transcribe again",
        ));
    }
    if confirmation.is_some() {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "Audio confirmation result is unavailable; convert again",
        ));
    }
    verify_model(home, model, context)?;
    let job = tempfile::Builder::new()
        .prefix(".audio-")
        .tempdir_in(&root)
        .map_err(crate::storage)?;
    let output = job.path().join("output.mid");
    let log_path = job.path().join("worker.log");
    let progress_path = job.path().join("progress.json");
    let log = fs::File::create(&log_path).map_err(crate::storage)?;
    let mut command = Command::new(std::env::current_exe().map_err(crate::storage)?);
    command
        .arg("__audio_worker")
        .arg("mobimml-piano")
        .arg(crate::mobimml_piano::release_dir(home, model).join(model.filename))
        .arg(&source)
        .arg(&output)
        .env(
            ossia_models::audio_progress::PROGRESS_FILE_ENV,
            &progress_path,
        )
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(crate::storage)?)
        .stderr(log);
    context.report_progress("transcribing-audio", None);
    let mut child = ossia_process::ProcessTree::spawn(&mut command).map_err(|e| {
        crate::diagnostics::event(
            "warn",
            "model.worker_failed",
            serde_json::json!({"tool":"piano","phase":"spawn"}),
        );
        AppError::new(
            ErrorCode::RuntimeUnavailable,
            format!("Cannot start piano worker: {e}"),
        )
    })?;
    let status =
        super::super::worker::wait_audio(&mut child, &log_path, &progress_path, "Piano", context)?;
    context.report_progress("validating-audio-transcription", None);
    if !status.success() {
        return Err(AppError::new(
            ErrorCode::CompileFailed,
            format!(
                "Piano worker failed: {}",
                fs::read_to_string(&log_path).unwrap_or_default().trim()
            ),
        ));
    }
    if fs::metadata(&output).map_err(crate::storage)?.len() > 32 * 1024 * 1024 {
        return Err(crate::invalid("Piano MIDI output is too large"));
    }
    let midi = fs::read(&output).map_err(crate::storage)?;
    ossia_score::parse_midi(&midi)?;
    fs::write(
        job.path().join("output.sha256"),
        ContentHash::of(&midi).as_str(),
    )
    .map_err(crate::storage)?;
    fs::remove_file(&log_path).map_err(crate::storage)?;
    if progress_path.exists() {
        fs::remove_file(&progress_path).map_err(crate::storage)?;
    }
    fs::rename(job.path(), &cache).map_err(crate::storage)?;
    Ok((midi, retained, source, model))
}

fn verify_model(
    home: &Path,
    model: &crate::mobimml_piano::Release,
    context: &RunContext,
) -> Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file =
        fs::File::open(crate::mobimml_piano::release_dir(home, model).join(model.filename))
            .map_err(crate::storage)?;
    let mut hash = Sha256::new();
    let mut total = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        context.check()?;
        let n = file.read(&mut buffer).map_err(crate::storage)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > model.size {
            return Err(crate::storage("Piano model size mismatch"));
        }
        hash.update(&buffer[..n]);
    }
    let actual = hash
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if total != model.size || actual != model.sha256 {
        return Err(crate::storage("Piano model checksum mismatch"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/core/audio/mobimml_piano.rs"]
mod tests;
