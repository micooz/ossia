use ossia_backend::{AppError, ErrorCode, Result};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use ossia_backend::audio_models::{Bundle, Release};
use ossia_types::{DependencyDescriptionKey, UiPreferences};

#[derive(Clone, Copy)]
pub(crate) enum Model {
    Duet,
    Dettato,
    Scnet,
    Transkun,
    BasicPitch,
    Rosvot,
}

impl Model {
    fn bundle(self) -> Bundle {
        match self {
            Self::Duet => ossia_backend::duet::BUNDLE,
            Self::Dettato => ossia_backend::dettato::BUNDLE,
            Self::Scnet => ossia_backend::scnet::BUNDLE,
            Self::Transkun => ossia_backend::transkun::BUNDLE,
            Self::BasicPitch => ossia_backend::basic_pitch::BUNDLE,
            Self::Rosvot => ossia_backend::rosvot::BUNDLE,
        }
    }

    fn enabled(self, prefs: &mut UiPreferences) -> &mut bool {
        match self {
            Self::Duet => &mut prefs.duet_enabled,
            Self::Dettato => &mut prefs.dettato_enabled,
            Self::Scnet => &mut prefs.scnet_enabled,
            Self::Transkun => &mut prefs.transkun_enabled,
            Self::BasicPitch => &mut prefs.basic_pitch_enabled,
            Self::Rosvot => &mut prefs.rosvot_enabled,
        }
    }

    fn description(self) -> DependencyDescriptionKey {
        match self {
            Self::Duet => DependencyDescriptionKey::DuetDescription,
            Self::Dettato => DependencyDescriptionKey::DettatoDescription,
            Self::Scnet => DependencyDescriptionKey::ScnetDescription,
            Self::Transkun => DependencyDescriptionKey::TranskunDescription,
            Self::BasicPitch => DependencyDescriptionKey::BasicPitchDescription,
            Self::Rosvot => DependencyDescriptionKey::RosvotDescription,
        }
    }

    fn lock(self) -> &'static tokio::sync::Mutex<()> {
        static DUET: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        static DETTATO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        static SCNET: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        static TRANSKUN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        static BASIC_PITCH: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        static ROSVOT: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        match self {
            Self::Duet => &DUET,
            Self::Dettato => &DETTATO,
            Self::Scnet => &SCNET,
            Self::Transkun => &TRANSKUN,
            Self::BasicPitch => &BASIC_PITCH,
            Self::Rosvot => &ROSVOT,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Manager {
    model: Model,
    state: Arc<Mutex<State>>,
}
#[derive(Default)]
struct State {
    generation: u64,
    cancel: Option<tokio::sync::watch::Sender<bool>>,
    downloading: bool,
    progress: u8,
    error: Option<String>,
    cleanup_error: Option<String>,
}
fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

impl Manager {
    pub fn new(model: Model) -> Self {
        Self {
            model,
            state: Default::default(),
        }
    }

    pub fn set_enabled(&self, home: PathBuf, enabled: bool) -> Result<()> {
        if enabled && !ossia_backend::audio_models::supported() {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Audio model is not supported on this platform",
            ));
        }
        let mut prefs = ossia_backend::preferences::load(&home)?;
        *self.model.enabled(&mut prefs) = enabled;
        ossia_backend::preferences::save(&home, &prefs)?;
        if enabled && !self.status(&home)?.installed {
            self.install(home);
        } else if !enabled {
            self.cancel();
        }
        Ok(())
    }

    pub fn status(&self, home: &Path) -> Result<ossia_types::AudioBundleStatus> {
        let mut preferences = ossia_backend::preferences::load(home)?;
        let installed = self.model.bundle().installed_release(home);
        let verification_error = installed.and_then(|release| {
            ossia_backend::dependency_updates::model_error(
                &self.model.bundle().release_dir(home, release),
                release.files,
            )
        });
        let target = self.model.bundle().target();
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Ok(ossia_types::AudioBundleStatus {
            description_key: self.model.description(),
            recommended: matches!(self.model, Model::Dettato | Model::Transkun),
            supported: ossia_backend::audio_models::supported(),
            enabled: *self.model.enabled(&mut preferences),
            size_bytes: target.files.iter().map(|f| f.1).sum::<u64>() as u32,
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
            progress: state.progress,
            error: state.error.clone().or(verification_error),
            cleanup_error: state.cleanup_error.clone(),
        })
    }
    pub fn cancel(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cancel) = state.cancel.take() {
            super::install_cancelled(self.model.bundle().id, None);
            let _ = cancel.send(true);
        }
        state.generation += 1;
        state.downloading = false;
        state.progress = 0;
        state.error = None;
    }
    pub fn install(&self, home: PathBuf) {
        self.cancel();
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let generation = state.generation;
        let (sender, receiver) = tokio::sync::watch::channel(false);
        state.cancel = Some(sender);
        state.downloading = true;
        drop(state);
        let shared = self.state.clone();
        let kind = self.model;
        let model = kind.bundle();
        tauri::async_runtime::spawn(async move {
            super::install_started(model.id, None);
            let started = std::time::Instant::now();
            let cancelled = receiver.clone();
            let result = install(kind, &home, receiver, shared.clone(), generation).await;
            super::install_finished(model.id, None, started, &result, *cancelled.borrow());
            let installed = result.is_ok();
            if result.is_err() && model.installed_release(&home).is_none() {
                if let Ok(_file_guard) = ossia_backend::preferences::lock(&home) {
                    let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
                    if state.generation == generation {
                        if let Ok(mut preferences) = ossia_backend::preferences::load(&home) {
                            *kind.enabled(&mut preferences) = false;
                            if let Err(error) =
                                ossia_backend::preferences::save(&home, &preferences)
                            {
                                state.error = Some(error.message);
                            }
                        }
                    }
                }
            }
            let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
            if state.generation == generation {
                state.downloading = false;
                state.cancel = None;
                if state.error.is_none() {
                    state.error = result.err().map(|e| e.message);
                }
            }
            drop(state);
            if installed {
                start_cleanup(kind, home, shared);
            }
        });
    }
    pub fn cleanup(&self, home: PathBuf) {
        start_cleanup(self.model, home, self.state.clone());
    }
    pub async fn delete(&self, home: &Path) -> Result<()> {
        self.cancel();
        let kind = self.model;
        let model = kind.bundle();
        let _guard = kind.lock().lock().await;
        let _publisher =
            ossia_backend::model_lease::try_exclusive(home, &format!("install-{}", model.id))
                .map_err(failure)?
                .ok_or_else(|| failure("Audio model is being updated; retry shortly"))?;
        let _lease = ossia_backend::model_lease::try_mutation(home, model.id)
            .map_err(failure)?
            .ok_or_else(|| {
                failure("Audio model is in use; retry after the current task finishes")
            })?;
        for release in model.releases {
            remove_release(model, home, release)?;
        }
        let _preferences = ossia_backend::preferences::lock(home)?;
        let mut preferences = ossia_backend::preferences::load(home)?;
        *kind.enabled(&mut preferences) = false;
        ossia_backend::preferences::save(home, &preferences)?;
        super::model_deleted(model.id, None);
        Ok(())
    }
}

fn remove_release(model: Bundle, home: &Path, release: &Release) -> Result<()> {
    match fs::remove_dir_all(model.release_dir(home, release)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failure(error)),
    }
}

fn start_cleanup(kind: Model, home: PathBuf, state: Arc<Mutex<State>>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let guard = kind.lock().lock().await;
            let result = cleanup(kind.bundle(), &home);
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

fn cleanup(model: Bundle, home: &Path) -> Result<bool> {
    let target = model.target();
    if model
        .installed_release(home)
        .is_none_or(|release| release.revision != target.revision)
    {
        return Ok(true);
    }
    let obsolete: Vec<_> = model
        .releases
        .iter()
        .filter(|release| release.revision != target.revision)
        .map(|release| {
            ossia_backend::model_lease::Obsolete::Directory(model.release_dir(home, release))
        })
        .collect();
    ossia_backend::model_lease::cleanup(
        home,
        model.id,
        &model.release_dir(home, target),
        target.files,
        &obsolete,
    )
    .map_err(failure)
}

async fn install(
    kind: Model,
    home: &Path,
    cancelled: tokio::sync::watch::Receiver<bool>,
    state: Arc<Mutex<State>>,
    generation: u64,
) -> Result<()> {
    let model = kind.bundle();
    let source = ossia_backend::preferences::load(home)?.update_source;
    let target = model.target();
    let files: Vec<_> = target
        .files
        .iter()
        .map(|(name, size, hash)| {
            let upstream = format!(
                "https://huggingface.co/{}/resolve/{}/{}",
                target.repository, target.revision, name
            );
            let path = format!(
                "{}/{}/{}/{}",
                model.id, target.repository, target.revision, name
            );
            DownloadFile {
                name,
                size: *size,
                hash,
                url: crate::download_source::url(source, &upstream, &path),
            }
        })
        .collect();
    install_files(kind, home, cancelled, state, generation, &files).await
}

struct DownloadFile<'a> {
    name: &'a str,
    size: u64,
    hash: &'a str,
    url: String,
}

async fn install_files(
    kind: Model,
    home: &Path,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    state: Arc<Mutex<State>>,
    generation: u64,
    files: &[DownloadFile<'_>],
) -> Result<()> {
    let model = kind.bundle();
    let _guard = tokio::select! {
        guard = kind.lock().lock() => guard,
        _ = cancelled.changed() => return Err(failure("Download cancelled")),
    };
    if *cancelled.borrow() {
        return Err(failure("Download cancelled"));
    }
    let root = ossia_backend::model_paths::audio(home, model.id);
    fs::create_dir_all(&root).map_err(failure)?;
    let stage = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&root)
        .map_err(failure)?;
    let client = crate::transfer::client().build().map_err(failure)?;
    let total: u64 = files.iter().map(|file| file.size).sum();
    if total == 0 {
        return Err(failure("Model file size is invalid"));
    }
    let mut received = 0u64;
    for file in files {
        super::download(
            crate::transfer::Asset {
                kind: "model",
                tool: model.id,
                home,
                size: file.size,
                hash: file.hash,
            },
            client.get(&file.url),
            File::create(stage.path().join(file.name)).map_err(failure)?,
            &mut cancelled,
            |size| {
                let mut current = state.lock().unwrap_or_else(|e| e.into_inner());
                if current.generation == generation {
                    current.progress = ((received + size) * 100 / total) as u8;
                }
            },
        )
        .await?;
        received += file.size;
    }
    let _publisher = super::publish_lease(home, model.id, &mut cancelled).await?;
    let current = state.lock().unwrap_or_else(|e| e.into_inner());
    if *cancelled.borrow() || current.generation != generation {
        return Err(failure("Download cancelled"));
    }
    let destination = model.release_dir(home, model.target());
    if destination.exists() {
        let backup = tempfile::Builder::new()
            .prefix(".old-")
            .tempdir_in(&root)
            .map_err(failure)?;
        let old = backup.path().join("model");
        fs::rename(&destination, &old).map_err(failure)?;
        if let Err(error) = fs::rename(stage.path(), &destination) {
            fs::rename(&old, &destination)
                .map_err(|e| failure(format!("{error}; cannot restore model: {e}")))?;
            return Err(failure(error));
        }
    } else {
        fs::rename(stage.path(), &destination).map_err(failure)?;
    }
    drop(current);
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_install/audio_bundle.rs"]
mod tests;
