use crate::{
    config, preferences, runtime::restart_after_preferences_save, storage, tray, window, Management,
};
use ossia_backend::{
    ipc, server, AppError, ErrorCode, ManagementPreferences, ManagementPreferencesChange,
    OssiaOmrProvider, OssiaOmrSettingsChange, Result, TrayClickAction, UiLanguage, UiPreferences,
};
use serde_json::json;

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

#[tauri::command]
pub(crate) async fn management_preferences(
    app: tauri::AppHandle,
    state: tauri::State<'_, Management>,
) -> Result<ManagementPreferences> {
    let config = config(&state)?;
    let preferences = ossia_backend::preferences::load(&config.home)?;
    preferences::snapshot(&app, &preferences)
}

#[tauri::command]
pub(crate) async fn management_preferences_change(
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
        allow_lan_score_copy: change
            .allow_lan_score_copy
            .unwrap_or(previous.allow_lan_score_copy),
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
        scnet_enabled: previous.scnet_enabled,
        transkun_enabled: previous.transkun_enabled,
        basic_pitch_enabled: previous.basic_pitch_enabled,
        rosvot_enabled: previous.rosvot_enabled,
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
pub(crate) async fn management_ossia_omr_settings_set(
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
pub(crate) fn management_autostart_set(app: tauri::AppHandle, enabled: bool) -> Result<bool> {
    preferences::set_autostart(&app, enabled)
}
