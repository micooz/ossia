use ossia_backend::{ocr_data, AppError, ErrorCode, Result};
use ossia_types::{AudiverisLanguage, AudiverisLanguageStatus};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

const LANGUAGES: [AudiverisLanguage; 2] = [AudiverisLanguage::Eng, AudiverisLanguage::ChiSim];

fn installed(home: &Path, language: AudiverisLanguage) -> bool {
    ocr_data::installed(home, language)
}

fn version(home: &Path, language: AudiverisLanguage) -> Option<&'static str> {
    version_from(home, language, ocr_data::RELEASES)
}

fn version_from(
    home: &Path,
    language: AudiverisLanguage,
    releases: &'static [ocr_data::Release],
) -> Option<&'static str> {
    let mut file = fs::File::open(ocr_data::path(home, language)).ok()?;
    let size = file.metadata().ok()?.len();
    if !releases
        .iter()
        .any(|release| ocr_data::metadata(release, language).0 == size)
    {
        return None;
    }
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer).ok()?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    let digest: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    releases
        .iter()
        .rev()
        .find(|release| ocr_data::metadata(release, language) == (size, digest.as_str()))
        .map(|release| release.version)
}

#[derive(Default)]
struct Task {
    generation: u64,
    cancel: Option<tokio::sync::watch::Sender<bool>>,
    downloading: bool,
    progress: u8,
    error: Option<String>,
    cached_version: Option<(u64, std::time::SystemTime, Option<&'static str>)>,
}

#[derive(Clone, Default)]
pub(crate) struct AudiverisLanguageManager {
    tasks: Arc<Mutex<HashMap<AudiverisLanguage, Task>>>,
}

impl AudiverisLanguageManager {
    pub fn status(
        &self,
        home: &Path,
        selected: &[AudiverisLanguage],
    ) -> Vec<AudiverisLanguageStatus> {
        let mut tasks = self.tasks.lock().unwrap_or_else(|error| error.into_inner());
        LANGUAGES
            .into_iter()
            .map(|language| {
                let task = tasks.entry(language).or_default();
                let stamp =
                    fs::metadata(ocr_data::path(home, language))
                        .ok()
                        .and_then(|metadata| {
                            metadata
                                .modified()
                                .ok()
                                .map(|modified| (metadata.len(), modified))
                        });
                let current = match (stamp, task.cached_version) {
                    (Some((size, modified)), Some((old_size, old_modified, version)))
                        if size == old_size && modified == old_modified =>
                    {
                        version
                    }
                    (Some((size, modified)), _) => {
                        let version = version(home, language);
                        task.cached_version = Some((size, modified, version));
                        version
                    }
                    (None, _) => {
                        task.cached_version = None;
                        None
                    }
                };
                AudiverisLanguageStatus {
                    language,
                    enabled: selected.contains(&language),
                    installed: installed(home, language),
                    installed_version: current.map(str::to_owned),
                    target_version: ocr_data::target().version.to_owned(),
                    update_available: current.is_some_and(|v| v != ocr_data::target().version),
                    downloading: task.downloading,
                    progress: task.progress,
                    error: task.error.clone(),
                }
            })
            .collect()
    }

    pub fn set_enabled(&self, home: PathBuf, language: AudiverisLanguage, enabled: bool) {
        self.start(home, language, enabled, false);
    }

    pub fn update(&self, home: PathBuf, language: AudiverisLanguage) {
        self.start(home, language, true, true);
    }

    pub fn cancel_downloading(&self) -> Vec<AudiverisLanguage> {
        let mut tasks = self.tasks.lock().unwrap_or_else(|error| error.into_inner());
        let mut cancelled = Vec::new();
        for (&language, task) in tasks.iter_mut() {
            if task.downloading {
                if let Some(cancel) = task.cancel.take() {
                    let _ = cancel.send(true);
                }
                task.generation += 1;
                task.downloading = false;
                task.progress = 0;
                task.error = None;
                cancelled.push(language);
            }
        }
        cancelled
    }

    pub fn delete(&self, home: &Path, language: AudiverisLanguage) -> Result<()> {
        let _lease = ossia_backend::model_lease::try_mutation(home, "audiveris")
            .map_err(failure)?
            .ok_or_else(|| failure("Audiveris is in use; retry after the current task finishes"))?;
        let _guard = ossia_backend::preferences::lock(home)?;
        self.set_enabled(home.to_path_buf(), language, false);
        let mut preferences = ossia_backend::preferences::load(home)?;
        preferences
            .audiveris_languages
            .retain(|item| *item != language);
        ossia_backend::preferences::save(home, &preferences)?;
        match fs::remove_file(ocr_data::path(home, language)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(failure(error)),
        }
    }

    fn start(&self, home: PathBuf, language: AudiverisLanguage, enabled: bool, update: bool) {
        let mut tasks = self.tasks.lock().unwrap_or_else(|error| error.into_inner());
        let task = tasks.entry(language).or_default();
        if let Some(cancel) = task.cancel.take() {
            let _ = cancel.send(true);
        }
        task.generation += 1;
        task.downloading = false;
        task.progress = 0;
        task.error = None;
        let update_available = if update {
            version(&home, language).is_some_and(|v| v != ocr_data::target().version)
        } else {
            false
        };
        if !enabled
            || if update {
                !update_available
            } else {
                installed(&home, language)
            }
        {
            return;
        }
        let generation = task.generation;
        let (cancel, receiver) = tokio::sync::watch::channel(false);
        task.cancel = Some(cancel);
        task.downloading = true;
        let tasks = self.tasks.clone();
        let source = ossia_backend::preferences::load(&home).map(|p| p.update_source);
        tauri::async_runtime::spawn(async move {
            let result = match source {
                Ok(source) => {
                    download_from_source(
                        &home,
                        language,
                        receiver,
                        tasks.clone(),
                        generation,
                        source,
                    )
                    .await
                }
                Err(error) => Err(error),
            };
            finish_download(&home, &tasks, language, generation, result, !update);
        });
    }
}

fn finish_download(
    home: &Path,
    tasks: &Mutex<HashMap<AudiverisLanguage, Task>>,
    language: AudiverisLanguage,
    generation: u64,
    result: Result<()>,
    disable_on_error: bool,
) {
    let file_guard = ossia_backend::preferences::lock(home);
    let mut tasks = tasks.lock().unwrap_or_else(|error| error.into_inner());
    let task = tasks.get_mut(&language).expect("language task exists");
    if task.generation != generation {
        return;
    }
    let mut error = result.err().map(|error| error.message);
    if error.is_some() && disable_on_error {
        let rollback = file_guard.and_then(|_guard| {
            let mut preferences = ossia_backend::preferences::load(home)?;
            preferences
                .audiveris_languages
                .retain(|item| *item != language);
            ossia_backend::preferences::save(home, &preferences)
        });
        if let Err(rollback_error) = rollback {
            error = Some(format!(
                "{}; cannot disable language: {rollback_error}",
                error.unwrap()
            ));
        }
    }
    task.downloading = false;
    task.cancel = None;
    task.error = error;
}

async fn download_from_source(
    home: &Path,
    language: AudiverisLanguage,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    tasks: Arc<Mutex<HashMap<AudiverisLanguage, Task>>>,
    generation: u64,
    source: ossia_types::UpdateSource,
) -> Result<()> {
    if *cancelled.borrow() {
        return Err(failure("Language download cancelled"));
    }
    let code = ocr_data::code(language);
    let release = ocr_data::target();
    let (total, expected) = ocr_data::metadata(release, language);
    let directory = ossia_backend::model_paths::tessdata(home);
    fs::create_dir_all(&directory).map_err(failure)?;
    let mut temporary = tempfile::Builder::new()
        .prefix(".language-")
        .tempfile_in(&directory)
        .map_err(failure)?;
    let upstream = format!(
        "https://raw.githubusercontent.com/tesseract-ocr/tessdata/{}/{code}.traineddata",
        release.version
    );
    let url = crate::download_source::url(
        source,
        &upstream,
        &format!("tessdata/{}/{code}.traineddata", release.version),
    );
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(failure)?;
    let mut response = tokio::select! {
        response = client.get(url).send() => response.map_err(failure)?.error_for_status().map_err(failure)?,
        _ = cancelled.changed() => return Err(failure("Language download cancelled")),
    };
    let mut hash = Sha256::new();
    let mut size = 0u64;
    loop {
        let chunk = tokio::select! {
            chunk = response.chunk() => chunk.map_err(failure)?,
            _ = cancelled.changed() => return Err(failure("Language download cancelled")),
        };
        let Some(chunk) = chunk else {
            break;
        };
        size += chunk.len() as u64;
        if size > total {
            return Err(failure("Language data exceeds expected size"));
        }
        hash.update(&chunk);
        temporary.write_all(&chunk).map_err(failure)?;
        let mut tasks = tasks.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(task) = tasks
            .get_mut(&language)
            .filter(|task| task.generation == generation)
        {
            task.progress = (size * 100 / total).min(100) as u8;
        }
    }
    let actual: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if size != total || actual != expected {
        return Err(failure("Language data checksum mismatch"));
    }
    let _lease = wait_for_mutation(home, &mut cancelled).await?;
    let tasks = tasks.lock().unwrap_or_else(|error| error.into_inner());
    if *cancelled.borrow()
        || tasks
            .get(&language)
            .is_none_or(|task| task.generation != generation)
    {
        return Err(failure("Language download cancelled"));
    }
    temporary
        .persist(ocr_data::path(home, language))
        .map_err(failure)?;
    Ok(())
}

async fn wait_for_mutation(
    home: &Path,
    cancelled: &mut tokio::sync::watch::Receiver<bool>,
) -> Result<ossia_backend::model_lease::Mutation> {
    loop {
        if *cancelled.borrow() {
            return Err(failure("Language download cancelled"));
        }
        if let Some(lease) =
            ossia_backend::model_lease::try_mutation(home, "audiveris").map_err(failure)?
        {
            return Ok(lease);
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(200)) => {},
            _ = cancelled.changed() => return Err(failure("Language download cancelled")),
        }
    }
}

#[cfg(test)]
async fn download(
    home: &Path,
    language: AudiverisLanguage,
    cancelled: tokio::sync::watch::Receiver<bool>,
    tasks: Arc<Mutex<HashMap<AudiverisLanguage, Task>>>,
    generation: u64,
) -> Result<()> {
    download_from_source(
        home,
        language,
        cancelled,
        tasks,
        generation,
        ossia_types::UpdateSource::Github,
    )
    .await
}

fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::RuntimeUnavailable, error.to_string())
}

#[cfg(test)]
#[path = "../../tests/model_install/audiveris_languages.rs"]
mod tests;
