use ossia_backend::{AppError, ErrorCode, Result};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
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
    verification: Option<Verification>,
}
struct Verification {
    home: PathBuf,
    revision: &'static str,
    files: Vec<(u64, Option<std::time::SystemTime>)>,
    error: Option<String>,
}
fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

impl Manager {
    pub fn status(&self, home: &Path) -> Result<ossia_types::CopisteriaStatus> {
        let preferences = ossia_backend::preferences::load(home)?;
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let installed = ossia_backend::copisteria::installed_release(home);
        let present = installed.is_some();
        let verification_error = if present {
            let release = installed.unwrap();
            let directory = ossia_backend::copisteria::release_dir(home, release);
            let files: Vec<_> = release
                .files
                .iter()
                .filter_map(|(name, _, _)| {
                    fs::metadata(directory.join(name))
                        .ok()
                        .map(|m| (m.len(), m.modified().ok()))
                })
                .collect();
            if state.verification.as_ref().is_none_or(|v| {
                v.home != home || v.revision != release.revision || v.files != files
            }) {
                let error =
                    ossia_backend::copisteria::verify_release_with(home, release, &|| Ok(()))
                        .err()
                        .map(|e| e.to_string());
                state.verification = Some(Verification {
                    home: home.to_owned(),
                    revision: release.revision,
                    files,
                    error,
                });
            }
            state.verification.as_ref().and_then(|v| v.error.clone())
        } else {
            state.verification = None;
            None
        };
        Ok(ossia_types::CopisteriaStatus {
            supported: ossia_backend::copisteria::supported(),
            enabled: preferences.copisteria_enabled,
            installed: present && verification_error.is_none(),
            installed_version: installed.map(|release| release.revision.to_owned()),
            installed_source: installed.map(|release| release.repository.to_owned()),
            target_version: ossia_backend::copisteria::target().revision.to_owned(),
            target_source: ossia_backend::copisteria::target().repository.to_owned(),
            update_available: verification_error.is_none()
                && installed.is_some_and(|release| {
                    release.revision != ossia_backend::copisteria::target().revision
                }),
            downloading: state.downloading,
            progress: state.progress,
            error: state.error.clone().or(verification_error),
            cleanup_error: state.cleanup_error.clone(),
        })
    }
    pub fn cancel(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cancel) = state.cancel.take() {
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
            let result = install(&home, receiver, shared.clone(), generation).await;
            let installed = result.is_ok();
            if result.is_err() && !ossia_backend::copisteria::installed(&home) {
                if let Ok(_file_guard) = ossia_backend::preferences::lock(&home) {
                    let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
                    if state.generation == generation {
                        if let Ok(mut preferences) = ossia_backend::preferences::load(&home) {
                            preferences.copisteria_enabled = false;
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
        let _publisher = ossia_backend::model_lease::try_exclusive(home, "install-copisteria")
            .map_err(failure)?
            .ok_or_else(|| failure("Copisteria is being updated; retry shortly"))?;
        let _lease = ossia_backend::model_lease::try_mutation(home, "copisteria")
            .map_err(failure)?
            .ok_or_else(|| {
                failure("Copisteria is in use; retry after the current task finishes")
            })?;
        for release in ossia_backend::copisteria::RELEASES {
            remove_release(home, release)?;
        }
        let _preferences = ossia_backend::preferences::lock(home)?;
        let mut preferences = ossia_backend::preferences::load(home)?;
        preferences.copisteria_enabled = false;
        ossia_backend::preferences::save(home, &preferences)?;
        Ok(())
    }
}

fn remove_release(home: &Path, release: &ossia_backend::copisteria::Release) -> Result<()> {
    match fs::remove_dir_all(ossia_backend::copisteria::release_dir(home, release)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failure(error)),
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

fn cleanup(home: &Path) -> Result<bool> {
    use ossia_backend::copisteria as model;
    let target = model::target();
    if model::installed_release(home).is_none_or(|release| release.revision != target.revision) {
        return Ok(true);
    }
    let obsolete: Vec<_> = model::RELEASES
        .iter()
        .filter(|release| release.revision != target.revision)
        .map(|release| {
            ossia_backend::model_lease::Obsolete::Directory(model::release_dir(home, release))
        })
        .collect();
    ossia_backend::model_lease::cleanup(
        home,
        "copisteria",
        &model::release_dir(home, target),
        target.files,
        &obsolete,
    )
    .map_err(failure)
}

async fn install(
    home: &Path,
    cancelled: tokio::sync::watch::Receiver<bool>,
    state: Arc<Mutex<State>>,
    generation: u64,
) -> Result<()> {
    use ossia_backend::copisteria as model;
    let source = ossia_backend::preferences::load(home)?.update_source;
    let target = model::target();
    let files: Vec<_> = target
        .files
        .iter()
        .map(|(name, size, hash)| {
            let upstream = format!(
                "https://huggingface.co/{}/resolve/{}/{}",
                target.repository, target.revision, name
            );
            let path = format!(
                "copisteria/{}/{}/{}",
                target.repository, target.revision, name
            );
            DownloadFile {
                name,
                size: *size,
                hash,
                url: crate::download_source::url(source, &upstream, &path),
            }
        })
        .collect();
    install_files(home, cancelled, state, generation, &files).await
}

struct DownloadFile<'a> {
    name: &'a str,
    size: u64,
    hash: &'a str,
    url: String,
}

async fn install_files(
    home: &Path,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    state: Arc<Mutex<State>>,
    generation: u64,
    files: &[DownloadFile<'_>],
) -> Result<()> {
    use ossia_backend::copisteria as model;
    let _guard = tokio::select! {
        guard = INSTALL.lock() => guard,
        _ = cancelled.changed() => return Err(failure("Download cancelled")),
    };
    if *cancelled.borrow() {
        return Err(failure("Download cancelled"));
    }
    let root = model::model_root(home);
    fs::create_dir_all(&root).map_err(failure)?;
    let stage = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&root)
        .map_err(failure)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(failure)?;
    let total: u64 = files.iter().map(|file| file.size).sum();
    if total == 0 {
        return Err(failure("Model file size is invalid"));
    }
    let mut received = 0u64;
    for file in files {
        let mut response = tokio::select! {
            response = client.get(&file.url).send() => response.map_err(|e| failure(e.without_url()))?.error_for_status().map_err(|e| failure(e.without_url()))?,
            _ = cancelled.changed() => return Err(failure("Download cancelled")),
        };
        let mut output = File::create(stage.path().join(file.name)).map_err(failure)?;
        let mut hash = Sha256::new();
        let mut size = 0u64;
        loop {
            let chunk = tokio::select! {
                chunk = response.chunk() => chunk.map_err(|e| failure(e.without_url()))?,
                _ = cancelled.changed() => return Err(failure("Download cancelled")),
            };
            let Some(chunk) = chunk else { break };
            size += chunk.len() as u64;
            if size > file.size {
                return Err(failure("Model file exceeds expected size"));
            }
            hash.update(&chunk);
            output.write_all(&chunk).map_err(failure)?;
            let mut current = state.lock().unwrap_or_else(|e| e.into_inner());
            if current.generation == generation {
                current.progress = ((received + size) * 100 / total) as u8;
            }
        }
        let actual = hash
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        if size != file.size || actual != file.hash {
            return Err(failure("Model file checksum mismatch"));
        }
        drop(output);
        received += size;
    }
    let _publisher = super::publish_lease(home, "copisteria", &mut cancelled).await?;
    let commit = state.lock().unwrap_or_else(|e| e.into_inner());
    if *cancelled.borrow() || commit.generation != generation {
        return Err(failure("Download cancelled"));
    }
    let destination = model::release_dir(home, model::target());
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
    drop(commit);
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_install/copisteria_install.rs"]
mod tests;
