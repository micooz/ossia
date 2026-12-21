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

#[derive(Clone, Copy)]
pub(super) enum Model {
    Piano(&'static crate::mobimml_piano::Release),
    Dettato(&'static crate::dettato::Release),
    Transkun(&'static crate::transkun::Release),
    BasicPitch(&'static crate::basic_pitch::Release),
    Rosvot(&'static crate::rosvot::Release),
}

impl Model {
    fn id(self) -> &'static str {
        match self {
            Self::Piano(_) => "mobimml-piano",
            Self::Dettato(_) => "dettato",
            Self::Transkun(_) => "transkun",
            Self::BasicPitch(_) => "basic-pitch",
            Self::Rosvot(_) => "rosvot",
        }
    }

    pub(super) fn metadata(self) -> ossia_types::AudioTranscriptionModel {
        let (repository, revision, adapter_version) = match self {
            Self::Piano(r) => (r.repository, r.revision, r.adapter_version),
            Self::Dettato(r) => (r.repository, r.revision, crate::dettato::ADAPTER_VERSION),
            Self::Transkun(r) => (r.repository, r.revision, crate::transkun::ADAPTER_VERSION),
            Self::BasicPitch(r) => (
                r.repository,
                r.revision,
                crate::basic_pitch::ADAPTER_VERSION,
            ),
            Self::Rosvot(r) => (r.repository, r.revision, crate::rosvot::ADAPTER_VERSION),
        };
        ossia_types::AudioTranscriptionModel {
            model: repository.into(),
            variant: None,
            instruments: None,
            revision: revision.into(),
            runtime: "ONNX Runtime 1.31 CPU".into(),
            adapter_version: adapter_version.into(),
        }
    }

    fn fingerprint(self) -> ContentHash {
        match self {
            Self::Piano(r) => super::super::model_services::mobimml_piano_release_fingerprint(r),
            Self::Dettato(r) => crate::dettato::fingerprint(r),
            Self::Transkun(r) => crate::transkun::fingerprint(r),
            Self::BasicPitch(r) => crate::basic_pitch::fingerprint(r),
            Self::Rosvot(r) => crate::rosvot::fingerprint(r),
        }
    }

    fn path(self, home: &Path) -> PathBuf {
        match self {
            Self::Piano(r) => crate::mobimml_piano::release_dir(home, r).join(r.filename),
            Self::Dettato(r) => crate::dettato::release_dir(home, r),
            Self::Transkun(r) => crate::transkun::release_dir(home, r),
            Self::BasicPitch(r) => crate::basic_pitch::release_dir(home, r),
            Self::Rosvot(r) => crate::rosvot::release_dir(home, r),
        }
    }

    fn verify(self, home: &Path, context: &RunContext) -> Result<()> {
        let path = self.path(home);
        match self {
            Self::Piano(r) => verify_file(&path, r.size, r.sha256, context)?,
            Self::Dettato(r) | Self::Transkun(r) | Self::BasicPitch(r) | Self::Rosvot(r) => {
                for (name, size, sha) in r.files {
                    verify_file(&path.join(name), *size, sha, context)?;
                }
            }
        }
        Ok(())
    }
}

fn cache(model: Model, root: &Path, hash: &ContentHash) -> PathBuf {
    match model {
        Model::Piano(r) => root.join(format!(
            "{hash}-{}-{}-{}",
            r.revision, r.adapter_version, r.sha256
        )),
        Model::Dettato(r) => root.join(format!(
            "{hash}-{}-{}-{}",
            r.revision,
            crate::dettato::ADAPTER_VERSION,
            model.fingerprint()
        )),
        Model::Transkun(r) => root.join(format!(
            "{hash}-{}-{}-{}",
            r.revision,
            crate::transkun::ADAPTER_VERSION,
            model.fingerprint()
        )),
        Model::BasicPitch(r) => root.join(format!(
            "{hash}-{}-{}-{}",
            r.revision,
            crate::basic_pitch::ADAPTER_VERSION,
            model.fingerprint()
        )),
        Model::Rosvot(r) => root.join(format!(
            "{hash}-{}-{}-{}",
            r.revision,
            crate::rosvot::ADAPTER_VERSION,
            model.fingerprint()
        )),
    }
}

pub(super) fn confirmed(
    home: &Path,
    input: &[u8],
    confirmation: &ContentHash,
) -> Option<&'static str> {
    confirmed_cache(home, &ContentHash::of(input), confirmation).map(|(model, _)| model.id())
}

fn confirmed_cache(
    home: &Path,
    hash: &ContentHash,
    confirmation: &ContentHash,
) -> Option<(Model, PathBuf)> {
    crate::mobimml_piano::RELEASES
        .iter()
        .rev()
        .map(Model::Piano)
        .chain(crate::dettato::RELEASES.iter().rev().map(Model::Dettato))
        .chain(crate::transkun::RELEASES.iter().rev().map(Model::Transkun))
        .chain(
            crate::basic_pitch::RELEASES
                .iter()
                .rev()
                .map(Model::BasicPitch),
        )
        .chain(crate::rosvot::RELEASES.iter().rev().map(Model::Rosvot))
        .find_map(|model| {
            let root = home.join("imports/audio").join(model.id());
            let path = cache(model, &root, hash);
            path.join(format!("confirmation-{confirmation}"))
                .is_file()
                .then_some((model, path))
        })
}

pub(super) fn transcribe(
    home: &Path,
    model: Model,
    input: &[u8],
    confirmation: Option<&ContentHash>,
    context: &RunContext,
) -> Result<(Vec<u8>, PathBuf, PathBuf, Model)> {
    let preferences = crate::preferences::load(home)?;
    let enabled = match model {
        Model::Piano(_) => preferences.mobimml_piano_enabled,
        Model::Dettato(_) => preferences.dettato_enabled,
        Model::Transkun(_) => preferences.transkun_enabled,
        Model::BasicPitch(_) => preferences.basic_pitch_enabled,
        Model::Rosvot(_) => preferences.rosvot_enabled,
    };
    if !enabled || (confirmation.is_none() && !model.path(home).exists()) {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Audio transcription is not enabled and installed",
        ));
    }
    if context.model_service_config.as_ref() != Some(&model.fingerprint()) {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "Audio model changed; submit the operation again",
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
    let root = home.join("imports/audio").join(model.id());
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
        confirmed_cache(home, &hash, token)
            .filter(|(found, _)| found.id() == model.id())
            .ok_or_else(|| {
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
    model.verify(home, context)?;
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
        .arg(model.id())
        .arg(model.path(home))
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
            serde_json::json!({"tool":model.id(),"phase":"spawn"}),
        );
        AppError::new(
            ErrorCode::RuntimeUnavailable,
            format!("Cannot start {} worker: {e}", model.id()),
        )
    })?;
    let status = super::super::worker::wait_audio(
        &mut child,
        &log_path,
        &progress_path,
        model.id(),
        context,
    )?;
    context.report_progress("validating-audio-transcription", None);
    if !status.success() {
        return Err(AppError::new(
            ErrorCode::CompileFailed,
            format!(
                "{} worker failed: {}",
                model.id(),
                fs::read_to_string(&log_path).unwrap_or_default().trim()
            ),
        ));
    }
    if fs::metadata(&output).map_err(crate::storage)?.len() > 32 * 1024 * 1024 {
        return Err(crate::invalid("Audio MIDI output is too large"));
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

fn verify_file(path: &Path, size: u64, sha256: &str, context: &RunContext) -> Result<()> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = fs::File::open(path).map_err(crate::storage)?;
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
        if total > size {
            return Err(crate::storage("Audio model size mismatch"));
        }
        hash.update(&buffer[..n]);
    }
    let actual = hash
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if total != size || actual != sha256 {
        return Err(crate::storage("Audio model checksum mismatch"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/core/audio/local.rs"]
mod tests;
