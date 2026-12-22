use ossia_backend::{
    path_text, server, AppError, ErrorCode, ManagementPreferences, Result, StartupAction,
    TrayClickAction, UiLanguage, UiPreferences, OSSIA_OMR_URL,
};
use std::time::Duration;
use tauri::Emitter;
use tauri_plugin_autostart::ManagerExt;

/// Load preferences and seed the language from the operating system on first launch.
pub fn initialize(config: &server::Config) -> Result<UiPreferences> {
    ossia_backend::preferences::migrate(&config.home)?;
    let _guard = ossia_backend::preferences::lock(&config.home)?;
    let mut preferences = ossia_backend::preferences::load(&config.home)?;
    if preferences.language.is_none() {
        preferences.language = Some(system_language());
        ossia_backend::preferences::save(&config.home, &preferences)?;
    }
    Ok(preferences)
}

pub fn rollback(
    home: &std::path::Path,
    previous: &UiPreferences,
    saved: &UiPreferences,
) -> Result<()> {
    let _guard = ossia_backend::preferences::lock(home)?;
    let mut current = ossia_backend::preferences::load(home)?;
    macro_rules! restore {
        ($($field:ident),+ $(,)?) => {
            $(if previous.$field != saved.$field && current.$field == saved.$field {
                current.$field = previous.$field;
            })+
        };
    }
    restore!(
        theme,
        language,
        tray_click_action,
        startup_action,
        storage_cache_limit,
        storage_auto_cleanup,
        lan_access,
        allow_lan_score_copy,
        auto_download,
        update_channel,
        update_source,
    );
    ossia_backend::preferences::save(home, &current)
}

pub(crate) fn watch_language(app: tauri::AppHandle, config: server::Config, initial: UiLanguage) {
    tauri::async_runtime::spawn(async move {
        let mut applied = initial;
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let Ok(current) = ossia_backend::preferences::load(&config.home) else {
                continue;
            };
            let language = language(&current);
            if applied == language {
                continue;
            }
            if crate::tray::apply(&app, language, current.tray_click_action).is_err()
                || crate::window::set_language(&app, language).is_err()
            {
                continue;
            }
            applied = language;
            let _ = app.emit("ui-language-changed", language);
        }
    });
}

pub fn system_language() -> UiLanguage {
    sys_locale::get_locale()
        .as_deref()
        .and_then(UiLanguage::from_locale)
        .unwrap_or_default()
}

pub fn snapshot<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    preferences: &UiPreferences,
) -> Result<ManagementPreferences> {
    let debug = cfg!(debug_assertions);
    let launch_at_login = if debug {
        false
    } else {
        app.autolaunch()
            .is_enabled()
            .map_err(|error| AppError::new(ErrorCode::StorageError, error.to_string()))?
    };
    Ok(ManagementPreferences {
        theme: preferences.theme,
        language: preferences.language,
        tray_click_action: preferences.tray_click_action.effective(),
        startup_action: preferences.startup_action,
        tray_click_action_editable: !cfg!(target_os = "linux"),
        storage_cache_limit: preferences.storage_cache_limit,
        storage_auto_cleanup: preferences.storage_auto_cleanup,
        lan_access: preferences.lan_access,
        allow_lan_score_copy: preferences.allow_lan_score_copy,
        auto_download: preferences.auto_download,
        update_channel: crate::update::version::effective_channel(
            preferences.update_channel,
            crate::update::version::build_stamp(),
        ),
        update_channel_preference: preferences.update_channel,
        update_source: preferences.update_source,
        github_token_masked: ossia_backend::preferences::masked_token(
            preferences.github_token.as_deref(),
        ),
        ossia_omr_provider: preferences.ossia_omr_provider,
        audiveris_enabled: preferences.audiveris_enabled,
        ossia_omr_enabled: preferences.ossia_omr_enabled(),
        ossia_omr_official_url: OSSIA_OMR_URL.to_string(),
        ossia_omr_url: preferences.ossia_omr_url.clone(),
        ossia_omr_token_masked: ossia_backend::preferences::masked_token(
            preferences.ossia_omr_token.as_deref(),
        ),
        ossia_omr_custom_token_masked: ossia_backend::preferences::masked_token(
            preferences.ossia_omr_custom_token.as_deref(),
        ),
        launch_at_login,
        launch_at_login_editable: !debug,
        app_version: app.package_info().version.to_string(),
    })
}

/// Refresh release autostart entries and remove development registrations.
pub fn refresh_autostart<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<()> {
    let manager = app.autolaunch();
    if cfg!(debug_assertions) {
        return manager
            .disable()
            .map_err(|error| AppError::new(ErrorCode::StorageError, error.to_string()));
    }
    if manager
        .is_enabled()
        .map_err(|error| AppError::new(ErrorCode::StorageError, error.to_string()))?
    {
        manager
            .enable()
            .map_err(|error| AppError::new(ErrorCode::StorageError, error.to_string()))?;
    }
    Ok(())
}

pub fn set_autostart<R: tauri::Runtime>(app: &tauri::AppHandle<R>, enabled: bool) -> Result<bool> {
    if cfg!(debug_assertions) {
        return Ok(false);
    }
    let manager = app.autolaunch();
    if enabled {
        manager
            .enable()
            .map_err(|error| AppError::new(ErrorCode::StorageError, error.to_string()))?;
    } else {
        manager
            .disable()
            .map_err(|error| AppError::new(ErrorCode::StorageError, error.to_string()))?;
    }
    manager
        .is_enabled()
        .map_err(|error| AppError::new(ErrorCode::StorageError, error.to_string()))
}

/// Preserve the data root and explicit overrides while allowing packaged resources to move.
pub fn autostart_args(config: &server::Config) -> Result<Vec<String>> {
    let mut args = vec![
        "--home".into(),
        path_text(&config.home),
        "--port".into(),
        config.port.to_string(),
    ];
    let executable = std::env::current_exe().map_err(crate::storage)?;
    args.extend(ossia_backend::cli::resource_override_args(
        config,
        &executable,
    )?);
    if let Some(origin) = &config.dev_origin {
        args.push("--dev-origin".into());
        args.push(origin.clone());
    }
    if let Some(listen) = config.listen {
        args.push("--listen".into());
        args.push(listen.to_string());
    }
    if let Some(public_url) = &config.public_url {
        args.push("--public-url".into());
        args.push(public_url.clone());
    }
    Ok(args)
}

pub fn show_on_startup(action: StartupAction, show_main_window: bool) -> bool {
    show_main_window && action == StartupAction::Window
}

pub fn language(preferences: &UiPreferences) -> UiLanguage {
    preferences.language.unwrap_or_else(system_language)
}

pub fn action_value(action: TrayClickAction) -> u8 {
    match action {
        TrayClickAction::Menu => 0,
        TrayClickAction::Window => 1,
    }
}

pub fn action_from_value(value: u8) -> TrayClickAction {
    if value == 0 {
        TrayClickAction::Menu
    } else {
        TrayClickAction::Window
    }
}

#[cfg(test)]
#[path = "../tests/preferences.rs"]
mod tests;
