use super::super::worker::{configure_worker, terminate};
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

fn cache(root: &Path, hash: &ContentHash) -> PathBuf {
    root.join(format!(
        "{hash}-{}-{}-{}",
        crate::mobimml_piano::REVISION,
        crate::mobimml_piano::ADAPTER_VERSION,
        crate::mobimml_piano::SHA256
    ))
}

pub(super) fn confirmed(home: &Path, input: &[u8], confirmation: &ContentHash) -> bool {
    cache(
        &home.join("imports/audio/mobimml-piano"),
        &ContentHash::of(input),
    )
    .join(format!("confirmation-{confirmation}"))
    .is_file()
}

pub(super) fn transcribe(
    home: &Path,
    input: &[u8],
    confirmation: Option<&ContentHash>,
    context: &RunContext,
) -> Result<(Vec<u8>, PathBuf, PathBuf)> {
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
        != Some(&super::super::model_services::mobimml_piano_fingerprint())
    {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "Piano model changed; submit the operation again",
        ));
    }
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
    let cache = cache(&root, &hash);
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
        return Ok((midi, retained, source));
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
    verify_model(home, context)?;
    let job = tempfile::Builder::new()
        .prefix(".audio-")
        .tempdir_in(&root)
        .map_err(crate::storage)?;
    let output = job.path().join("output.mid");
    let log_path = job.path().join("worker.log");
    let log = fs::File::create(&log_path).map_err(crate::storage)?;
    let mut command = Command::new(std::env::current_exe().map_err(crate::storage)?);
    command
        .arg("__audio_worker")
        .arg("mobimml-piano")
        .arg(crate::mobimml_piano::model_dir(home).join(crate::mobimml_piano::FILENAME))
        .arg(&source)
        .arg(&output)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(crate::storage)?)
        .stderr(log);
    configure_worker(&mut command);
    let mut child = command.spawn().map_err(|e| {
        AppError::new(
            ErrorCode::RuntimeUnavailable,
            format!("Cannot start piano worker: {e}"),
        )
    })?;
    let status = loop {
        if let Err(error) = context.check() {
            terminate(&mut child);
            return Err(error);
        }
        if fs::metadata(&log_path).is_ok_and(|m| m.len() > 1024 * 1024) {
            terminate(&mut child);
            return Err(AppError::new(
                ErrorCode::CompileFailed,
                "Piano worker log exceeded its limit",
            ));
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                terminate(&mut child);
                return Err(crate::storage(error));
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    };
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
    fs::rename(job.path(), &cache).map_err(crate::storage)?;
    Ok((midi, retained, source))
}

fn verify_model(home: &Path, context: &RunContext) -> Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file =
        fs::File::open(crate::mobimml_piano::model_dir(home).join(crate::mobimml_piano::FILENAME))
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
        if total > crate::mobimml_piano::SIZE {
            return Err(crate::storage("Piano model size mismatch"));
        }
        hash.update(&buffer[..n]);
    }
    let actual = hash
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if total != crate::mobimml_piano::SIZE || actual != crate::mobimml_piano::SHA256 {
        return Err(crate::storage("Piano model checksum mismatch"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/core/audio/mobimml_piano.rs"]
mod tests;
