use crate::{
    Management, config, preferences, runtime::restart_after_preferences_save, storage, tray, window,
};
use ossia_backend::{
    AppError, ErrorCode, ManagementPreferences, ManagementPreferencesChange, Result,
    TrayClickAction, UiLanguage, UiPreferences, ipc, server,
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
        && let Some(service) = &state.update
        && service.is_in_flight()
    {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "cannot change the update source while an update is in progress",
        ));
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
    if (previous.update_channel != next.update_channel
        || previous.update_source != next.update_source)
        && let Err(error) = ossia_backend::update_status::clear(&config.home)
    {
        eprintln!("ossia: cannot clear update status: {error}");
    }
    if previous.update_channel != next.update_channel
        && let Some(service) = &state.update
    {
        service.set_channel(next.update_channel);
    }
    if previous.update_source != next.update_source
        && let Some(service) = &state.update
    {
        service.set_source(next.update_source);
    }
    drop(runtime_guard);
    if previous.language != next.language
        && let Err(error) = notify_runtime_language(&config, next.language).await
        && error.code != ErrorCode::RuntimeUnavailable
    {
        eprintln!("ossia: cannot update runtime language: {error}");
    }
    preferences::snapshot(&app, &next)
}

#[tauri::command]
pub(crate) fn management_autostart_set(app: tauri::AppHandle, enabled: bool) -> Result<bool> {
    preferences::set_autostart(&app, enabled)
}
