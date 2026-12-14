#![cfg(feature = "gui")]
mod download_source;
mod model_install;
mod preferences;
mod single_instance;
mod sounds;
mod tray;
mod update;
mod window;

use model_install::{
    audio_bundle, audiveris_install, audiveris_languages, beat_this_install, copisteria_install,
    homr_install, mobimml_piano_install, muscriptor_install, realesrgan_install,
};

use ossia_backend::{
    ipc, normalize_outbound_error, path_text, server, AgentManualIntegration, AgentsChange,
    AgentsMutation, AgentsSnapshot, AppError, DoctorReport, DocumentIdArgs, DocumentSummary,
    ErrorCode, ListArgs, ManagementPreferences, ManagementPreferencesChange, ManagementScorePage,
    ManagementScorePreview, ManagementScorePreviewArgs, ManagementSnapshot, OssiaOmrProvider,
    OssiaOmrSettingsChange, PurgedDocument, Result, SkillsChange, SkillsSnapshot,
    StorageCleanupReport, StorageStatus, TrashedDocumentSummary, TrayClickAction, UiLanguage,
    UiPreferences,
};
use serde::de::DeserializeOwned;
use serde_json::json;
use std::{
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{Emitter, Manager};

const RUNNING: u8 = 0;
const STOPPING: u8 = 1;
const APPROVED: u8 = 2;

struct QuitState {
    phase: AtomicU8,
}

impl QuitState {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            phase: AtomicU8::new(RUNNING),
        })
    }

    fn request(&self) -> bool {
        self.phase
            .compare_exchange(RUNNING, STOPPING, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    fn stopping(&self) -> bool {
        self.phase.load(Ordering::Acquire) != RUNNING
    }

    fn approve(&self) {
        self.phase.store(APPROVED, Ordering::Release);
    }

    fn approved(&self) -> bool {
        self.phase.load(Ordering::Acquire) == APPROVED
    }
}

#[derive(Clone)]
struct Management {
    config: Result<server::Config>,
    runtime_lock: Arc<tokio::sync::Mutex<()>>,
    preferences_lock: Arc<Mutex<()>>,
    quit: Arc<QuitState>,
    update: Option<update::UpdateService>,
    audiveris_install: audiveris_install::AudiverisInstallManager,
    audiveris_languages: audiveris_languages::AudiverisLanguageManager,
    muscriptor_install: muscriptor_install::Manager,
    realesrgan_install: realesrgan_install::Manager,
    mobimml_piano_install: mobimml_piano_install::Manager,
    sounds: sounds::Manager,
    beat_this_install: beat_this_install::Manager,
    duet_install: audio_bundle::Manager,
    dettato_install: audio_bundle::Manager,
    copisteria_install: copisteria_install::Manager,
    homr_install: homr_install::Manager,
}

fn config(state: &Management) -> Result<server::Config> {
    state.config.clone()
}

fn storage(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

fn ensure_model_update_backend(home: &std::path::Path) -> Result<()> {
    ossia_backend::model_lease::try_mutation(home, "upgrade-gate")
        .map_err(storage)?
        .ok_or_else(|| AppError {
            code: ErrorCode::RuntimeUnavailable,
            message: "An incompatible Ossia backend is running. Restart it after its current work finishes, then retry the model update".into(),
            detail: Some(json!({"reason": "model-backend-incompatible"})),
        })?;
    Ok(())
}

async fn snapshot(config: &server::Config) -> ManagementSnapshot {
    snapshot_from_discovery(config, ipc::connect(&config.home).await)
}

fn snapshot_from_discovery(
    config: &server::Config,
    discovery: Result<ipc::Discovery>,
) -> ManagementSnapshot {
    let (runtime, error) = match discovery {
        Ok(discovery) => (Some(discovery.runtime), None),
        // Discovery may not exist yet during startup, or after an intentional stop.
        Err(error) if error.code == ErrorCode::RuntimeUnavailable => (None, None),
        Err(mut error) => {
            normalize_outbound_error(&mut error);
            (None, Some(error))
        }
    };
    ManagementSnapshot {
        home: path_text(&config.home),
        engine_root: path_text(&config.engine_root),
        runtime,
        error,
    }
}

fn integrator(config: &server::Config) -> Result<ossia_integrations::Integrator> {
    let executable = std::env::current_exe().map_err(storage)?;
    let mut paths = ossia_integrations::HostPaths::detected();
    paths
        .launch_env
        .insert("OSSIA_DOCS_ROOT".into(), path_text(&config.docs_root));
    paths
        .launch_env
        .insert("OSSIA_ENGINE_ROOT".into(), path_text(&config.engine_root));
    if let Some(static_dir) = &config.static_dir {
        paths
            .launch_env
            .insert("OSSIA_STATIC_DIR".into(), path_text(static_dir));
    }
    ossia_integrations::Integrator::with_paths(&config.home, executable, paths, config.port)
}

async fn stop_runtime(config: &server::Config) -> Result<()> {
    let discovery = ipc::connect(&config.home).await?;
    ipc::call(&discovery.endpoint, "stop", json!({})).await?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(current) = ipc::connect(&config.home).await {
            if current.runtime.instance_id != discovery.runtime.instance_id {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "another Ossia backend started during shutdown",
                ));
            }
        }
        if ossia_backend::model_paths::library_lock_available(&config.home)? {
            return Ok(());
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(AppError::new(
                ErrorCode::Conflict,
                "runtime did not stop within 20 seconds",
            ));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn prepare_model_migration(config: &server::Config) -> Result<()> {
    prepare_model_migration_with_timeout(config, Duration::from_secs(30)).await
}

async fn prepare_model_migration_with_timeout(
    config: &server::Config,
    timeout: Duration,
) -> Result<()> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        match ossia_backend::model_paths::migrate_desktop(&config.home) {
            Ok(()) => return Ok(()),
            Err(error) if error.code == ErrorCode::LibraryBusy => {
                if let Ok(discovery) = ipc::connect(&config.home).await {
                    match ipc::call(&discovery.endpoint, "status", json!({})).await {
                        Ok(status) => {
                            let jobs = status
                                .get("jobs")
                                .and_then(|jobs| jobs.as_array())
                                .ok_or_else(|| {
                                    storage("Cannot inspect running jobs before model migration")
                                })?;
                            if jobs.is_empty() {
                                match ipc::call(&discovery.endpoint, "stop", json!({})).await {
                                    Ok(_) => {}
                                    Err(error) if error.code == ErrorCode::RuntimeUnavailable => {}
                                    Err(error) => return Err(error),
                                }
                            }
                        }
                        Err(error) if error.code == ErrorCode::RuntimeUnavailable => {}
                        Err(error) => return Err(error),
                    }
                }
                if tokio::time::Instant::now() >= deadline {
                    return Err(AppError::new(ErrorCode::LibraryBusy,
                        "Model migration is waiting for the existing Ossia backend to finish its work; retry after it stops"));
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Err(error) => return Err(error),
        }
    }
}

async fn restart_after_preferences_save(
    config: &server::Config,
    file_guard: std::fs::File,
    executable: &std::path::Path,
    parent_pid: u32,
) -> Result<ipc::Discovery> {
    // The backend migrates preferences at startup and needs this same file lock.
    drop(file_guard);
    match stop_runtime(config).await {
        Ok(()) => {}
        Err(error) if error.code == ErrorCode::RuntimeUnavailable => {}
        Err(error) => return Err(error),
    }
    server::ensure_runtime_owned(config, executable, parent_pid).await
}

async fn notify_runtime_language(
    config: &server::Config,
    language: Option<UiLanguage>,
) -> Result<()> {
    let discovery = ipc::connect(&config.home).await?;
    ipc::call(
        &discovery.endpoint,
        "ui-language",
        json!({"language": language}),
    )
    .await?;
    Ok(())
}

fn watch_language(app: tauri::AppHandle, config: server::Config, initial: UiLanguage) {
    tauri::async_runtime::spawn(async move {
        let mut applied = initial;
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let Ok(current) = ossia_backend::preferences::load(&config.home) else {
                continue;
            };
            let language = preferences::language(&current);
            if applied == language {
                continue;
            }
            if tray::apply(&app, language, current.tray_click_action).is_err()
                || window::set_language(&app, language).is_err()
            {
                continue;
            }
            applied = language;
            let _ = app.emit("ui-language-changed", language);
        }
    });
}

fn start_runtime(app: tauri::AppHandle, config: Result<server::Config>, management: Management) {
    tauri::async_runtime::spawn(async move {
        let _guard = management.runtime_lock.lock().await;
        if management.quit.stopping() {
            return;
        }
        let Ok(config) = config else {
            return;
        };
        let executable = match std::env::current_exe() {
            Ok(executable) => executable,
            Err(error) => {
                eprintln!("ossia: cannot resolve executable: {error}");
                return;
            }
        };
        match server::ensure_runtime_owned(&config, &executable, std::process::id()).await {
            Ok(discovery) => {
                let _ = app.emit_to(
                    window::LABEL,
                    "runtime-started",
                    snapshot_from_discovery(&config, Ok(discovery)),
                );
            }
            Err(error) => {
                eprintln!("ossia: cannot start local backend: {error}");
                let _ = app.emit("runtime-start-failed", error);
            }
        }
    });
}

/// Stop the backend before allowing the desktop process to exit.
pub(crate) fn request_quit(app: &tauri::AppHandle) {
    let state = app.state::<Management>();
    if !state.quit.request() {
        return;
    }
    let management = state.inner().clone();
    let config = state.config.clone();
    let runtime_lock = state.runtime_lock.clone();
    let quit = state.quit.clone();
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let _guard = runtime_lock.lock().await;
        if let Ok(config) = config {
            match tokio::time::timeout(Duration::from_secs(20), stop_runtime(&config)).await {
                Ok(Ok(())) => {}
                Ok(Err(error)) if error.code == ErrorCode::RuntimeUnavailable => {}
                Ok(Err(error)) => eprintln!("ossia: cannot stop local backend: {error}"),
                Err(_) => eprintln!("ossia: local backend did not stop within 20 seconds"),
            }
        }
        update::runtime::finish_update_on_quit(&management);
        quit.approve();
        handle.exit(0);
    });
}

#[tauri::command]
async fn management_status(state: tauri::State<'_, Management>) -> Result<ManagementSnapshot> {
    Ok(snapshot(&config(&state)?).await)
}

#[tauri::command]
async fn management_skills_state(state: tauri::State<'_, Management>) -> Result<SkillsSnapshot> {
    let home = config(&state)?.home;
    tauri::async_runtime::spawn_blocking(move || ossia_backend::skills::state(&home))
        .await
        .map_err(storage)?
}

#[tauri::command]
async fn management_skills_change(
    state: tauri::State<'_, Management>,
    change: SkillsChange,
) -> Result<SkillsSnapshot> {
    let home = config(&state)?.home;
    tauri::async_runtime::spawn_blocking(move || ossia_backend::skills::change(&home, change))
        .await
        .map_err(storage)?
}

#[tauri::command]
async fn management_open_service(state: tauri::State<'_, Management>) -> Result<()> {
    let url: String =
        management_runtime_call(&config(&state)?, "management-service-url", json!({})).await?;
    tauri::async_runtime::spawn_blocking(move || open_external(&url))
        .await
        .map_err(storage)?
}

#[tauri::command]
async fn management_start(state: tauri::State<'_, Management>) -> Result<ManagementSnapshot> {
    let config = config(&state)?;
    let _guard = state.runtime_lock.lock().await;
    if state.quit.stopping() {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "application is stopping",
        ));
    }
    let executable = std::env::current_exe().map_err(storage)?;
    let discovery = server::ensure_runtime_owned(&config, &executable, std::process::id()).await?;
    Ok(snapshot_from_discovery(&config, Ok(discovery)))
}

#[tauri::command]
async fn management_stop(state: tauri::State<'_, Management>) -> Result<()> {
    let config = config(&state)?;
    let _guard = state.runtime_lock.lock().await;
    stop_runtime(&config).await
}

#[tauri::command]
async fn management_open_data_directory(state: tauri::State<'_, Management>) -> Result<()> {
    open_directory(config(&state)?.home).await
}

#[tauri::command]
async fn management_open_log_directory(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    let directory = ossia_backend::diagnostics::ensure_directory(&home).map_err(storage)?;
    open_directory(directory).await
}

async fn open_directory(home: std::path::PathBuf) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        let mut command = std::process::Command::new("/usr/bin/open");
        #[cfg(target_os = "windows")]
        let mut command = std::process::Command::new("explorer.exe");
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let mut command = std::process::Command::new("xdg-open");
        let status = command.arg(home).status().map_err(storage)?;
        if !status.success() {
            return Err(storage("file manager could not open the data directory"));
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_doctor(state: tauri::State<'_, Management>) -> Result<DoctorReport> {
    server::doctor(&config(&state)?).await
}

#[tauri::command]
async fn management_agents_state(state: tauri::State<'_, Management>) -> Result<AgentsSnapshot> {
    integrator(&config(&state)?)?.agents()
}

#[tauri::command]
async fn management_agent_manual_integration(
    state: tauri::State<'_, Management>,
) -> Result<AgentManualIntegration> {
    let config = config(&state)?;
    let executable = std::env::current_exe().map_err(storage)?;
    let mut integration = integrator(&config)?.manual_integration()?;
    integration
        .args
        .extend(ossia_backend::cli::resource_override_args(
            &config,
            &executable,
        )?);
    integration.env.clear();
    Ok(integration)
}

#[tauri::command]
async fn management_agents_change(
    state: tauri::State<'_, Management>,
    change: AgentsChange,
) -> Result<AgentsMutation> {
    integrator(&config(&state)?)?.set_agents(change)
}

#[tauri::command]
async fn management_agents_forget(
    state: tauri::State<'_, Management>,
    agent_id: String,
) -> Result<AgentsSnapshot> {
    integrator(&config(&state)?)?.forget_agent(&agent_id)
}

#[tauri::command]
async fn management_preferences(
    app: tauri::AppHandle,
    state: tauri::State<'_, Management>,
) -> Result<ManagementPreferences> {
    let config = config(&state)?;
    let preferences = ossia_backend::preferences::load(&config.home)?;
    preferences::snapshot(&app, &preferences)
}

#[tauri::command]
async fn management_preferences_change(
    app: tauri::AppHandle,
    state: tauri::State<'_, Management>,
    change: ManagementPreferencesChange,
) -> Result<ManagementPreferences> {
    let config = config(&state)?;
    if cfg!(target_os = "linux")
        && change
            .tray_click_action
            .is_some_and(|action| action != TrayClickAction::Menu)
    {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "changing the tray click action is unsupported on Linux",
        ));
    }
    let runtime_guard = state.runtime_lock.lock().await;
    let preferences_lock = state.preferences_lock.clone();
    let file_guard = ossia_backend::preferences::lock(&config.home)?;
    let previous = {
        let _guard = preferences_lock
            .lock()
            .map_err(|_| storage("preferences lock is poisoned"))?;
        ossia_backend::preferences::load(&config.home)?
    };
    if change
        .update_source
        .is_some_and(|source| previous.update_source != source)
    {
        if let Some(service) = &state.update {
            if service.is_in_flight() {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "cannot change the update source while an update is in progress",
                ));
            }
        }
    }
    let next = UiPreferences {
        theme: change.theme.unwrap_or(previous.theme),
        language: change.language.or(previous.language),
        tray_click_action: change
            .tray_click_action
            .unwrap_or(previous.tray_click_action),
        startup_action: change.startup_action.unwrap_or(previous.startup_action),
        storage_cache_limit: change
            .storage_cache_limit
            .unwrap_or(previous.storage_cache_limit),
        storage_auto_cleanup: change
            .storage_auto_cleanup
            .unwrap_or(previous.storage_auto_cleanup),
        lan_access: change.lan_access.unwrap_or(previous.lan_access),
        auto_download: change.auto_download.unwrap_or(previous.auto_download),
        update_channel: change.update_channel.unwrap_or(previous.update_channel),
        update_source: change.update_source.unwrap_or(previous.update_source),
        github_token: previous.github_token.clone(),
        ossia_omr_provider: previous.ossia_omr_provider,
        audiveris_enabled: previous.audiveris_enabled,
        copisteria_enabled: previous.copisteria_enabled,
        homr_enabled: previous.homr_enabled,
        muscriptor_enabled: previous.muscriptor_enabled,
        muscriptor_models: previous.muscriptor_models.clone(),
        realesrgan_enabled: previous.realesrgan_enabled,
        realesrgan_models: previous.realesrgan_models.clone(),
        mobimml_piano_enabled: previous.mobimml_piano_enabled,
        enabled_sounds: previous.enabled_sounds.clone(),
        beat_this_enabled: previous.beat_this_enabled,
        duet_enabled: previous.duet_enabled,
        dettato_enabled: previous.dettato_enabled,
        audiveris_languages: previous.audiveris_languages.clone(),
        ossia_omr_enabled: previous.ossia_omr_enabled,
        ossia_omr_url: previous.ossia_omr_url.clone(),
        ossia_omr_token: previous.ossia_omr_token.clone(),
        ossia_omr_custom_token: previous.ossia_omr_custom_token.clone(),
    };
    let lan_changed = previous.lan_access != next.lan_access;
    let was_running = if lan_changed {
        ipc::connect(&config.home).await.is_ok()
    } else {
        false
    };
    tray::apply(&app, preferences::language(&next), next.tray_click_action)?;
    window::set_language(&app, preferences::language(&next))?;
    let save = {
        let _guard = preferences_lock
            .lock()
            .map_err(|_| storage("preferences lock is poisoned"))?;
        ossia_backend::preferences::save(&config.home, &next)
    };
    if let Err(error) = save {
        let _ = tray::apply(
            &app,
            preferences::language(&previous),
            previous.tray_click_action,
        );
        let _ = window::set_language(&app, preferences::language(&previous));
        return Err(error);
    }
    if lan_changed && was_running {
        let restart = match std::env::current_exe() {
            Ok(executable) => {
                restart_after_preferences_save(&config, file_guard, &executable, std::process::id())
                    .await
            }
            Err(error) => {
                drop(file_guard);
                Err(storage(error))
            }
        };
        if let Err(error) = restart {
            if let Err(rollback_error) = preferences::rollback(&config.home, &previous, &next) {
                eprintln!("ossia: cannot restore preferences: {rollback_error}");
            }
            let _ = tray::apply(
                &app,
                preferences::language(&previous),
                previous.tray_click_action,
            );
            let _ = window::set_language(&app, preferences::language(&previous));
            if let Ok(executable) = std::env::current_exe() {
                let _ =
                    server::ensure_runtime_owned(&config, &executable, std::process::id()).await;
            }
            return Err(error);
        }
    } else {
        drop(file_guard);
    }
    if previous.update_channel != next.update_channel
        || previous.update_source != next.update_source
    {
        if let Err(error) = ossia_backend::update_status::clear(&config.home) {
            eprintln!("ossia: cannot clear update status: {error}");
        }
    }
    if previous.update_channel != next.update_channel {
        if let Some(service) = &state.update {
            service.set_channel(next.update_channel);
        }
    }
    if previous.update_source != next.update_source {
        if let Some(service) = &state.update {
            service.set_source(next.update_source);
        }
    }
    drop(runtime_guard);
    if previous.language != next.language {
        if let Err(error) = notify_runtime_language(&config, next.language).await {
            if error.code != ErrorCode::RuntimeUnavailable {
                eprintln!("ossia: cannot update runtime language: {error}");
            }
        }
    }
    preferences::snapshot(&app, &next)
}

#[tauri::command]
async fn management_mobimml_piano_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::MobimmlPianoStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.mobimml_piano_install.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_sounds(
    state: tauri::State<'_, Management>,
) -> Result<Vec<ossia_types::SoundStatus>> {
    let config = config(&state)?;
    let manager = state.sounds.clone();
    tauri::async_runtime::spawn_blocking(move || manager.list(&config))
        .await
        .map_err(storage)?
}

#[tauri::command]
async fn management_sound_change(
    state: tauri::State<'_, Management>,
    instrument: ossia_types::SampleInstrument,
    action: ossia_types::SoundAction,
) -> Result<()> {
    let config = config(&state)?;
    let manager = state.sounds.clone();
    tauri::async_runtime::spawn_blocking(move || manager.change(config, instrument, action))
        .await
        .map_err(storage)?
}

#[tauri::command]
async fn management_sound_preview(
    state: tauri::State<'_, Management>,
    instrument: ossia_types::SampleInstrument,
) -> Result<tauri::ipc::Response> {
    let config = config(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        sounds::preview(&config, instrument).map(tauri::ipc::Response::new)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_beat_this_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::BeatThisStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.beat_this_install.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_duet_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudioBundleStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.duet_install.status(&config(&state)?.home))
        .await
        .map_err(storage)?
}

#[tauri::command]
async fn management_dettato_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudioBundleStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.dettato_install.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_copisteria_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::CopisteriaStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.copisteria_install.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_homr_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::HomrStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.homr_install.status(&config(&state)?.home))
        .await
        .map_err(storage)?
}

#[tauri::command]
async fn management_homr_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        if enabled && !ossia_backend::homr::supported() {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "homr requires an Apple Silicon Mac or Windows x64",
            ));
        }
        let _file_guard = ossia_backend::preferences::lock(&home)?;
        let _guard = state
            .preferences_lock
            .lock()
            .map_err(|_| storage("preferences lock is poisoned"))?;
        let mut preferences = ossia_backend::preferences::load(&home)?;
        preferences.homr_enabled = enabled;
        ossia_backend::preferences::save(&home, &preferences)?;
        if enabled && !state.homr_install.status(&home)?.installed {
            state.homr_install.install(home);
        } else if !enabled {
            state.homr_install.cancel();
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_homr_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.homr_install.cancel();
    Ok(())
}

#[tauri::command]
async fn management_homr_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.homr_install.delete(&config(&state)?.home).await
}

#[tauri::command]
async fn management_homr_reinstall(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    if !ossia_backend::homr::supported() || !ossia_backend::preferences::load(&home)?.homr_enabled {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "homr is not enabled or supported",
        ));
    }
    state.homr_install.install(home);
    Ok(())
}

#[tauri::command]
async fn management_homr_update(state: tauri::State<'_, Management>) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_model_update_backend(&home)?;
        let status = state.homr_install.status(&home)?;
        if !status.supported || !status.update_available || status.downloading {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "homr update is unavailable",
            ));
        }
        state.homr_install.install(home);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_copisteria_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        if enabled && !ossia_backend::copisteria::supported() {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Copisteria is not supported on this platform",
            ));
        }
        let _file_guard = ossia_backend::preferences::lock(&home)?;
        let _guard = state
            .preferences_lock
            .lock()
            .map_err(|_| storage("preferences lock is poisoned"))?;
        let mut preferences = ossia_backend::preferences::load(&home)?;
        preferences.copisteria_enabled = enabled;
        ossia_backend::preferences::save(&home, &preferences)?;
        if enabled && !state.copisteria_install.status(&home)?.installed {
            state.copisteria_install.install(home);
        } else if !enabled {
            state.copisteria_install.cancel();
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_copisteria_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.copisteria_install.cancel();
    Ok(())
}

#[tauri::command]
async fn management_copisteria_delete(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    state.copisteria_install.delete(&home).await
}

#[tauri::command]
async fn management_copisteria_reinstall(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    if !ossia_backend::copisteria::supported()
        || !ossia_backend::preferences::load(&home)?.copisteria_enabled
    {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Copisteria is not enabled or supported",
        ));
    }
    state.copisteria_install.install(home);
    Ok(())
}

#[tauri::command]
async fn management_copisteria_update(state: tauri::State<'_, Management>) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_model_update_backend(&home)?;
        let status = state.copisteria_install.status(&home)?;
        if !status.supported || !status.update_available || status.downloading {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Copisteria update is unavailable",
            ));
        }
        state.copisteria_install.install(home);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_beat_this_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        if enabled && !ossia_backend::audio_models::supported() {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Beat This! is not supported on this platform",
            ));
        }
        let _file_guard = ossia_backend::preferences::lock(&home)?;
        let _guard = state
            .preferences_lock
            .lock()
            .map_err(|_| storage("preferences lock is poisoned"))?;
        let mut preferences = ossia_backend::preferences::load(&home)?;
        preferences.beat_this_enabled = enabled;
        ossia_backend::preferences::save(&home, &preferences)?;
        if enabled && !state.beat_this_install.status(&home)?.installed {
            state.beat_this_install.install(home);
        } else if !enabled {
            state.beat_this_install.cancel();
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_beat_this_delete(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    state.beat_this_install.delete(&home).await
}

#[tauri::command]
async fn management_beat_this_update(state: tauri::State<'_, Management>) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_model_update_backend(&home)?;
        let status = state.beat_this_install.status(&home)?;
        if !status.supported || !status.update_available || status.downloading {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Beat This! update is unavailable",
            ));
        }
        state.beat_this_install.install(home);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_beat_this_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.beat_this_install.cancel();
    Ok(())
}

async fn set_audio_bundle_enabled(
    state: &Management,
    manager: audio_bundle::Manager,
    enabled: bool,
) -> Result<()> {
    let state = state.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        let _file_guard = ossia_backend::preferences::lock(&home)?;
        let _guard = state
            .preferences_lock
            .lock()
            .map_err(|_| storage("preferences lock is poisoned"))?;
        manager.set_enabled(home, enabled)
    })
    .await
    .map_err(storage)?
}

async fn update_audio_bundle(
    home: std::path::PathBuf,
    manager: audio_bundle::Manager,
) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        ensure_model_update_backend(&home)?;
        let status = manager.status(&home)?;
        if !status.supported || !status.update_available || status.downloading {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Audio model update is unavailable",
            ));
        }
        manager.install(home);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_duet_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    set_audio_bundle_enabled(&state, state.duet_install.clone(), enabled).await
}

#[tauri::command]
async fn management_duet_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.duet_install.delete(&config(&state)?.home).await
}

#[tauri::command]
async fn management_duet_update(state: tauri::State<'_, Management>) -> Result<()> {
    update_audio_bundle(config(&state)?.home, state.duet_install.clone()).await
}

#[tauri::command]
async fn management_duet_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.duet_install.cancel();
    Ok(())
}

#[tauri::command]
async fn management_dettato_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    set_audio_bundle_enabled(&state, state.dettato_install.clone(), enabled).await
}

#[tauri::command]
async fn management_dettato_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.dettato_install.delete(&config(&state)?.home).await
}

#[tauri::command]
async fn management_dettato_update(state: tauri::State<'_, Management>) -> Result<()> {
    update_audio_bundle(config(&state)?.home, state.dettato_install.clone()).await
}

#[tauri::command]
async fn management_dettato_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.dettato_install.cancel();
    Ok(())
}

#[tauri::command]
async fn management_mobimml_piano_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        if enabled && !ossia_backend::audio_models::supported() {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Piano Transcription (ByteDance) is not supported on this platform",
            ));
        }
        let _file_guard = ossia_backend::preferences::lock(&home)?;
        let _guard = state
            .preferences_lock
            .lock()
            .map_err(|_| storage("preferences lock is poisoned"))?;
        let mut preferences = ossia_backend::preferences::load(&home)?;
        preferences.mobimml_piano_enabled = enabled;
        ossia_backend::preferences::save(&home, &preferences)?;
        if enabled && !state.mobimml_piano_install.status(&home)?.installed {
            state.mobimml_piano_install.install(home);
        }
        if !enabled {
            state.mobimml_piano_install.cancel();
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_mobimml_piano_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.mobimml_piano_install.cancel();
    Ok(())
}

#[tauri::command]
async fn management_mobimml_piano_delete(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    state.mobimml_piano_install.delete(&home).await
}

#[tauri::command]
async fn management_mobimml_piano_reinstall(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    if !ossia_backend::audio_models::supported()
        || !ossia_backend::preferences::load(&home)?.mobimml_piano_enabled
    {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Piano Transcription (ByteDance) is not enabled or supported",
        ));
    }
    state.mobimml_piano_install.install(home);
    Ok(())
}

#[tauri::command]
async fn management_mobimml_piano_update(state: tauri::State<'_, Management>) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_model_update_backend(&home)?;
        let status = state.mobimml_piano_install.status(&home)?;
        if !status.supported || !status.update_available || status.downloading {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Piano model update is unavailable",
            ));
        }
        state.mobimml_piano_install.install(home);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_muscriptor_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::MuscriptorInstallStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.muscriptor_install.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_realesrgan_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::RealEsrganInstallStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.realesrgan_install.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_realesrgan_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        if enabled && !ossia_backend::audio_models::supported() {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Real-ESRGAN is not supported on this platform",
            ));
        }
        let _guard = ossia_backend::preferences::lock(&home)?;
        let mut preferences = ossia_backend::preferences::load(&home)?;
        preferences.realesrgan_enabled = enabled;
        if !enabled {
            let cancelled = state.realesrgan_install.cancel_downloading();
            preferences.realesrgan_models.retain(|model| {
                !cancelled.contains(model) || ossia_backend::realesrgan::installed(&home, *model)
            });
        }
        ossia_backend::preferences::save(&home, &preferences)?;
        if enabled {
            let status = state.realesrgan_install.status(&home)?;
            for model in preferences.realesrgan_models {
                if !status
                    .models
                    .iter()
                    .any(|item| item.model == model && item.installed)
                {
                    state.realesrgan_install.install(home.clone(), model);
                }
            }
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_realesrgan_set_model(
    state: tauri::State<'_, Management>,
    model: ossia_types::RealEsrganVariant,
    enabled: bool,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        let _guard = ossia_backend::preferences::lock(&home)?;
        let mut preferences = ossia_backend::preferences::load(&home)?;
        if enabled && (!preferences.realesrgan_enabled || !ossia_backend::audio_models::supported())
        {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Real-ESRGAN is not enabled or supported",
            ));
        }
        if enabled {
            if !preferences.realesrgan_models.contains(&model) {
                preferences.realesrgan_models.push(model);
            }
        } else {
            preferences.realesrgan_models.retain(|item| *item != model);
        }
        ossia_backend::preferences::save(&home, &preferences)?;
        if enabled
            && !state
                .realesrgan_install
                .status(&home)?
                .models
                .iter()
                .any(|item| item.model == model && item.installed)
        {
            state.realesrgan_install.install(home, model);
        } else if !enabled {
            state.realesrgan_install.cancel(model);
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_realesrgan_delete(
    state: tauri::State<'_, Management>,
    model: ossia_types::RealEsrganVariant,
) -> Result<()> {
    state
        .realesrgan_install
        .delete(&config(&state)?.home, model)
        .await
}

#[tauri::command]
async fn management_realesrgan_update(
    state: tauri::State<'_, Management>,
    model: ossia_types::RealEsrganVariant,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_model_update_backend(&home)?;
        let status = state.realesrgan_install.status(&home)?;
        if !status.supported
            || !status
                .models
                .iter()
                .any(|entry| entry.model == model && entry.update_available && !entry.downloading)
        {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Real-ESRGAN update is unavailable",
            ));
        }
        state.realesrgan_install.install(home, model);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_realesrgan_cancel(
    state: tauri::State<'_, Management>,
    model: ossia_types::RealEsrganVariant,
) -> Result<()> {
    state.realesrgan_install.cancel(model);
    Ok(())
}

#[tauri::command]
async fn management_muscriptor_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let config = config(&state)?;
        if enabled && !ossia_backend::audio_models::supported() {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "MuScriptor is not supported on this platform",
            ));
        }
        let _file_guard = ossia_backend::preferences::lock(&config.home)?;
        let _guard = state
            .preferences_lock
            .lock()
            .map_err(|_| storage("preferences lock is poisoned"))?;
        let mut preferences = ossia_backend::preferences::load(&config.home)?;
        preferences.muscriptor_enabled = enabled;
        if !enabled {
            let cancelled = state.muscriptor_install.cancel_downloading();
            let mut models = preferences.muscriptor_models();
            models.retain(|model| {
                !cancelled.contains(model)
                    || ossia_backend::muscriptor::installed(&config.home, *model)
            });
            preferences.muscriptor_models = Some(models);
        }
        ossia_backend::preferences::save(&config.home, &preferences)?;
        if enabled {
            let status = state.muscriptor_install.status(&config.home)?;
            for model in preferences.muscriptor_models() {
                if !status
                    .models
                    .iter()
                    .any(|item| item.model == model && item.installed)
                {
                    state
                        .muscriptor_install
                        .reinstall(config.home.clone(), model);
                }
            }
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_muscriptor_set_model(
    state: tauri::State<'_, Management>,
    model: ossia_types::MuscriptorVariant,
    enabled: bool,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if enabled && !ossia_backend::muscriptor::VARIANTS.contains(&model) {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "MuScriptor model is no longer supported",
            ));
        }
        let home = config(&state)?.home;
        let _file_guard = ossia_backend::preferences::lock(&home)?;
        let _guard = state
            .preferences_lock
            .lock()
            .map_err(|_| storage("preferences lock is poisoned"))?;
        let mut preferences = ossia_backend::preferences::load(&home)?;
        let mut models = preferences.muscriptor_models();
        if enabled {
            if !models.contains(&model) {
                models.push(model);
            }
        } else {
            models.retain(|item| *item != model);
        }
        preferences.muscriptor_models = Some(models);
        ossia_backend::preferences::save(&home, &preferences)?;
        if enabled
            && preferences.muscriptor_enabled
            && !state
                .muscriptor_install
                .status(&home)?
                .models
                .iter()
                .any(|item| item.model == model && item.installed)
        {
            state.muscriptor_install.reinstall(home, model);
        } else if !enabled {
            state.muscriptor_install.cancel(model);
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_muscriptor_cancel_download(
    state: tauri::State<'_, Management>,
    model: ossia_types::MuscriptorVariant,
) -> Result<()> {
    state.muscriptor_install.cancel(model);
    Ok(())
}

#[tauri::command]
async fn management_muscriptor_delete(
    state: tauri::State<'_, Management>,
    model: ossia_types::MuscriptorVariant,
) -> Result<()> {
    state
        .muscriptor_install
        .delete(&config(&state)?.home, model)
        .await
}

#[tauri::command]
async fn management_muscriptor_reinstall(
    state: tauri::State<'_, Management>,
    model: ossia_types::MuscriptorVariant,
) -> Result<()> {
    let home = config(&state)?.home;
    let preferences = ossia_backend::preferences::load(&home)?;
    if !ossia_backend::audio_models::supported()
        || !preferences.muscriptor_enabled
        || !preferences.muscriptor_models().contains(&model)
    {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "MuScriptor is not enabled or supported",
        ));
    }
    state.muscriptor_install.reinstall(home, model);
    Ok(())
}

#[tauri::command]
async fn management_muscriptor_update(
    state: tauri::State<'_, Management>,
    model: ossia_types::MuscriptorVariant,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_model_update_backend(&home)?;
        let status = state.muscriptor_install.status(&home)?;
        if !status.supported
            || !status
                .models
                .iter()
                .any(|entry| entry.model == model && entry.update_available && !entry.downloading)
        {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "MuScriptor update is unavailable",
            ));
        }
        state.muscriptor_install.reinstall(home, model);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_audiveris_install_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudiverisInstallStatus> {
    let home = config(&state)?.home;
    let manager = state.audiveris_install.clone();
    tauri::async_runtime::spawn_blocking(move || manager.status(&home))
        .await
        .map_err(storage)
}

#[tauri::command]
async fn management_audiveris_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    let config = config(&state)?;
    if enabled && !audiveris_install::SUPPORTED {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Audiveris installation is not supported on this platform",
        ));
    }
    let _file_guard = ossia_backend::preferences::lock(&config.home)?;
    let _guard = state
        .preferences_lock
        .lock()
        .map_err(|_| storage("preferences lock is poisoned"))?;
    let mut preferences = ossia_backend::preferences::load(&config.home)?;
    preferences.audiveris_enabled = enabled;
    if !enabled {
        let cancelled = state.audiveris_languages.cancel_downloading();
        preferences.audiveris_languages.retain(|language| {
            !cancelled.contains(language)
                || ossia_backend::ocr_data::installed(&config.home, *language)
        });
    }
    ossia_backend::preferences::save(&config.home, &preferences)?;
    state.audiveris_install.set_enabled(config.home, enabled);
    Ok(())
}

#[tauri::command]
async fn management_audiveris_update(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    ensure_model_update_backend(&home)?;
    state.audiveris_install.update(home);
    Ok(())
}

#[tauri::command]
async fn management_audiveris_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state
        .audiveris_install
        .set_enabled(config(&state)?.home, false);
    Ok(())
}

#[tauri::command]
async fn management_audiveris_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.audiveris_install.delete(&config(&state)?.home).await
}

#[tauri::command]
async fn management_audiveris_languages_status(
    state: tauri::State<'_, Management>,
) -> Result<Vec<ossia_types::AudiverisLanguageStatus>> {
    let home = config(&state)?.home;
    let manager = state.audiveris_languages.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let preferences = ossia_backend::preferences::load(&home)?;
        Ok(manager.status(&home, &preferences.audiveris_languages))
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
async fn management_audiveris_language_set_enabled(
    state: tauri::State<'_, Management>,
    language: ossia_types::AudiverisLanguage,
    enabled: bool,
) -> Result<()> {
    let config = config(&state)?;
    if enabled && !audiveris_install::SUPPORTED {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Audiveris installation is not supported on this platform",
        ));
    }
    let _file_guard = ossia_backend::preferences::lock(&config.home)?;
    let _guard = state
        .preferences_lock
        .lock()
        .map_err(|_| storage("preferences lock is poisoned"))?;
    let mut preferences = ossia_backend::preferences::load(&config.home)?;
    preferences
        .audiveris_languages
        .retain(|existing| *existing != language);
    if enabled {
        preferences.audiveris_languages.push(language);
    }
    ossia_backend::preferences::save(&config.home, &preferences)?;
    state
        .audiveris_languages
        .set_enabled(config.home, language, enabled);
    Ok(())
}

#[tauri::command]
async fn management_audiveris_language_update(
    state: tauri::State<'_, Management>,
    language: ossia_types::AudiverisLanguage,
) -> Result<()> {
    let home = config(&state)?.home;
    ensure_model_update_backend(&home)?;
    state.audiveris_languages.update(home, language);
    Ok(())
}

#[tauri::command]
async fn management_audiveris_language_cancel(
    state: tauri::State<'_, Management>,
    language: ossia_types::AudiverisLanguage,
) -> Result<()> {
    state
        .audiveris_languages
        .set_enabled(config(&state)?.home, language, false);
    Ok(())
}

#[tauri::command]
async fn management_audiveris_language_delete(
    state: tauri::State<'_, Management>,
    language: ossia_types::AudiverisLanguage,
) -> Result<()> {
    state
        .audiveris_languages
        .delete(&config(&state)?.home, language)
}

#[tauri::command]
async fn management_ossia_omr_settings_set(
    app: tauri::AppHandle,
    state: tauri::State<'_, Management>,
    change: OssiaOmrSettingsChange,
) -> Result<ManagementPreferences> {
    let config = config(&state)?;
    if change.clear_url && change.url.is_some() {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "clearUrl and url are mutually exclusive",
        ));
    }
    if change.clear_token && change.token.is_some() {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "clearToken and token are mutually exclusive",
        ));
    }
    let _file_guard = ossia_backend::preferences::lock(&config.home)?;
    let preferences_lock = state.preferences_lock.clone();
    let _guard = preferences_lock
        .lock()
        .map_err(|_| storage("preferences lock is poisoned"))?;
    let mut preferences = ossia_backend::preferences::load(&config.home)?;
    preferences.ossia_omr_enabled = Some(
        change
            .enabled
            .unwrap_or_else(|| preferences.ossia_omr_enabled()),
    );
    preferences.ossia_omr_provider = change.provider;
    if change.provider == OssiaOmrProvider::Custom {
        if change.clear_url {
            preferences.ossia_omr_url = None;
        } else if let Some(url) = change.url {
            preferences.ossia_omr_url =
                Some(ossia_backend::preferences::validate_ossia_omr_url(&url)?);
        }
    }
    let token_slot = match change.provider {
        OssiaOmrProvider::Ossia => &mut preferences.ossia_omr_token,
        OssiaOmrProvider::Custom => &mut preferences.ossia_omr_custom_token,
    };
    if change.clear_token {
        *token_slot = None;
    } else if let Some(token) = change.token {
        *token_slot = Some(ossia_backend::preferences::normalize_ossia_omr_token(
            &token,
        )?);
    }
    ossia_backend::preferences::save(&config.home, &preferences)?;
    preferences::snapshot(&app, &preferences)
}

#[tauri::command]
fn management_autostart_set(app: tauri::AppHandle, enabled: bool) -> Result<bool> {
    preferences::set_autostart(&app, enabled)
}

#[tauri::command]
async fn management_storage_status(state: tauri::State<'_, Management>) -> Result<StorageStatus> {
    let config = config(&state)?;
    let discovery = ipc::connect(&config.home).await?;
    let value = ipc::call(&discovery.endpoint, "storage-status", json!({})).await?;
    serde_json::from_value(value).map_err(storage)
}

#[tauri::command]
async fn management_storage_cleanup(
    state: tauri::State<'_, Management>,
) -> Result<StorageCleanupReport> {
    let config = config(&state)?;
    let discovery = ipc::connect(&config.home).await?;
    let value = ipc::call(&discovery.endpoint, "storage-cleanup", json!({})).await?;
    serde_json::from_value(value).map_err(storage)
}

async fn management_runtime_call<T: DeserializeOwned>(
    config: &server::Config,
    method: &str,
    params: serde_json::Value,
) -> Result<T> {
    let discovery = ipc::connect(&config.home).await?;
    let value = ipc::call(&discovery.endpoint, method, params).await?;
    serde_json::from_value(value).map_err(storage)
}

#[tauri::command]
async fn management_scores(
    state: tauri::State<'_, Management>,
    args: ListArgs,
) -> Result<ManagementScorePage> {
    management_runtime_call(&config(&state)?, "management-scores", json!(args)).await
}

#[tauri::command]
async fn management_archived_scores(
    state: tauri::State<'_, Management>,
    args: ListArgs,
) -> Result<ManagementScorePage> {
    management_runtime_call(&config(&state)?, "management-archived-scores", json!(args)).await
}

#[tauri::command]
async fn management_score_preview(
    state: tauri::State<'_, Management>,
    args: ManagementScorePreviewArgs,
) -> Result<ManagementScorePreview> {
    management_runtime_call(&config(&state)?, "management-score-preview", json!(args)).await
}

#[tauri::command]
async fn management_archive_score(
    state: tauri::State<'_, Management>,
    args: DocumentIdArgs,
) -> Result<TrashedDocumentSummary> {
    management_runtime_call(&config(&state)?, "management-archive-score", json!(args)).await
}

#[tauri::command]
async fn management_restore_score(
    state: tauri::State<'_, Management>,
    args: DocumentIdArgs,
) -> Result<DocumentSummary> {
    management_runtime_call(&config(&state)?, "untrash", json!(args)).await
}

#[tauri::command]
async fn management_delete_score(
    state: tauri::State<'_, Management>,
    args: DocumentIdArgs,
) -> Result<PurgedDocument> {
    management_runtime_call(&config(&state)?, "purge", json!(args)).await
}

#[tauri::command]
async fn management_open_score(
    state: tauri::State<'_, Management>,
    args: DocumentIdArgs,
) -> Result<()> {
    let url: String =
        management_runtime_call(&config(&state)?, "management-score-url", json!(args)).await?;
    tauri::async_runtime::spawn_blocking(move || open_external(&url))
        .await
        .map_err(storage)?
}

pub(crate) fn open_external(target: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("/usr/bin/open");
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("rundll32.exe");
    #[cfg(target_os = "windows")]
    command.arg("url.dll,FileProtocolHandler");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = std::process::Command::new("xdg-open");
    let status = command.arg(target).status().map_err(storage)?;
    if !status.success() {
        return Err(storage("default browser could not open the link"));
    }
    Ok(())
}

fn startup_error_message(
    error: &str,
    preferences_path: Option<&std::path::Path>,
    language: UiLanguage,
) -> (&'static str, String) {
    let (title, intro, label) = if language == UiLanguage::ZhCn {
        ("Ossia 无法启动", "启动时发生错误。", "配置文件")
    } else {
        (
            "Ossia could not start",
            "An error occurred during startup.",
            "Preferences file",
        )
    };
    let location = preferences_path
        .map(|path| format!("\n\n{label}: {}", path.display()))
        .unwrap_or_default();
    (title, format!("{intro}\n\n{error}{location}"))
}

fn show_startup_error(error: &str, preferences_path: Option<&std::path::Path>) {
    let (title, message) =
        startup_error_message(error, preferences_path, preferences::system_language());
    eprintln!("ossia: {message}");
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(message)
        .set_level(rfd::MessageLevel::Error)
        .show();
}

pub fn run(config: Result<server::Config>, show_main_window: bool) {
    ossia_backend::diagnostics::event("info", "desktop.start", serde_json::json!({}));
    let _instance = match &config {
        Ok(config) => match single_instance::acquire(&config.home) {
            Ok(Some(owner)) => Some(owner),
            Ok(None) => {
                if show_main_window {
                    if let Err(error) = tauri::async_runtime::block_on(single_instance::activate(
                        &config.home,
                        Duration::from_secs(30),
                    )) {
                        show_startup_error(&error.to_string(), None);
                    }
                }
                return;
            }
            Err(error) => {
                show_startup_error(&error.to_string(), None);
                return;
            }
        },
        Err(_) => None,
    };
    let config = config.and_then(|config| {
        ossia_integrations::launcher::publish(
            &config.home,
            &std::env::current_exe().map_err(storage)?,
        )?;
        Ok(config)
    });
    if let Err(error) = &config {
        ossia_backend::diagnostics::event(
            "error",
            "desktop.configuration_failed",
            serde_json::json!({"errorCode":error.code}),
        );
    }
    if let Ok(config) = &config {
        if let Err(error) = tauri::async_runtime::block_on(prepare_model_migration(config)) {
            show_startup_error(&error.to_string(), None);
            return;
        }
    }
    let initial_preferences = match &config {
        Ok(config) => preferences::initialize(config),
        Err(error) => Err(error.clone()),
    };
    if let Err(error) = &initial_preferences {
        let preferences_path = config
            .as_ref()
            .ok()
            .map(|config| config.home.join("preferences.json"));
        show_startup_error(&error.to_string(), preferences_path.as_deref());
        return;
    }
    let autostart_args = match &config {
        Ok(config) => preferences::autostart_args(config),
        Err(_) => Vec::new(),
    };
    let update = config
        .as_ref()
        .ok()
        .map(|config| update::UpdateService::new(&config.home));
    let management = Management {
        config: config.clone(),
        runtime_lock: Arc::new(tokio::sync::Mutex::new(())),
        preferences_lock: Arc::new(Mutex::new(())),
        quit: QuitState::new(),
        update,
        audiveris_install: audiveris_install::AudiverisInstallManager::default(),
        audiveris_languages: audiveris_languages::AudiverisLanguageManager::default(),
        muscriptor_install: muscriptor_install::Manager::default(),
        realesrgan_install: realesrgan_install::Manager::default(),
        mobimml_piano_install: mobimml_piano_install::Manager::default(),
        sounds: sounds::Manager::default(),
        beat_this_install: beat_this_install::Manager::default(),
        duet_install: audio_bundle::Manager::new(audio_bundle::Model::Duet),
        dettato_install: audio_bundle::Manager::new(audio_bundle::Model::Dettato),
        copisteria_install: copisteria_install::Manager::default(),
        homr_install: homr_install::Manager::default(),
    };
    if let (Ok(config), Ok(preferences)) = (&config, &initial_preferences) {
        if preferences.audiveris_enabled {
            management
                .audiveris_install
                .set_enabled(config.home.clone(), true);
        }
        management.audiveris_install.cleanup(config.home.clone());
        if preferences.muscriptor_enabled {
            for model in preferences.muscriptor_models() {
                if !ossia_backend::muscriptor::installed(&config.home, model) {
                    management
                        .muscriptor_install
                        .reinstall(config.home.clone(), model);
                }
            }
        }
        for model in ossia_backend::muscriptor::VARIANTS {
            management
                .muscriptor_install
                .cleanup(config.home.clone(), model);
        }
        if preferences.realesrgan_enabled {
            for &model in &preferences.realesrgan_models {
                if !ossia_backend::realesrgan::installed(&config.home, model) {
                    management
                        .realesrgan_install
                        .install(config.home.clone(), model);
                }
            }
        }
        for model in [
            ossia_types::RealEsrganVariant::Fp32,
            ossia_types::RealEsrganVariant::X4Fp32,
        ] {
            management
                .realesrgan_install
                .cleanup(config.home.clone(), model);
        }
        if preferences.mobimml_piano_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::mobimml_piano::installed(&config.home)
        {
            management
                .mobimml_piano_install
                .install(config.home.clone());
        }
        management
            .mobimml_piano_install
            .cleanup(config.home.clone());
        if preferences.beat_this_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::beat_this::installed(&config.home)
        {
            management.beat_this_install.install(config.home.clone());
        }
        management.beat_this_install.cleanup(config.home.clone());
        if preferences.duet_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::duet::installed(&config.home)
        {
            management.duet_install.install(config.home.clone());
        }
        management.duet_install.cleanup(config.home.clone());
        if preferences.dettato_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::dettato::installed(&config.home)
        {
            management.dettato_install.install(config.home.clone());
        }
        management.dettato_install.cleanup(config.home.clone());
        if preferences.copisteria_enabled
            && ossia_backend::copisteria::supported()
            && !ossia_backend::copisteria::installed(&config.home)
        {
            management.copisteria_install.install(config.home.clone());
        }
        management.copisteria_install.cleanup(config.home.clone());
        if preferences.homr_enabled
            && ossia_backend::homr::supported()
            && !ossia_backend::homr::installed(&config.home)
        {
            management.homr_install.install(config.home.clone());
        }
        management.homr_install.cleanup(config.home.clone());
        for &language in &preferences.audiveris_languages {
            management
                .audiveris_languages
                .set_enabled(config.home.clone(), language, true);
        }
    }
    let autostart = tauri_plugin_autostart::Builder::new()
        .app_name(if cfg!(debug_assertions) {
            "ossia-dev"
        } else {
            "ossia"
        })
        .args(autostart_args)
        .build();

    let builder = tauri::Builder::default()
        .plugin(autostart)
        .manage(management.clone());
    let app = builder
        .setup(move |app| {
            preferences::refresh_autostart(app.handle())?;
            let preferences = initial_preferences.clone()?;
            let language = preferences::language(&preferences);
            start_runtime(app.handle().clone(), config.clone(), management.clone());
            window::create(
                app.handle(),
                preferences::show_on_startup(preferences.startup_action, show_main_window),
                language,
            )?;
            if let Ok(config) = &config {
                let listener = single_instance::listen(&config.home)?;
                single_instance::serve(listener, app.handle().clone());
            }
            tray::install(app.handle(), language, preferences.tray_click_action)?;
            if let Ok(config) = config.clone() {
                watch_language(app.handle().clone(), config, language);
            }
            update::runtime::start_update_schedule(app.handle().clone(), management.clone());

            let handle = app.handle().clone();
            let config = config.clone();
            std::thread::spawn(move || {
                if let Ok(config) = config {
                    if let Ok(integrator) = integrator(&config) {
                        let _ = integrator.sync_managed();
                    }
                }
                let _ = handle.emit("agents-updated", ());
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            management_status,
            management_skills_state,
            management_skills_change,
            management_open_data_directory,
            management_open_log_directory,
            management_open_service,
            management_start,
            management_stop,
            management_doctor,
            management_agents_state,
            management_agent_manual_integration,
            management_agents_change,
            management_agents_forget,
            management_preferences,
            management_preferences_change,
            management_ossia_omr_settings_set,
            management_muscriptor_status,
            management_realesrgan_status,
            management_realesrgan_set_enabled,
            management_realesrgan_set_model,
            management_realesrgan_delete,
            management_realesrgan_update,
            management_realesrgan_cancel,
            management_mobimml_piano_status,
            management_mobimml_piano_set_enabled,
            management_mobimml_piano_cancel,
            management_mobimml_piano_delete,
            management_mobimml_piano_reinstall,
            management_mobimml_piano_update,
            management_sounds,
            management_sound_change,
            management_sound_preview,
            management_beat_this_status,
            management_duet_status,
            management_dettato_status,
            management_duet_set_enabled,
            management_dettato_set_enabled,
            management_duet_delete,
            management_dettato_delete,
            management_duet_update,
            management_dettato_update,
            management_duet_cancel,
            management_dettato_cancel,
            management_beat_this_set_enabled,
            management_beat_this_delete,
            management_beat_this_update,
            management_beat_this_cancel,
            management_copisteria_status,
            management_copisteria_set_enabled,
            management_copisteria_cancel,
            management_copisteria_delete,
            management_copisteria_reinstall,
            management_copisteria_update,
            management_homr_status,
            management_homr_set_enabled,
            management_homr_cancel,
            management_homr_delete,
            management_homr_reinstall,
            management_homr_update,
            management_muscriptor_set_enabled,
            management_muscriptor_set_model,
            management_muscriptor_cancel_download,
            management_muscriptor_delete,
            management_muscriptor_reinstall,
            management_muscriptor_update,
            management_audiveris_install_status,
            management_audiveris_set_enabled,
            management_audiveris_update,
            management_audiveris_cancel,
            management_audiveris_delete,
            management_audiveris_languages_status,
            management_audiveris_language_set_enabled,
            management_audiveris_language_update,
            management_audiveris_language_cancel,
            management_audiveris_language_delete,
            management_autostart_set,
            management_storage_status,
            management_storage_cleanup,
            management_scores,
            management_archived_scores,
            management_score_preview,
            management_archive_score,
            management_restore_score,
            management_delete_score,
            management_open_score,
            update::runtime::update_state,
            update::runtime::update_check,
            update::runtime::update_cancel,
            update::runtime::release_notes,
            update::runtime::update_apply,
            update::runtime::update_token_set,
            update::runtime::open_external_url
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(error) => {
            show_startup_error(&error.to_string(), None);
            return;
        }
    };

    app.run(|handle, event| match event {
        tauri::RunEvent::ExitRequested { api, .. } => {
            let quit = handle.state::<Management>().quit.clone();
            if !quit.approved() {
                api.prevent_exit();
                request_quit(handle);
            }
        }
        tauri::RunEvent::Exit => {
            update::runtime::finish_update_on_quit(&handle.state::<Management>())
        }
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen { .. } => {
            if let Err(error) = window::show(handle) {
                eprintln!("ossia: cannot reopen the management window: {error}");
            }
        }
        _ => {}
    });
    ossia_backend::diagnostics::event("info", "desktop.stop", serde_json::json!({}));
}

#[cfg(test)]
#[path = "../tests/lib.rs"]
mod tests;
