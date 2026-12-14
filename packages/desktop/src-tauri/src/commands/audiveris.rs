use crate::model_install::ensure_update_backend;
use crate::{config, model_install::audiveris_install, storage, Management};
use ossia_backend::{AppError, ErrorCode, Result};

#[tauri::command]
pub(crate) async fn management_audiveris_install_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudiverisInstallStatus> {
    let home = config(&state)?.home;
    let manager = state.models.audiveris.clone();
    tauri::async_runtime::spawn_blocking(move || manager.status(&home))
        .await
        .map_err(storage)
}

#[tauri::command]
pub(crate) async fn management_audiveris_set_enabled(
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
        let cancelled = state.models.audiveris_languages.cancel_downloading();
        preferences.audiveris_languages.retain(|language| {
            !cancelled.contains(language)
                || ossia_backend::ocr_data::installed(&config.home, *language)
        });
    }
    ossia_backend::preferences::save(&config.home, &preferences)?;
    state.models.audiveris.set_enabled(config.home, enabled);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_audiveris_update(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    ensure_update_backend(&home)?;
    state.models.audiveris.update(home);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_audiveris_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state
        .models
        .audiveris
        .set_enabled(config(&state)?.home, false);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_audiveris_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.audiveris.delete(&config(&state)?.home).await
}

#[tauri::command]
pub(crate) async fn management_audiveris_languages_status(
    state: tauri::State<'_, Management>,
) -> Result<Vec<ossia_types::AudiverisLanguageStatus>> {
    let home = config(&state)?.home;
    let manager = state.models.audiveris_languages.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let preferences = ossia_backend::preferences::load(&home)?;
        Ok(manager.status(&home, &preferences.audiveris_languages))
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_audiveris_language_set_enabled(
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
        .models
        .audiveris_languages
        .set_enabled(config.home, language, enabled);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_audiveris_language_update(
    state: tauri::State<'_, Management>,
    language: ossia_types::AudiverisLanguage,
) -> Result<()> {
    let home = config(&state)?.home;
    ensure_update_backend(&home)?;
    state.models.audiveris_languages.update(home, language);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_audiveris_language_cancel(
    state: tauri::State<'_, Management>,
    language: ossia_types::AudiverisLanguage,
) -> Result<()> {
    state
        .models
        .audiveris_languages
        .set_enabled(config(&state)?.home, language, false);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_audiveris_language_delete(
    state: tauri::State<'_, Management>,
    language: ossia_types::AudiverisLanguage,
) -> Result<()> {
    state
        .models
        .audiveris_languages
        .delete(&config(&state)?.home, language)
}
