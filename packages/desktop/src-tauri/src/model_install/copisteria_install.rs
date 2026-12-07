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
    verification: Option<Verification>,
}
struct Verification {
    home: PathBuf,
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
        let present = ossia_backend::copisteria::installed(home);
        let verification_error = if present {
            let directory = ossia_backend::copisteria::model_dir(home);
            let files: Vec<_> = ossia_backend::copisteria::FILES
                .iter()
                .filter_map(|(name, _, _)| {
                    fs::metadata(directory.join(name))
                        .ok()
                        .map(|m| (m.len(), m.modified().ok()))
                })
                .collect();
            if state
                .verification
                .as_ref()
                .is_none_or(|v| v.home != home || v.files != files)
            {
                let error = ossia_backend::copisteria::verify(home)
                    .err()
                    .map(|e| e.to_string());
                state.verification = Some(Verification {
                    home: home.to_owned(),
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
            downloading: state.downloading,
            progress: state.progress,
            error: state.error.clone().or(verification_error),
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
        });
    }
    pub async fn delete(&self, home: &Path) -> Result<()> {
        self.cancel();
        let _guard = INSTALL.lock().await;
        let path = ossia_backend::copisteria::model_dir(home);
        match fs::remove_dir_all(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(failure(e)),
        }
    }
}

async fn install(
    home: &Path,
    cancelled: tokio::sync::watch::Receiver<bool>,
    state: Arc<Mutex<State>>,
    generation: u64,
) -> Result<()> {
    use ossia_backend::copisteria as model;
    let source = ossia_backend::preferences::load(home)?.update_source;
    let files: Vec<_> = model::FILES
        .iter()
        .map(|(name, size, hash)| {
            let upstream = format!(
                "https://huggingface.co/{}/resolve/{}/{}",
                model::REPOSITORY,
                model::REVISION,
                name
            );
            let path = format!(
                "copisteria/{}/{}/{}",
                model::REPOSITORY,
                model::REVISION,
                name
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
    let commit = state.lock().unwrap_or_else(|e| e.into_inner());
    if *cancelled.borrow() || commit.generation != generation {
        return Err(failure("Download cancelled"));
    }
    let destination = model::model_dir(home);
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
