use crate::{AppError, ErrorCode, Result};
use ossia_engine::RunContext;
use ossia_types::{ContentHash, MuscriptorVariant};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::Duration,
};

pub(super) static WORKER: Mutex<()> = Mutex::new(());

#[cfg(test)]
fn cache_path(
    root: &Path,
    hash: &ContentHash,
    variant: MuscriptorVariant,
    options: Option<&ossia_types::AudioOptions>,
) -> PathBuf {
    let model = crate::muscriptor::model(variant);
    cache_path_for(root, hash, variant, options, &model)
}

fn cache_path_for(
    root: &Path,
    hash: &ContentHash,
    variant: MuscriptorVariant,
    options: Option<&ossia_types::AudioOptions>,
    model: &crate::muscriptor::Model,
) -> PathBuf {
    let base = if variant == MuscriptorVariant::MediumInt4 {
        format!("{hash}-{}-{}", model.revision, model.adapter_version)
    } else {
        format!(
            "{hash}-{}-{}-{}",
            model.revision,
            variant.id(),
            model.adapter_version
        )
    };
    match options.and_then(|o| o.instruments.as_ref()) {
        Some(instruments) => root.join(format!(
            "{base}-{}",
            ContentHash::of(&serde_json::to_vec(instruments).expect("instrument names serialize"))
        )),
        None if variant == MuscriptorVariant::MediumInt4 => root.join(format!(
            "{base}-{}",
            ContentHash::of(b"muscriptor-medium-int4-unconditioned")
        )),
        None => root.join(base),
    }
}

fn legacy_int4_cache(root: &Path, hash: &ContentHash) -> PathBuf {
    let model = crate::muscriptor::model(MuscriptorVariant::MediumInt4);
    root.join(format!(
        "{hash}-{}-{}",
        model.revision,
        crate::muscriptor::ADAPTER_VERSION
    ))
}

fn legacy_variant_cache(
    root: &Path,
    hash: &ContentHash,
    variant: MuscriptorVariant,
    options: Option<&ossia_types::AudioOptions>,
) -> Option<PathBuf> {
    let revision = match variant {
        MuscriptorVariant::SmallFp32 => "15dd43dd431b7b12c0fb2f771bb57dea0cc2d7fa",
        MuscriptorVariant::MediumFp16 => "89d0c7a60707c5442cd68046c98f28dbf94e0dbd",
        MuscriptorVariant::MediumInt4 | MuscriptorVariant::MediumFp8 => return None,
    };
    let base = format!("{hash}-{revision}-{}", crate::muscriptor::ADAPTER_VERSION);
    Some(match options.and_then(|o| o.instruments.as_ref()) {
        Some(instruments) => root.join(format!(
            "{base}-{}",
            ContentHash::of(&serde_json::to_vec(instruments).expect("instrument names serialize"))
        )),
        None => root.join(base),
    })
}

fn confirmed_cache(
    home: &Path,
    input: &[u8],
    confirmation: &ContentHash,
    options: Option<&ossia_types::AudioOptions>,
) -> Option<(MuscriptorVariant, PathBuf, crate::muscriptor::Model)> {
    let root = home.join("imports/audio/muscriptor");
    let hash = ContentHash::of(input);
    let marker = format!("confirmation-{confirmation}");
    crate::muscriptor::VARIANTS
        .into_iter()
        .chain(std::iter::once(MuscriptorVariant::MediumInt4))
        .find_map(|variant| {
            for model in crate::muscriptor::releases(variant).iter().rev() {
                let current = cache_path_for(&root, &hash, variant, options, model);
                if current.join(&marker).is_file() {
                    return Some((variant, current, *model));
                }
            }
            if let Some(old) = legacy_variant_cache(&root, &hash, variant, options) {
                if old.join(&marker).is_file() {
                    return Some((variant, old, crate::muscriptor::releases(variant)[0]));
                }
            }
            if variant == MuscriptorVariant::MediumInt4
                && options.and_then(|o| o.instruments.as_ref()).is_none()
            {
                let old = legacy_int4_cache(&root, &hash);
                if old.join(&marker).is_file() {
                    return Some((variant, old, crate::muscriptor::model(variant)));
                }
            }
            None
        })
}

pub(super) fn confirmed_variant(
    home: &Path,
    input: &[u8],
    confirmation: &ContentHash,
    options: Option<&ossia_types::AudioOptions>,
) -> Option<MuscriptorVariant> {
    confirmed_cache(home, input, confirmation, options).map(|(variant, _, _)| variant)
}

pub(super) fn transcribe(
    home: &Path,
    input: &[u8],
    confirmation: Option<&ContentHash>,
    context: &RunContext,
) -> Result<(
    Vec<u8>,
    PathBuf,
    PathBuf,
    MuscriptorVariant,
    crate::muscriptor::Model,
)> {
    let preferences = crate::preferences::load(home)?;
    let selected = context
        .model_service
        .as_deref()
        .and_then(super::super::model_services::muscriptor_variant)
        .ok_or_else(|| crate::invalid("unknown MuScriptor model"))?;
    let _lease = crate::model_lease::shared(home, crate::muscriptor::lease_name(selected))
        .map_err(crate::storage)?;
    let selected_model = crate::muscriptor::active(home, selected);
    if context.model_service_config.as_ref()
        != Some(
            &super::super::model_services::muscriptor_release_fingerprint(
                selected,
                &selected_model,
            ),
        )
    {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "MuScriptor model changed; submit the operation again",
        ));
    }
    let root = home.join("imports/audio/muscriptor");
    let hash = ContentHash::of(input);
    let variant = if let Some(confirmation) = confirmation {
        confirmed_variant(home, input, confirmation, context.audio_options.as_ref()).ok_or_else(
            || {
                AppError::new(
                    ErrorCode::Conflict,
                    "Audio confirmation result is unavailable; convert again",
                )
            },
        )?
    } else {
        selected
    };
    let model = if variant == selected {
        selected_model
    } else {
        crate::muscriptor::active(home, variant)
    };
    if !preferences.muscriptor_enabled
        || (confirmation.is_none()
            && (!preferences.muscriptor_models().contains(&selected)
                || !crate::muscriptor::installed(home, variant)))
    {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "MuScriptor is not enabled and installed",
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
    fs::create_dir_all(&root).map_err(crate::storage)?;
    let source = root.join(format!("{hash}.wav"));
    let (cache_model, cache) = if let Some(token) = confirmation {
        confirmed_cache(home, input, token, context.audio_options.as_ref())
            .map(|(_, path, cached_model)| (cached_model, path))
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::Conflict,
                    "Audio confirmation result is unavailable; convert again",
                )
            })?
    } else {
        (
            model,
            cache_path_for(
                &root,
                &hash,
                variant,
                context.audio_options.as_ref(),
                &model,
            ),
        )
    };
    let retained = cache.join("output.mid");
    if !source.exists() {
        atomic_write(&source, input)?;
    }
    if fs::metadata(&source).map_err(crate::storage)?.len() != input.len() as u64
        || ContentHash::of(&fs::read(&source).map_err(crate::storage)?) != hash
    {
        discard_corrupt(&root, &source)?;
        return Err(crate::storage(
            "Retained audio was damaged; retry to transcribe again",
        ));
    }
    let digest = cache.join("output.sha256");
    if retained.exists() {
        if fs::metadata(&retained).map_err(crate::storage)?.len() > 32 * 1024 * 1024 {
            discard_corrupt(&root, &cache)?;
            return Err(crate::storage(
                "Retained audio MIDI exceeds the size limit; retry to transcribe again",
            ));
        }
        let midi = fs::read(&retained).map_err(crate::storage)?;
        let expected = fs::read_to_string(&digest).unwrap_or_default();
        if expected != ContentHash::of(&midi).as_str() || ossia_score::parse_midi(&midi).is_err() {
            discard_corrupt(&root, &cache)?;
            return Err(crate::storage(
                "Retained audio MIDI was damaged; retry to transcribe again",
            ));
        }
        fs::File::options()
            .write(true)
            .open(&retained)
            .and_then(|file| file.set_modified(std::time::SystemTime::now()))
            .map_err(crate::storage)?;
        context.report_progress("reusing-audio-transcription", None);
        return Ok((midi, retained, source, variant, cache_model));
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
    verify_model(home, variant, &model, context)?;
    let job = tempfile::Builder::new()
        .prefix(".audio-")
        .tempdir_in(&root)
        .map_err(crate::storage)?;
    let output = job.path().join("output.mid");
    let log_path = job.path().join("worker.log");
    let progress_path = job.path().join("progress.json");
    let log = fs::File::create(&log_path).map_err(crate::storage)?;
    let executable = std::env::current_exe().map_err(crate::storage)?;
    let mut command = Command::new(executable);
    command.arg("__audio_worker").arg("muscriptor");
    if let Some(worker) = model.worker {
        command.arg(worker);
    }
    command
        .arg(crate::muscriptor::release_dir(home, variant, &model))
        .arg(&source)
        .arg(&output)
        .env(
            ossia_models::audio_progress::PROGRESS_FILE_ENV,
            &progress_path,
        )
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(crate::storage)?)
        .stderr(log);
    if let Some(instruments) = context
        .audio_options
        .as_ref()
        .and_then(|o| o.instruments.as_ref())
    {
        command.arg(serde_json::to_string(instruments).map_err(crate::storage)?);
    }
    context.report_progress("transcribing-audio", None);
    let mut child = ossia_process::ProcessTree::spawn(&mut command).map_err(|error| {
        crate::diagnostics::event(
            "warn",
            "model.worker_failed",
            serde_json::json!({"tool":"muscriptor","model":variant,"phase":"spawn"}),
        );
        AppError::new(
            ErrorCode::RuntimeUnavailable,
            format!("Cannot start MuScriptor worker: {error}"),
        )
    })?;
    let status = super::super::worker::wait_audio(
        &mut child,
        &log_path,
        &progress_path,
        "MuScriptor",
        context,
    )?;
    context.report_progress("validating-audio-transcription", None);
    if !status.success() {
        let log = fs::read_to_string(&log_path).unwrap_or_default();
        return Err(AppError::new(
            ErrorCode::CompileFailed,
            format!("MuScriptor worker failed: {}", log.trim()),
        ));
    }
    if fs::metadata(&output).map_err(crate::storage)?.len() > 32 * 1024 * 1024 {
        return Err(crate::invalid("MuScriptor MIDI output is too large"));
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
    Ok((midi, retained, source, variant, model))
}

pub(super) fn discard_corrupt(root: &Path, path: &Path) -> Result<()> {
    let cleanup = tempfile::Builder::new()
        .prefix(".invalid-")
        .tempdir_in(root)
        .map_err(crate::storage)?;
    fs::rename(path, cleanup.path().join("item")).map_err(crate::storage)?;
    Ok(())
}

pub(super) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut file = tempfile::NamedTempFile::new_in(
        path.parent()
            .ok_or_else(|| crate::invalid("invalid audio path"))?,
    )
    .map_err(crate::storage)?;
    file.write_all(bytes).map_err(crate::storage)?;
    match file.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(crate::storage(error.error)),
    }
}

fn verify_model(
    home: &Path,
    variant: MuscriptorVariant,
    model: &crate::muscriptor::Model,
    context: &RunContext,
) -> Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    for (name, size, expected) in model.files {
        let mut file =
            fs::File::open(crate::muscriptor::release_dir(home, variant, model).join(name))
                .map_err(crate::storage)?;
        let mut hash = Sha256::new();
        let mut total = 0u64;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            context.check()?;
            let count = file.read(&mut buffer).map_err(crate::storage)?;
            if count == 0 {
                break;
            }
            total += count as u64;
            if total > *size {
                return Err(crate::storage("MuScriptor model size mismatch"));
            }
            hash.update(&buffer[..count]);
        }
        let actual: String = hash
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if total != *size || actual != *expected {
            return Err(crate::storage("MuScriptor model checksum mismatch"));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/core/audio/muscriptor.rs"]
mod tests;
