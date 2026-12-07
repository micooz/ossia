use ossia_backend::{AppError, ErrorCode, Result};
use ossia_types::{RealEsrganInstallStatus, RealEsrganModelStatus, RealEsrganVariant};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

const MODELS: [RealEsrganVariant; 2] = [RealEsrganVariant::Fp32, RealEsrganVariant::X4Fp32];

fn install_lock(model: RealEsrganVariant) -> &'static tokio::sync::Mutex<()> {
    static FP32: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    static FP16: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    match model {
        RealEsrganVariant::Fp32 => &FP32,
        RealEsrganVariant::X4Fp32 => &FP16,
    }
}

#[derive(Default, Clone)]
pub(crate) struct Manager {
    tasks: Arc<Mutex<HashMap<RealEsrganVariant, Arc<Mutex<State>>>>>,
}
#[derive(Default)]
struct State {
    generation: u64,
    cancel: Option<tokio::sync::watch::Sender<bool>>,
    downloading: bool,
    waiting: bool,
    progress: u8,
    error: Option<String>,
}
fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

impl Manager {
    fn task(&self, model: RealEsrganVariant) -> Arc<Mutex<State>> {
        self.tasks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(model)
            .or_default()
            .clone()
    }
    pub fn status(&self, home: &Path) -> Result<RealEsrganInstallStatus> {
        let preferences = ossia_backend::preferences::load(home)?;
        let models = MODELS
            .into_iter()
            .map(|model| {
                let task = self.task(model);
                let state = task.lock().unwrap_or_else(|e| e.into_inner());
                RealEsrganModelStatus {
                    model,
                    enabled: preferences.realesrgan_models.contains(&model),
                    installed: ossia_backend::realesrgan::installed(home, model),
                    downloading: state.downloading,
                    waiting: state.waiting,
                    progress: state.progress,
                    error: state.error.clone(),
                }
            })
            .collect();
        Ok(RealEsrganInstallStatus {
            supported: ossia_backend::audio_models::supported(),
            enabled: preferences.realesrgan_enabled,
            models,
        })
    }
    pub fn cancel(&self, model: RealEsrganVariant) {
        let task = self.task(model);
        let mut state = task.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cancel) = state.cancel.take() {
            let _ = cancel.send(true);
        }
        state.generation += 1;
        state.downloading = false;
        state.waiting = false;
        state.progress = 0;
        state.error = None;
    }
    pub fn cancel_downloading(&self) -> Vec<RealEsrganVariant> {
        MODELS
            .into_iter()
            .filter(|&model| {
                let task = self.task(model);
                let downloading = task.lock().unwrap_or_else(|e| e.into_inner()).downloading;
                if downloading {
                    self.cancel(model);
                }
                downloading
            })
            .collect()
    }
    pub async fn delete(&self, home: &Path, model: RealEsrganVariant) -> Result<()> {
        self.cancel(model);
        let _guard = install_lock(model).lock().await;
        let _preferences = ossia_backend::preferences::lock(home)?;
        self.cancel(model);
        let mut preferences = ossia_backend::preferences::load(home)?;
        preferences.realesrgan_models.retain(|item| *item != model);
        ossia_backend::preferences::save(home, &preferences)?;
        match fs::remove_file(ossia_backend::realesrgan::model_path(home, model)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(failure(error)),
        }
    }
    pub fn install(&self, home: PathBuf, model: RealEsrganVariant) {
        self.cancel(model);
        if !ossia_backend::audio_models::supported() {
            return;
        }
        let task = self.task(model);
        let mut state = task.lock().unwrap_or_else(|e| e.into_inner());
        let generation = state.generation;
        let (sender, receiver) = tokio::sync::watch::channel(false);
        state.cancel = Some(sender);
        state.downloading = true;
        state.waiting = true;
        drop(state);
        let source = ossia_backend::preferences::load(&home).map(|p| p.update_source);
        tauri::async_runtime::spawn(async move {
            let result = match source {
                Ok(source) => {
                    download(&home, model, receiver, task.clone(), generation, source).await
                }
                Err(error) => Err(error),
            };
            let preferences_guard = ossia_backend::preferences::lock(&home);
            let mut state = task.lock().unwrap_or_else(|e| e.into_inner());
            if state.generation != generation {
                return;
            }
            let mut error = result.err().map(|e| e.message);
            if error.is_some() {
                let rollback = preferences_guard.and_then(|_guard| {
                    let mut preferences = ossia_backend::preferences::load(&home)?;
                    preferences.realesrgan_models.retain(|item| *item != model);
                    ossia_backend::preferences::save(&home, &preferences)
                });
                if let Err(e) = rollback {
                    error = Some(format!("{}; cannot disable model: {e}", error.unwrap()));
                }
            }
            state.downloading = false;
            state.waiting = false;
            state.cancel = None;
            state.error = error;
        });
    }
}

async fn download(
    home: &Path,
    model: RealEsrganVariant,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    task: Arc<Mutex<State>>,
    generation: u64,
    source: ossia_types::UpdateSource,
) -> Result<()> {
    let _guard = tokio::select! { guard = install_lock(model).lock() => guard, _ = cancelled.changed() => return Err(failure("Download cancelled")) };
    {
        let mut state = task.lock().unwrap_or_else(|e| e.into_inner());
        if state.generation == generation {
            state.waiting = false;
        }
    }
    let (name, expected_size, expected_hash) = ossia_backend::realesrgan::file(model);
    let destination = ossia_backend::realesrgan::model_path(home, model);
    let root = destination
        .parent()
        .ok_or_else(|| failure("Invalid model path"))?;
    fs::create_dir_all(root).map_err(failure)?;
    let mut stage = tempfile::NamedTempFile::new_in(root).map_err(failure)?;
    let repo = ossia_backend::realesrgan::REPOSITORY;
    let rev = ossia_backend::realesrgan::REVISION;
    let url = crate::download_source::url(
        source,
        &format!("https://huggingface.co/{repo}/resolve/{rev}/{name}"),
        &format!("realesrgan/{repo}/{rev}/{name}"),
    );
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(failure)?;
    let mut response = tokio::select! { result = client.get(url).send() => result.map_err(|e| failure(e.without_url()))?.error_for_status().map_err(|e| failure(e.without_url()))?, _ = cancelled.changed() => return Err(failure("Download cancelled")) };
    let mut hash = Sha256::new();
    let mut size = 0u64;
    loop {
        let chunk = tokio::select! { result = response.chunk() => result.map_err(|e| failure(e.without_url()))?, _ = cancelled.changed() => return Err(failure("Download cancelled")) };
        let Some(chunk) = chunk else { break };
        size += chunk.len() as u64;
        if size > expected_size {
            return Err(failure("Model file exceeds expected size"));
        }
        hash.update(&chunk);
        stage.write_all(&chunk).map_err(failure)?;
        let mut state = task.lock().unwrap_or_else(|e| e.into_inner());
        if state.generation == generation {
            state.progress = (size * 100 / expected_size) as u8;
        }
    }
    let digest: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if size != expected_size || digest != expected_hash {
        return Err(failure("Model file checksum mismatch"));
    }
    if *cancelled.borrow() {
        return Err(failure("Download cancelled"));
    }
    stage.persist(&destination).map_err(|e| failure(e.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    async fn live_download_and_infer(source: ossia_types::UpdateSource) {
        let home = tempfile::tempdir().unwrap();
        for (model, scale) in [(RealEsrganVariant::Fp32, 2), (RealEsrganVariant::X4Fp32, 4)] {
            let (_sender, receiver) = tokio::sync::watch::channel(false);
            download(
                home.path(),
                model,
                receiver,
                Arc::new(Mutex::new(State::default())),
                0,
                source,
            )
            .await
            .unwrap();
            let model_path = ossia_backend::realesrgan::model_path(home.path(), model);
            let input = std::env::var_os("OSSIA_TEST_IMAGE").expect("OSSIA_TEST_IMAGE is required");
            let output = home.path().join("output.png");
            let worker =
                std::env::var_os("OSSIA_TEST_DESKTOP").expect("OSSIA_TEST_DESKTOP is required");
            let status = std::process::Command::new(worker)
                .arg("__realesrgan_worker")
                .arg(&model_path)
                .arg(input)
                .arg(&output)
                .arg(scale.to_string())
                .status()
                .unwrap();
            assert!(status.success());
            let bytes = fs::read(output).unwrap();
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
            let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
            assert_eq!((width, height), (151 * scale, 137 * scale));
        }
    }

    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    #[tokio::test]
    #[ignore = "downloads both Real-ESRGAN models and runs inference"]
    async fn downloads_official_models_and_runs_inference() {
        live_download_and_infer(ossia_types::UpdateSource::Github).await;
    }

    #[cfg(any(
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "windows", target_arch = "x86_64")
    ))]
    #[tokio::test]
    #[ignore = "downloads both Real-ESRGAN models and runs inference"]
    async fn downloads_mirrored_models_and_runs_inference() {
        live_download_and_infer(ossia_types::UpdateSource::Ossia).await;
    }

    #[test]
    fn cancelling_downloads_is_independent_per_variant() {
        let manager = Manager::default();
        let fp32 = manager.task(RealEsrganVariant::Fp32);
        let x4 = manager.task(RealEsrganVariant::X4Fp32);
        fp32.lock().unwrap().downloading = true;
        x4.lock().unwrap().downloading = true;
        manager.cancel(RealEsrganVariant::Fp32);
        assert!(!fp32.lock().unwrap().downloading);
        assert!(x4.lock().unwrap().downloading);
        assert_eq!(
            manager.cancel_downloading(),
            vec![RealEsrganVariant::X4Fp32]
        );
    }

    #[tokio::test]
    async fn deleting_one_model_preserves_the_other() {
        let home = tempfile::tempdir().unwrap();
        let mut preferences = ossia_types::UiPreferences::default();
        preferences.realesrgan_enabled = true;
        preferences.realesrgan_models = MODELS.to_vec();
        ossia_backend::preferences::save(home.path(), &preferences).unwrap();
        for model in MODELS {
            let path = ossia_backend::realesrgan::model_path(home.path(), model);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"model").unwrap();
        }
        Manager::default()
            .delete(home.path(), RealEsrganVariant::Fp32)
            .await
            .unwrap();
        assert!(
            !ossia_backend::realesrgan::model_path(home.path(), RealEsrganVariant::Fp32).exists()
        );
        assert!(
            ossia_backend::realesrgan::model_path(home.path(), RealEsrganVariant::X4Fp32).exists()
        );
        assert_eq!(
            ossia_backend::preferences::load(home.path())
                .unwrap()
                .realesrgan_models,
            vec![RealEsrganVariant::X4Fp32]
        );
    }

    #[tokio::test]
    #[ignore = "downloads the pinned x4 model"]
    async fn downloads_and_verifies_real_model() {
        if !ossia_backend::audio_models::supported() {
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let preferences = ossia_types::UiPreferences {
            realesrgan_enabled: true,
            realesrgan_models: vec![RealEsrganVariant::X4Fp32],
            ..Default::default()
        };
        ossia_backend::preferences::save(home.path(), &preferences).unwrap();
        let manager = Manager::default();
        manager.install(home.path().to_path_buf(), RealEsrganVariant::X4Fp32);
        let deadline = std::time::Instant::now() + Duration::from_secs(180);
        loop {
            let status = manager.status(home.path()).unwrap();
            let model = status
                .models
                .iter()
                .find(|entry| entry.model == RealEsrganVariant::X4Fp32)
                .unwrap();
            if !model.downloading {
                assert!(model.error.is_none(), "{:?}", model.error);
                assert!(model.installed);
                break;
            }
            assert!(std::time::Instant::now() < deadline, "download timed out");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}
