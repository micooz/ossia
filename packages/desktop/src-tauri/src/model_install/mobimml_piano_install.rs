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
}
fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

impl Manager {
    pub fn status(&self, home: &Path) -> Result<ossia_types::MobimmlPianoStatus> {
        let preferences = ossia_backend::preferences::load(home)?;
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        Ok(ossia_types::MobimmlPianoStatus {
            supported: ossia_backend::audio_models::supported(),
            enabled: preferences.mobimml_piano_enabled,
            installed: ossia_backend::mobimml_piano::installed(home),
            downloading: state.downloading,
            progress: state.progress,
            error: state.error.clone(),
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
            let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
            if state.generation == generation {
                state.downloading = false;
                state.cancel = None;
                state.error = result.err().map(|e| e.message);
            }
        });
    }
    pub async fn delete(&self, home: &Path) -> Result<()> {
        self.cancel();
        let _guard = INSTALL.lock().await;
        let path = ossia_backend::mobimml_piano::model_dir(home);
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
    use ossia_backend::mobimml_piano as model;
    let source = ossia_backend::preferences::load(home)?.update_source;
    let upstream = format!(
        "https://huggingface.co/{}/resolve/{}/{}",
        model::REPOSITORY,
        model::REVISION,
        model::FILENAME
    );
    let path = format!(
        "mobimml-piano/{}/{}/{}",
        model::REPOSITORY,
        model::REVISION,
        model::FILENAME
    );
    let url = crate::download_source::url(source, &upstream, &path);
    install_from(
        home,
        cancelled,
        state,
        generation,
        &url,
        model::SIZE,
        model::SHA256,
    )
    .await
}

async fn install_from(
    home: &Path,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    state: Arc<Mutex<State>>,
    generation: u64,
    url: &str,
    expected_size: u64,
    expected_hash: &str,
) -> Result<()> {
    use ossia_backend::mobimml_piano as model;
    let _guard = tokio::select! { guard = INSTALL.lock() => guard, _ = cancelled.changed() => return Err(failure("Download cancelled")) };
    if *cancelled.borrow() {
        return Err(failure("Download cancelled"));
    }
    if expected_size == 0 {
        return Err(failure("Model file size is invalid"));
    }
    let root = ossia_backend::model_paths::audio(home, "mobimml-piano");
    fs::create_dir_all(&root).map_err(failure)?;
    let stage = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&root)
        .map_err(failure)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(failure)?;
    let mut response = tokio::select! { response = client.get(url).send() => response.map_err(|e| failure(e.without_url()))?.error_for_status().map_err(|e| failure(e.without_url()))?, _ = cancelled.changed() => return Err(failure("Download cancelled")) };
    let mut file = File::create(stage.path().join(model::FILENAME)).map_err(failure)?;
    let mut hash = Sha256::new();
    let mut size = 0u64;
    loop {
        let chunk = tokio::select! { chunk = response.chunk() => chunk.map_err(|e| failure(e.without_url()))?, _ = cancelled.changed() => return Err(failure("Download cancelled")) };
        let Some(chunk) = chunk else {
            break;
        };
        size += chunk.len() as u64;
        if size > expected_size {
            return Err(failure("Model file exceeds expected size"));
        }
        hash.update(&chunk);
        file.write_all(&chunk).map_err(failure)?;
        let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
        if s.generation == generation {
            s.progress = (size * 100 / expected_size) as u8;
        }
    }
    let actual = hash
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if size != expected_size || actual != expected_hash {
        return Err(failure("Model file checksum mismatch"));
    }
    if *cancelled.borrow() {
        return Err(failure("Download cancelled"));
    }
    drop(file);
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
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_install/mobimml_piano_install.rs"]
mod tests;
