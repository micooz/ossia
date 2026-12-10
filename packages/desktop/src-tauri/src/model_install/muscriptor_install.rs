use ossia_backend::{AppError, ErrorCode, Result};
use ossia_types::{MuscriptorInstallStatus, MuscriptorModelStatus, MuscriptorVariant};
use sha2::{Digest, Sha256};

fn install_lock(variant: MuscriptorVariant) -> &'static tokio::sync::Mutex<()> {
    static SMALL_FP32: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    static MEDIUM_INT4: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    static MEDIUM_FP16: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    static MEDIUM_FP8: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    match variant {
        MuscriptorVariant::SmallFp32 => &SMALL_FP32,
        MuscriptorVariant::MediumInt4 => &MEDIUM_INT4,
        MuscriptorVariant::MediumFp16 => &MEDIUM_FP16,
        MuscriptorVariant::MediumFp8 => &MEDIUM_FP8,
    }
}

use std::{
    collections::HashMap,
    fs::{self, File},
    io::Write,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Default, Clone)]
pub(crate) struct Manager {
    tasks: Arc<Mutex<HashMap<MuscriptorVariant, Arc<Mutex<State>>>>>,
}
#[derive(Default)]
struct State {
    generation: u64,
    cancel: Option<tokio::sync::watch::Sender<bool>>,
    downloading: bool,
    waiting: bool,
    progress: u8,
    error: Option<String>,
    cleanup_error: Option<String>,
}

impl Manager {
    fn task(&self, model: MuscriptorVariant) -> Arc<Mutex<State>> {
        self.tasks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(model)
            .or_default()
            .clone()
    }

    pub fn status(&self, home: &Path) -> Result<MuscriptorInstallStatus> {
        let preferences = ossia_backend::preferences::load(home)?;
        let selected = preferences.muscriptor_models();
        let models: Vec<_> = ossia_backend::muscriptor::VARIANTS
            .into_iter()
            .map(|model| {
                let task = self.task(model);
                let installed = ossia_backend::muscriptor::installed_release(home, model);
                let verification_error = installed.as_ref().and_then(|release| {
                    ossia_backend::dependency_updates::muscriptor_error(home, model, release)
                });
                let target = ossia_backend::muscriptor::model(model);
                let state = task.lock().unwrap_or_else(|e| e.into_inner());
                MuscriptorModelStatus {
                    model,
                    recommended: model == MuscriptorVariant::MediumFp16,
                    enabled: selected.contains(&model),
                    installed: installed.is_some() && verification_error.is_none(),
                    installed_version: installed.map(|release| release.revision.to_owned()),
                    installed_source: installed.map(|release| release.repository.to_owned()),
                    target_version: target.revision.to_owned(),
                    target_source: target.repository.to_owned(),
                    update_available: verification_error.is_none()
                        && ossia_backend::dependency_updates::is_update(
                            installed.map(|release| release.revision),
                            target.revision,
                        ),
                    downloading: state.downloading,
                    waiting: state.waiting,
                    progress: state.progress,
                    error: state.error.clone().or(verification_error),
                    cleanup_error: state.cleanup_error.clone(),
                }
            })
            .collect();
        let model = selected
            .first()
            .copied()
            .unwrap_or(MuscriptorVariant::MediumFp16);
        let current = models.iter().find(|entry| entry.model == model).unwrap();
        Ok(MuscriptorInstallStatus {
            description_key: ossia_types::DependencyDescriptionKey::AudioModelDescription,
            model,
            installed_models: models
                .iter()
                .filter(|entry| entry.installed)
                .map(|entry| entry.model)
                .collect(),
            supported: ossia_backend::audio_models::supported(),
            enabled: preferences.muscriptor_enabled,
            installed: current.installed,
            downloading: current.downloading,
            progress: current.progress,
            error: current.error.clone(),
            models,
        })
    }

    pub fn cancel(&self, model: MuscriptorVariant) {
        let task = self.task(model);
        let mut state = task.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cancel) = state.cancel.take() {
            super::install_cancelled("muscriptor", Some(serde_json::json!(model)));
            let _ = cancel.send(true);
        }
        state.generation += 1;
        state.downloading = false;
        state.waiting = false;
        state.progress = 0;
        state.error = None;
    }

    pub fn cancel_downloading(&self) -> Vec<MuscriptorVariant> {
        let mut cancelled = Vec::new();
        for model in ossia_backend::muscriptor::VARIANTS {
            let task = self.task(model);
            let mut state = task.lock().unwrap_or_else(|e| e.into_inner());
            if state.downloading {
                if let Some(cancel) = state.cancel.take() {
                    super::install_cancelled("muscriptor", Some(serde_json::json!(model)));
                    let _ = cancel.send(true);
                }
                state.generation += 1;
                state.downloading = false;
                state.waiting = false;
                state.progress = 0;
                state.error = None;
                cancelled.push(model);
            }
        }
        cancelled
    }

    pub async fn delete(&self, home: &Path, model: MuscriptorVariant) -> Result<()> {
        self.cancel(model);
        let _install_guard = install_lock(model).lock().await;
        let _publisher = ossia_backend::model_lease::try_exclusive(
            home,
            &format!("install-{}", ossia_backend::muscriptor::lease_name(model)),
        )
        .map_err(failure)?
        .ok_or_else(|| failure("MuScriptor is being updated; retry shortly"))?;
        let _lease = ossia_backend::model_lease::try_mutation(
            home,
            ossia_backend::muscriptor::lease_name(model),
        )
        .map_err(failure)?
        .ok_or_else(|| failure("MuScriptor is in use; retry after the current task finishes"))?;
        let _preferences_guard = ossia_backend::preferences::lock(home)?;
        self.cancel(model);
        let mut preferences = ossia_backend::preferences::load(home)?;
        let mut models = preferences.muscriptor_models();
        models.retain(|item| *item != model);
        preferences.muscriptor_models = Some(models);
        ossia_backend::preferences::save(home, &preferences)?;
        for release in ossia_backend::muscriptor::releases(model) {
            remove_release(home, model, &release)?;
        }
        super::model_deleted("muscriptor", Some(serde_json::json!(model)));
        Ok(())
    }

    pub fn reinstall(&self, home: std::path::PathBuf, model: MuscriptorVariant) {
        self.cancel(model);
        if !ossia_backend::audio_models::supported() {
            return;
        }
        let inner = self.task(model);
        let mut state = inner.lock().unwrap_or_else(|e| e.into_inner());
        let generation = state.generation;
        let (sender, receiver) = tokio::sync::watch::channel(false);
        state.cancel = Some(sender);
        state.downloading = true;
        state.waiting = true;
        drop(state);
        let source = ossia_backend::preferences::load(&home).map(|p| p.update_source);
        tauri::async_runtime::spawn(async move {
            super::install_started("muscriptor", Some(serde_json::json!(model)));
            let started = std::time::Instant::now();
            let cancelled = receiver.clone();
            let result = match source {
                Ok(source) => {
                    install_from_source(&home, receiver, inner.clone(), generation, model, source)
                        .await
                }
                Err(error) => Err(error),
            };
            super::install_finished(
                "muscriptor",
                Some(serde_json::json!(model)),
                started,
                &result,
                *cancelled.borrow(),
            );
            let installed = result.is_ok();
            finish_install(&home, &inner, generation, model, result);
            if installed {
                start_cleanup(home, model, inner);
            }
        });
    }
    pub fn cleanup(&self, home: std::path::PathBuf, model: MuscriptorVariant) {
        start_cleanup(home, model, self.task(model));
    }
}

fn remove_release(
    home: &Path,
    variant: MuscriptorVariant,
    release: &ossia_backend::muscriptor::Model,
) -> Result<()> {
    match fs::remove_dir_all(ossia_backend::muscriptor::release_dir(
        home, variant, release,
    )) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failure(error)),
    }
}

fn start_cleanup(home: std::path::PathBuf, variant: MuscriptorVariant, state: Arc<Mutex<State>>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let guard = install_lock(variant).lock().await;
            let result = cleanup(&home, variant);
            drop(guard);
            match result {
                Ok(true) => {
                    state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .cleanup_error = None;
                    return;
                }
                Ok(false) => tokio::time::sleep(Duration::from_secs(1)).await,
                Err(error) => {
                    state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .cleanup_error = Some(error.message);
                    return;
                }
            }
        }
    });
}

fn cleanup(home: &Path, variant: MuscriptorVariant) -> Result<bool> {
    use ossia_backend::muscriptor as model;
    let target = model::model(variant);
    if model::installed_release(home, variant)
        .is_none_or(|release| release.revision != target.revision)
    {
        return Ok(true);
    }
    let obsolete: Vec<_> = model::releases(variant)
        .iter()
        .filter(|release| release.revision != target.revision)
        .map(|release| {
            ossia_backend::model_lease::Obsolete::Directory(model::release_dir(
                home, variant, release,
            ))
        })
        .collect();
    ossia_backend::model_lease::cleanup(
        home,
        model::lease_name(variant),
        &model::release_dir(home, variant, &target),
        target.files,
        &obsolete,
    )
    .map_err(failure)
}

fn finish_install(
    home: &Path,
    inner: &Mutex<State>,
    generation: u64,
    model: MuscriptorVariant,
    result: Result<()>,
) {
    let file_guard = ossia_backend::preferences::lock(home);
    let mut state = inner.lock().unwrap_or_else(|e| e.into_inner());
    if state.generation != generation {
        return;
    }
    let mut error = result.err().map(|error| error.message);
    if error.is_some() && !ossia_backend::muscriptor::installed(home, model) {
        let rollback = file_guard.and_then(|_guard| {
            let mut preferences = ossia_backend::preferences::load(home)?;
            let mut models = preferences.muscriptor_models();
            models.retain(|item| *item != model);
            preferences.muscriptor_models = Some(models);
            ossia_backend::preferences::save(home, &preferences)
        });
        if let Err(rollback_error) = rollback {
            error = Some(format!(
                "{}; cannot disable model: {rollback_error}",
                error.unwrap()
            ));
        }
    }
    state.downloading = false;
    state.waiting = false;
    state.cancel = None;
    state.error = error;
}

fn request_failure(error: reqwest::Error) -> AppError {
    failure(error.without_url())
}

fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

async fn install_from_source(
    home: &Path,
    cancelled: tokio::sync::watch::Receiver<bool>,
    inner: Arc<Mutex<State>>,
    generation: u64,
    variant: MuscriptorVariant,
    source: ossia_types::UpdateSource,
) -> Result<()> {
    let model = ossia_backend::muscriptor::model(variant);
    let base = format!(
        "https://huggingface.co/{}/resolve/{}/{}",
        model.repository, model.revision, model.directory
    );
    let base = crate::download_source::url(
        source,
        base.trim_end_matches('/'),
        format!(
            "muscriptor/{}/{}/{}",
            model.repository, model.revision, model.directory
        )
        .trim_end_matches('/'),
    );
    install_from(
        home,
        cancelled,
        inner,
        generation,
        base.trim_end_matches('/'),
        model.files,
        variant,
        |path: &Path| File::create(path),
    )
    .await
}

#[cfg(test)]
async fn install(
    home: &Path,
    cancelled: tokio::sync::watch::Receiver<bool>,
    inner: Arc<Mutex<State>>,
    generation: u64,
    variant: MuscriptorVariant,
) -> Result<()> {
    install_from_source(
        home,
        cancelled,
        inner,
        generation,
        variant,
        ossia_types::UpdateSource::Github,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn install_from<F, W>(
    home: &Path,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    inner: Arc<Mutex<State>>,
    generation: u64,
    base: &str,
    files: &[(&str, u64, &str)],
    variant: MuscriptorVariant,
    create_file: F,
) -> Result<()>
where
    F: Fn(&Path) -> std::io::Result<W>,
    W: Write,
{
    let _guard = tokio::select! {
        guard = install_lock(variant).lock() => guard,
        _ = cancelled.changed() => return Err(failure("Download cancelled")),
    };
    {
        let mut state = inner.lock().unwrap_or_else(|e| e.into_inner());
        if state.generation == generation {
            state.waiting = false;
        }
    }
    let root = ossia_backend::model_paths::audio(home, "muscriptor");
    fs::create_dir_all(&root).map_err(failure)?;
    let stage = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&root)
        .map_err(failure)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(failure)?;
    let total: u64 = files.iter().map(|(_, size, _)| size).sum();
    let mut done = 0u64;
    for (name, expected_size, expected_hash) in files {
        if *cancelled.borrow() {
            return Err(failure("Download cancelled"));
        }
        let url = format!("{base}/{name}");
        let mut response = tokio::select! { result = client.get(url).send() => result.map_err(request_failure)?.error_for_status().map_err(request_failure)?, _ = cancelled.changed() => return Err(failure("Download cancelled")) };
        let mut file = create_file(&stage.path().join(name)).map_err(failure)?;
        let mut hash = Sha256::new();
        let mut size = 0u64;
        loop {
            let chunk = tokio::select! { chunk = response.chunk() => chunk.map_err(request_failure)?, _ = cancelled.changed() => return Err(failure("Download cancelled")) };
            let Some(chunk) = chunk else {
                break;
            };
            size += chunk.len() as u64;
            if size > *expected_size {
                return Err(failure("Model file exceeds expected size"));
            }
            hash.update(&chunk);
            file.write_all(&chunk).map_err(failure)?;
            let mut state = inner.lock().unwrap_or_else(|e| e.into_inner());
            if state.generation == generation {
                state.progress = ((done + size) * 100 / total) as u8;
            }
        }
        let actual: String = hash
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if size != *expected_size || actual != *expected_hash {
            return Err(failure("Model file checksum mismatch"));
        }
        done += size;
    }
    let _publisher = super::publish_lease(
        home,
        ossia_backend::muscriptor::lease_name(variant),
        &mut cancelled,
    )
    .await?;
    let state = inner.lock().unwrap_or_else(|e| e.into_inner());
    if *cancelled.borrow() || state.generation != generation {
        return Err(failure("Download cancelled"));
    }
    let destination = ossia_backend::muscriptor::release_dir(
        home,
        variant,
        &ossia_backend::muscriptor::model(variant),
    );
    let parent = destination
        .parent()
        .ok_or_else(|| failure("Invalid model path"))?;
    fs::create_dir_all(parent).map_err(failure)?;
    if destination.exists() {
        let backup = tempfile::Builder::new()
            .prefix(".old-")
            .tempdir_in(&root)
            .map_err(failure)?;
        let old = backup.path().join("model");
        fs::rename(&destination, &old).map_err(failure)?;
        if let Err(error) = fs::rename(stage.path(), &destination) {
            fs::rename(&old, &destination).map_err(|rollback| {
                failure(format!("{error}; cannot restore model: {rollback}"))
            })?;
            return Err(failure(error));
        }
    } else {
        fs::rename(stage.path(), &destination).map_err(failure)?;
    }
    drop(state);
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_install/muscriptor_install.rs"]
mod tests;
