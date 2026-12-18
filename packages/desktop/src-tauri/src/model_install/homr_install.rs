use ossia_backend::{AppError, ErrorCode, Result};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

static INSTALL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Default, Clone)]
pub(crate) struct Manager {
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
    pub fn status(&self, home: &Path) -> Result<ossia_types::HomrStatus> {
        self.status_for(
            home,
            ossia_backend::homr::installed_release(home),
            ossia_backend::homr::target(),
        )
    }

    fn status_for(
        &self,
        home: &Path,
        installed: Option<&ossia_backend::homr::Release>,
        target: &ossia_backend::homr::Release,
    ) -> Result<ossia_types::HomrStatus> {
        let preferences = ossia_backend::preferences::load(home)?;
        let verification_error = installed.and_then(|release| {
            ossia_backend::dependency_updates::homr_release_error(home, release)
        });
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Ok(ossia_types::HomrStatus {
            description_key: ossia_types::DependencyDescriptionKey::HomrDescription,
            supported: ossia_backend::homr::supported(),
            enabled: preferences.homr_enabled,
            installed: installed.is_some() && verification_error.is_none(),
            installed_version: installed.map(|release| release.revision.to_owned()),
            target_version: target.revision.to_owned(),
            download_size: target.models.iter().map(|model| model.archive_size).sum(),
            installed_size: installed
                .map(|release| release.models.iter().map(|model| model.size).sum()),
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
            super::install_cancelled("homr", None);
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
        tauri::async_runtime::spawn(async move {
            super::install_started("homr", None);
            let started = std::time::Instant::now();
            let cancelled = receiver.clone();
            let progress_state = shared.clone();
            let progress = Arc::new(move |value| {
                let mut state = progress_state.lock().unwrap_or_else(|e| e.into_inner());
                if state.generation == generation {
                    state.progress = value;
                }
            });
            let result = install(&home, receiver, progress, shared.clone(), generation).await;
            super::install_finished("homr", None, started, &result, *cancelled.borrow());
            let installed = result.is_ok();
            if result.is_err() && !ossia_backend::homr::installed(&home) {
                if let Ok(_guard) = ossia_backend::preferences::lock(&home) {
                    let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
                    if state.generation == generation {
                        if let Ok(mut preferences) = ossia_backend::preferences::load(&home) {
                            preferences.homr_enabled = false;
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
                start_cleanup(home, shared);
            }
        });
    }

    pub fn cleanup(&self, home: PathBuf) {
        start_cleanup(home, self.state.clone());
    }

    pub async fn delete(&self, home: &Path) -> Result<()> {
        self.cancel();
        let _guard = INSTALL.lock().await;
        let _publisher = ossia_backend::model_lease::try_exclusive(home, "install-homr")
            .map_err(failure)?
            .ok_or_else(|| failure("homr is being updated; retry shortly"))?;
        let _lease = ossia_backend::model_lease::try_mutation(home, "homr")
            .map_err(failure)?
            .ok_or_else(|| failure("homr is in use; retry after the current task finishes"))?;
        match std::fs::remove_dir_all(ossia_backend::homr::model_root(home)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(failure(error)),
        }
        let _guard = ossia_backend::preferences::lock(home)?;
        let mut preferences = ossia_backend::preferences::load(home)?;
        preferences.homr_enabled = false;
        ossia_backend::preferences::save(home, &preferences)?;
        super::model_deleted("homr", None);
        Ok(())
    }
}

fn start_cleanup(home: PathBuf, state: Arc<Mutex<State>>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let guard = INSTALL.lock().await;
            let result = cleanup(&home);
            drop(guard);
            match result {
                Ok(true) => {
                    state
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .cleanup_error = None;
                    return;
                }
                Ok(false) => tokio::time::sleep(std::time::Duration::from_secs(1)).await,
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

fn cleanup(home: &Path) -> Result<bool> {
    let target = ossia_backend::homr::target();
    if ossia_backend::homr::installed_release(home)
        .is_none_or(|release| release.revision != target.revision)
    {
        return Ok(true);
    }
    let obsolete: Vec<_> = ossia_backend::homr::RELEASES
        .iter()
        .filter(|release| release.revision != target.revision)
        .map(|release| {
            ossia_backend::model_lease::Obsolete::Directory(ossia_backend::homr::release_path(
                home, release,
            ))
        })
        .collect();
    let files: Vec<_> = target
        .models
        .iter()
        .map(|model| (model.file, model.size, model.sha256))
        .collect();
    ossia_backend::model_lease::cleanup(
        home,
        "homr",
        &ossia_backend::homr::release_path(home, target),
        &files,
        &obsolete,
    )
    .map_err(failure)
}

async fn install(
    home: &Path,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    progress: Arc<dyn Fn(u8) + Send + Sync>,
    state: Arc<Mutex<State>>,
    generation: u64,
) -> Result<()> {
    let source = ossia_backend::preferences::load(home)?.update_source;
    let _guard = tokio::select! {
        guard = INSTALL.lock() => guard,
        _ = cancelled.changed() => return Err(failure("Download cancelled")),
    };
    if *cancelled.borrow() {
        return Err(failure("Download cancelled"));
    }
    let root = ossia_backend::homr::model_root(home);
    std::fs::create_dir_all(&root).map_err(failure)?;
    let stage = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&root)
        .map_err(failure)?;
    super::homr_provision::prepare(home, stage.path(), source, cancelled.clone(), progress).await?;
    publish(
        home,
        stage,
        cancelled,
        state,
        generation,
        &ossia_backend::homr::release_dir(home),
    )
    .await
}

async fn publish(
    home: &Path,
    stage: tempfile::TempDir,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    state: Arc<Mutex<State>>,
    generation: u64,
    destination: &Path,
) -> Result<()> {
    let _publisher = super::publish_lease(home, "homr", &mut cancelled).await?;
    if *cancelled.borrow() {
        return Err(failure("Download cancelled"));
    }
    let _lease = if destination.exists() {
        Some(
            ossia_backend::model_lease::try_mutation(home, "homr")
                .map_err(failure)?
                .ok_or_else(|| failure("homr is in use; retry after the current task finishes"))?,
        )
    } else {
        Some(
            ossia_backend::model_lease::try_mutation(home, "upgrade-gate")
                .map_err(failure)?
                .ok_or_else(|| failure("homr backend is incompatible; restart before updating"))?,
        )
    };
    let commit = state.lock().unwrap_or_else(|e| e.into_inner());
    if *cancelled.borrow() || commit.generation != generation {
        return Err(failure("Download cancelled"));
    }
    if destination.exists() {
        let backup = tempfile::Builder::new()
            .prefix(".old-")
            .tempdir_in(ossia_backend::homr::model_root(home))
            .map_err(failure)?;
        let old = backup.path().join("runtime");
        std::fs::rename(destination, &old).map_err(failure)?;
        if let Err(error) = std::fs::rename(stage.path(), destination) {
            std::fs::rename(&old, destination)
                .map_err(|e| failure(format!("{error}; cannot restore homr: {e}")))?;
            return Err(failure(error));
        }
    } else {
        std::fs::rename(stage.path(), destination).map_err(failure)?;
    }
    drop(commit);
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_install/homr_install.rs"]
mod tests;
