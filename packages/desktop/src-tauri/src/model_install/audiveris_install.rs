use ossia_backend::{AppError, ErrorCode, Result};
use ossia_types::AudiverisInstallStatus;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[cfg(target_os = "macos")]
use std::process::Stdio;

#[cfg(any(
    target_os = "macos",
    all(target_os = "windows", target_arch = "x86_64")
))]
use sha2::{Digest, Sha256};
#[cfg(any(
    target_os = "macos",
    all(target_os = "windows", target_arch = "x86_64")
))]
use std::{
    fs::{self, File},
    io::Write,
    process::Command,
    time::Duration,
};

static INSTALL_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(crate) const SUPPORTED: bool = cfg!(any(
    target_os = "macos",
    all(target_os = "windows", target_arch = "x86_64")
));

fn installed(home: &Path) -> Option<bool> {
    SUPPORTED.then(|| ossia_backend::audiveris::installed(home).is_some())
}

#[derive(Clone, Default)]
pub(crate) struct AudiverisInstallManager {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Default)]
struct Inner {
    generation: u64,
    cancel: Option<tokio::sync::watch::Sender<bool>>,
    downloading: bool,
    progress: u8,
    error: Option<String>,
    cleanup_error: Option<String>,
}

impl AudiverisInstallManager {
    pub fn status(&self, home: &Path) -> AudiverisInstallStatus {
        let version = ossia_backend::audiveris::installed(home).map(|(version, _)| version);
        let target = ossia_backend::audiveris::TARGET_VERSION;
        let state = self.inner.lock().unwrap_or_else(|error| error.into_inner());
        AudiverisInstallStatus {
            description_key: ossia_types::DependencyDescriptionKey::OmrLocalLicense,
            supported: SUPPORTED,
            installed: version.is_some(),
            installed_version: version.map(str::to_owned),
            target_version: SUPPORTED.then(|| target.to_owned()),
            update_available: ossia_backend::dependency_updates::is_update(version, target),
            downloading: state.downloading,
            progress: state.progress,
            error: state.error.clone(),
            cleanup_error: state.cleanup_error.clone(),
        }
    }

    pub fn set_enabled(&self, home: std::path::PathBuf, enabled: bool) {
        self.start(home, enabled, false);
    }

    pub fn update(&self, home: std::path::PathBuf) {
        self.start(home, true, true);
    }

    pub fn cleanup(&self, home: std::path::PathBuf) {
        start_cleanup(home, self.inner.clone());
    }

    pub async fn delete(&self, home: &Path) -> Result<()> {
        self.set_enabled(home.to_path_buf(), false);
        let _install_guard = INSTALL_LOCK.lock().await;
        let _publisher = ossia_backend::model_lease::try_exclusive(home, "install-audiveris")
            .map_err(failure)?
            .ok_or_else(|| failure("Audiveris is being updated; retry shortly"))?;
        let _lease = ossia_backend::model_lease::try_mutation(home, "audiveris")
            .map_err(failure)?
            .ok_or_else(|| failure("Audiveris is in use; retry after the current task finishes"))?;
        let _guard = ossia_backend::preferences::lock(home)?;
        self.set_enabled(home.to_path_buf(), false);
        let mut preferences = ossia_backend::preferences::load(home)?;
        preferences.audiveris_enabled = false;
        ossia_backend::preferences::save(home, &preferences)?;
        for version in ossia_backend::audiveris::VERSIONS {
            let path = ossia_backend::model_paths::audiveris(home).join(version);
            match std::fs::remove_dir_all(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(failure(error)),
            }
        }
        super::model_deleted("audiveris", None);
        Ok(())
    }

    fn start(&self, home: std::path::PathBuf, enabled: bool, update: bool) {
        let mut state = self.inner.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(cancel) = state.cancel.take() {
            super::install_cancelled("audiveris", None);
            let _ = cancel.send(true);
        }
        state.generation += 1;
        state.downloading = false;
        state.progress = 0;
        state.error = None;
        if !enabled
            || if update {
                !self_update_available(&home)
            } else {
                installed(&home) != Some(false)
            }
        {
            return;
        }
        let generation = state.generation;
        let (cancel, receiver) = tokio::sync::watch::channel(false);
        state.cancel = Some(cancel);
        state.downloading = true;
        let inner = self.inner.clone();
        let source = ossia_backend::preferences::load(&home).map(|p| p.update_source);
        tauri::async_runtime::spawn(async move {
            super::install_started("audiveris", None);
            let started = std::time::Instant::now();
            let cancelled = receiver.clone();
            #[cfg(any(
                target_os = "macos",
                all(target_os = "windows", target_arch = "x86_64")
            ))]
            let result = match source {
                Ok(source) => {
                    install_from_source(&home, receiver, inner.clone(), generation, source).await
                }
                Err(error) => Err(error),
            };
            #[cfg(not(any(
                target_os = "macos",
                all(target_os = "windows", target_arch = "x86_64")
            )))]
            let result: Result<()> = {
                let _ = (receiver, source);
                Err(failure("Unsupported platform"))
            };
            super::install_finished("audiveris", None, started, &result, *cancelled.borrow());
            let installed = result.is_ok();
            finish_install(&home, &inner, generation, result, !update);
            if installed {
                start_cleanup(home, inner);
            }
        });
    }
}

fn start_cleanup(home: std::path::PathBuf, inner: Arc<Mutex<Inner>>) {
    tauri::async_runtime::spawn(async move {
        loop {
            let guard = INSTALL_LOCK.lock().await;
            let result = cleanup(&home);
            drop(guard);
            match result {
                Ok(true) => {
                    inner
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .cleanup_error = None;
                    return;
                }
                Ok(false) => tokio::time::sleep(std::time::Duration::from_secs(1)).await,
                Err(error) => {
                    inner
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
    cleanup_versions(
        home,
        ossia_backend::audiveris::TARGET_VERSION,
        ossia_backend::audiveris::VERSIONS,
    )
}

fn cleanup_versions(home: &Path, target: &str, versions: &[&str]) -> Result<bool> {
    if ossia_backend::audiveris::executable(home, target).is_none() {
        return Ok(true);
    }
    if !versions.iter().any(|version| {
        *version != target
            && ossia_backend::model_paths::audiveris(home)
                .join(version)
                .exists()
    }) {
        return Ok(true);
    }
    let Some(_publisher) =
        ossia_backend::model_lease::try_exclusive(home, "install-audiveris").map_err(failure)?
    else {
        return Ok(false);
    };
    let Some(_lease) =
        ossia_backend::model_lease::try_mutation(home, "audiveris").map_err(failure)?
    else {
        return Ok(false);
    };
    for version in versions {
        if *version == target {
            continue;
        }
        match std::fs::remove_dir_all(ossia_backend::model_paths::audiveris(home).join(version)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(failure(error)),
        }
    }
    Ok(true)
}

fn self_update_available(home: &Path) -> bool {
    ossia_backend::dependency_updates::is_update(
        ossia_backend::audiveris::installed(home).map(|(version, _)| version),
        ossia_backend::audiveris::TARGET_VERSION,
    )
}

fn finish_install(
    home: &Path,
    inner: &Mutex<Inner>,
    generation: u64,
    result: Result<()>,
    disable_on_error: bool,
) {
    let file_guard = ossia_backend::preferences::lock(home);
    let mut state = inner.lock().unwrap_or_else(|error| error.into_inner());
    if state.generation != generation {
        return;
    }
    let mut error = result.err().map(|error| error.message);
    if error.is_some() && disable_on_error {
        let rollback = file_guard.and_then(|_guard| {
            let mut preferences = ossia_backend::preferences::load(home)?;
            preferences.audiveris_enabled = false;
            ossia_backend::preferences::save(home, &preferences)
        });
        if let Err(rollback_error) = rollback {
            error = Some(format!(
                "{}; cannot disable Audiveris: {rollback_error}",
                error.unwrap()
            ));
        }
    }
    state.downloading = false;
    state.cancel = None;
    state.error = error;
}

#[cfg(any(
    target_os = "macos",
    all(target_os = "windows", target_arch = "x86_64")
))]
async fn install_from_source(
    home: &Path,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    inner: Arc<Mutex<Inner>>,
    generation: u64,
    source: ossia_types::UpdateSource,
) -> Result<()> {
    let _guard = tokio::select! {
        guard = INSTALL_LOCK.lock() => guard,
        _ = cancelled.changed() => return Err(failure("Installation cancelled")),
    };
    let _publisher = super::publish_lease(home, "audiveris", &mut cancelled).await?;
    if *cancelled.borrow() {
        return Err(failure("Installation cancelled"));
    }
    if ossia_backend::audiveris::executable(home, ossia_backend::audiveris::TARGET_VERSION)
        .is_some()
    {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    let platform_asset = match std::env::consts::ARCH {
        "aarch64" => "macosx-arm64.dmg",
        "x86_64" => "macosx-x86_64.dmg",
        _ => return Err(failure("Unsupported macOS architecture")),
    };
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    let platform_asset = "windows-x86_64.msi";
    let &(asset, total, expected) = ossia_backend::audiveris::INSTALLERS
        .iter()
        .find(|(name, _, _)| *name == platform_asset)
        .ok_or_else(|| failure("Unsupported Audiveris installer"))?;
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    let home = dunce::simplified(home);
    let root = ossia_backend::model_paths::audiveris(home);
    fs::create_dir_all(&root).map_err(failure)?;
    let stage = tempfile::Builder::new()
        .prefix(".install-")
        .tempdir_in(&root)
        .map_err(failure)?;
    let version = ossia_backend::audiveris::TARGET_VERSION;
    let asset = format!("Audiveris-{version}-{asset}");
    let package = stage.path().join(&asset);
    let upstream =
        format!("https://github.com/Audiveris/audiveris/releases/download/{version}/{asset}");
    let url =
        crate::download_source::url(source, &upstream, &format!("audiveris/{version}/{asset}"));
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(failure)?;
    let mut response = tokio::select! {
        result = client.get(url).send() => result.map_err(failure)?.error_for_status().map_err(failure)?,
        _ = cancelled.changed() => return Err(failure("Installation cancelled")),
    };
    let mut file = File::create(&package).map_err(failure)?;
    let mut digest = Sha256::new();
    let mut size = 0u64;
    loop {
        let chunk = tokio::select! {
            result = response.chunk() => result.map_err(failure)?,
            _ = cancelled.changed() => return Err(failure("Installation cancelled")),
        };
        let Some(chunk) = chunk else {
            break;
        };
        size += chunk.len() as u64;
        if size > total {
            return Err(failure("Audiveris download exceeds expected size"));
        }
        digest.update(&chunk);
        file.write_all(&chunk).map_err(failure)?;
        let mut state = inner.lock().unwrap_or_else(|error| error.into_inner());
        if state.generation == generation {
            state.progress = (size * 100 / total).min(100) as u8;
        }
    }
    let actual: String = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if size != total || actual != expected {
        return Err(failure("Audiveris download checksum mismatch"));
    }
    drop(file);
    if *cancelled.borrow() {
        return Err(failure("Installation cancelled"));
    }
    tauri::async_runtime::spawn_blocking(move || unpack(stage, &root, cancelled, inner, generation))
        .await
        .map_err(failure)?
}

#[cfg(all(
    test,
    any(
        target_os = "macos",
        all(target_os = "windows", target_arch = "x86_64")
    )
))]
async fn install(
    home: &Path,
    cancelled: tokio::sync::watch::Receiver<bool>,
    inner: Arc<Mutex<Inner>>,
    generation: u64,
) -> Result<()> {
    install_from_source(
        home,
        cancelled,
        inner,
        generation,
        ossia_types::UpdateSource::Github,
    )
    .await
}

#[cfg(target_os = "macos")]
fn unpack(
    stage: tempfile::TempDir,
    root: &Path,
    cancelled: tokio::sync::watch::Receiver<bool>,
    inner: Arc<Mutex<Inner>>,
    generation: u64,
) -> Result<()> {
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x86_64"
    };
    let dmg = stage.path().join(format!(
        "Audiveris-{}-macosx-{arch}.dmg",
        ossia_backend::audiveris::TARGET_VERSION
    ));
    let mount = stage.path().join("mount");
    fs::create_dir(&mount).map_err(failure)?;
    let mut child = Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
        .arg(&mount)
        .arg(&dmg)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failure)?;
    child
        .stdin
        .take()
        .ok_or_else(|| failure("Cannot accept disk image license"))?
        .write_all(b"Y\n")
        .map_err(failure)?;
    let output = child.wait_with_output().map_err(failure)?;
    if !output.status.success() {
        let detail = if output.stderr.is_empty() {
            &output.stdout
        } else {
            &output.stderr
        };
        let text = String::from_utf8_lossy(detail);
        let tail = text
            .lines()
            .rev()
            .take(3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" ");
        return Err(failure(format!("Cannot mount Audiveris: {tail}")));
    }
    let mounted = Mounted(&mount);
    let app = stage.path().join("payload/Audiveris.app");
    fs::create_dir(stage.path().join("payload")).map_err(failure)?;
    let output = Command::new("/usr/bin/ditto")
        .arg(mount.join("Audiveris.app"))
        .arg(&app)
        .output()
        .map_err(failure)?;
    if !output.status.success() {
        return Err(failure(format!(
            "Cannot copy Audiveris: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    if !app.join("Contents/MacOS/Audiveris").is_file() {
        return Err(failure("Audiveris executable is missing"));
    }
    drop(mounted);
    let state = inner.lock().unwrap_or_else(|error| error.into_inner());
    if *cancelled.borrow() || state.generation != generation {
        return Err(failure("Installation cancelled"));
    }
    fs::rename(
        stage.path().join("payload"),
        root.join(ossia_backend::audiveris::TARGET_VERSION),
    )
    .map_err(failure)?;
    Ok(())
}

#[cfg(target_os = "macos")]
struct Mounted<'a>(&'a Path);
#[cfg(target_os = "macos")]
impl Drop for Mounted<'_> {
    fn drop(&mut self) {
        let _ = Command::new("/usr/bin/hdiutil")
            .arg("detach")
            .arg(self.0)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
fn find_windows_executable(directory: &Path) -> Option<std::path::PathBuf> {
    let entries = fs::read_dir(directory).ok()?;
    for entry in entries.flatten() {
        let kind = entry.file_type().ok()?;
        let path = entry.path();
        if kind.is_file() && entry.file_name().eq_ignore_ascii_case("Audiveris.exe") {
            return Some(path);
        }
        if kind.is_dir() {
            if let Some(executable) = find_windows_executable(&path) {
                return Some(executable);
            }
        }
    }
    None
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
fn unpack(
    stage: tempfile::TempDir,
    root: &Path,
    cancelled: tokio::sync::watch::Receiver<bool>,
    inner: Arc<Mutex<Inner>>,
    generation: u64,
) -> Result<()> {
    use std::os::windows::process::CommandExt;

    let payload = stage.path().join("payload");
    fs::create_dir(&payload).map_err(failure)?;
    let system_root =
        std::env::var_os("SystemRoot").ok_or_else(|| failure("Windows SystemRoot is not set"))?;
    let mut target = std::ffi::OsString::from("TARGETDIR=");
    target.push(&payload);
    let mut child =
        Command::new(std::path::PathBuf::from(system_root).join("System32/msiexec.exe"))
            .arg("/a")
            .arg(stage.path().join(format!(
                "Audiveris-{}-windows-x86_64.msi",
                ossia_backend::audiveris::TARGET_VERSION
            )))
            .args(["/qn", "/norestart"])
            .arg(target)
            .creation_flags(0x08000000)
            .spawn()
            .map_err(failure)?;
    let status = loop {
        if *cancelled.borrow() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(failure("Installation cancelled"));
        }
        if let Some(status) = child.try_wait().map_err(failure)? {
            break status;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if !status.success() {
        return Err(failure(format!("Cannot extract Audiveris MSI: {status}")));
    }
    if find_windows_executable(&payload).is_none() {
        return Err(failure("Audiveris executable is missing from MSI"));
    }
    let state = inner.lock().unwrap_or_else(|error| error.into_inner());
    if *cancelled.borrow() || state.generation != generation {
        return Err(failure("Installation cancelled"));
    }
    fs::rename(payload, root.join(ossia_backend::audiveris::TARGET_VERSION)).map_err(failure)?;
    Ok(())
}

fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::RuntimeUnavailable, error.to_string())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "downloads and mounts the upstream Audiveris disk image"]
    async fn downloads_and_installs_upstream_image() {
        let home = tempfile::tempdir().unwrap();
        let (_cancel, receiver) = tokio::sync::watch::channel(false);
        let state = Arc::new(Mutex::new(Inner::default()));
        install(home.path(), receiver, state, 0).await.unwrap();
        assert_eq!(installed(home.path()), Some(true));
    }

    #[tokio::test]
    #[ignore = "downloads part of the upstream Audiveris disk image"]
    async fn cancels_and_restarts_an_active_download() {
        let home = tempfile::tempdir().unwrap();
        let manager = AudiverisInstallManager::default();
        manager.set_enabled(home.path().to_path_buf(), true);
        tokio::time::timeout(Duration::from_secs(120), async {
            while manager.status(home.path()).progress == 0 {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .unwrap();
        manager.set_enabled(home.path().to_path_buf(), false);
        assert!(!manager.status(home.path()).downloading);
        manager.set_enabled(home.path().to_path_buf(), true);
        assert!(manager.status(home.path()).downloading);
        manager.set_enabled(home.path().to_path_buf(), false);
        let _guard = tokio::time::timeout(Duration::from_secs(10), INSTALL_LOCK.lock())
            .await
            .unwrap();
        assert_eq!(installed(home.path()), Some(false));
    }

    #[tokio::test]
    async fn cancellation_prevents_a_download_from_starting() {
        let home = tempfile::tempdir().unwrap();
        let (cancel, receiver) = tokio::sync::watch::channel(false);
        cancel.send(true).unwrap();
        let state = Arc::new(Mutex::new(Inner::default()));
        assert!(install(home.path(), receiver, state, 0).await.is_err());
        assert_eq!(installed(home.path()), Some(false));
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64"))]
mod windows_tests {
    use super::*;

    #[test]
    fn failed_install_disables_the_saved_preference() {
        let home = tempfile::tempdir().unwrap();
        let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
        preferences.audiveris_enabled = true;
        ossia_backend::preferences::save(home.path(), &preferences).unwrap();
        let inner = Arc::new(Mutex::new(Inner {
            generation: 1,
            downloading: true,
            ..Inner::default()
        }));
        finish_install(home.path(), &inner, 1, Err(failure("test failure")), true);
        assert!(
            !ossia_backend::preferences::load(home.path())
                .unwrap()
                .audiveris_enabled
        );
        assert_eq!(inner.lock().unwrap().error.as_deref(), Some("test failure"));
    }

    #[test]
    fn obsolete_failure_does_not_disable_a_new_install() {
        let home = tempfile::tempdir().unwrap();
        let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
        preferences.audiveris_enabled = true;
        ossia_backend::preferences::save(home.path(), &preferences).unwrap();
        let inner = Arc::new(Mutex::new(Inner {
            generation: 2,
            downloading: true,
            ..Inner::default()
        }));
        finish_install(home.path(), &inner, 1, Err(failure("old failure")), true);
        assert!(
            ossia_backend::preferences::load(home.path())
                .unwrap()
                .audiveris_enabled
        );
        let state = inner.lock().unwrap();
        assert!(state.downloading);
        assert!(state.error.is_none());
    }

    #[test]
    fn detects_executable_in_extracted_msi() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(installed(home.path()), Some(false));
        let dir = home
            .path()
            .join("models/omr/audiveris/5.11.0/Program Files/Audiveris");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Audiveris.exe"), b"").unwrap();
        assert_eq!(installed(home.path()), Some(true));
    }

    #[tokio::test]
    #[ignore = "downloads and extracts the upstream Windows MSI"]
    async fn downloads_and_extracts_upstream_msi() {
        let home = tempfile::tempdir().unwrap();
        let canonical_home = home.path().canonicalize().unwrap();
        let (_cancel, receiver) = tokio::sync::watch::channel(false);
        install(
            &canonical_home,
            receiver,
            Arc::new(Mutex::new(Inner::default())),
            0,
        )
        .await
        .unwrap();
        assert_eq!(installed(home.path()), Some(true));
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn old_version_is_removed_only_after_running_recognition_finishes() {
        let home = tempfile::tempdir().unwrap();
        let root = ossia_backend::model_paths::audiveris(home.path());
        let old = root.join("old/Audiveris.app/Contents/MacOS/Audiveris");
        let new = root.join("new/Audiveris.app/Contents/MacOS/Audiveris");
        for path in [&old, &new] {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"executable").unwrap();
        }
        let job = ossia_backend::model_lease::shared(home.path(), "audiveris").unwrap();
        assert!(!cleanup_versions(home.path(), "new", &["old", "new"]).unwrap());
        assert!(old.exists());
        drop(job);
        assert!(cleanup_versions(home.path(), "new", &["old", "new"]).unwrap());
        assert!(!old.exists());
        assert!(new.exists());
    }

    #[tokio::test]
    async fn delete_disables_audiveris_and_preserves_ocr_data() {
        let home = tempfile::tempdir().unwrap();
        let version = home
            .path()
            .join("models/omr/audiveris")
            .join(ossia_backend::audiveris::TARGET_VERSION);
        std::fs::create_dir_all(&version).unwrap();
        std::fs::write(version.join("installed"), b"test").unwrap();
        let ocr = home.path().join("models/omr/tessdata/eng.traineddata");
        std::fs::create_dir_all(ocr.parent().unwrap()).unwrap();
        std::fs::write(&ocr, b"data").unwrap();
        let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
        preferences.audiveris_enabled = true;
        ossia_backend::preferences::save(home.path(), &preferences).unwrap();
        AudiverisInstallManager::default()
            .delete(home.path())
            .await
            .unwrap();
        assert!(!version.exists());
        assert!(ocr.exists());
        assert!(
            !ossia_backend::preferences::load(home.path())
                .unwrap()
                .audiveris_enabled
        );
    }

    #[test]
    fn failed_update_keeps_enabled_preference() {
        let home = tempfile::tempdir().unwrap();
        let mut preferences = ossia_backend::preferences::load(home.path()).unwrap();
        preferences.audiveris_enabled = true;
        ossia_backend::preferences::save(home.path(), &preferences).unwrap();
        let inner = Mutex::new(Inner {
            generation: 1,
            downloading: true,
            ..Inner::default()
        });
        finish_install(home.path(), &inner, 1, Err(failure("update failed")), false);
        assert!(
            ossia_backend::preferences::load(home.path())
                .unwrap()
                .audiveris_enabled
        );
        assert_eq!(
            inner.lock().unwrap().error.as_deref(),
            Some("update failed")
        );
    }
}
