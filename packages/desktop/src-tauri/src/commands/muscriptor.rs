use crate::model_install::ensure_update_backend;
use crate::{config, storage, Management};
use ossia_backend::{AppError, ErrorCode, Result};

#[tauri::command]
pub(crate) async fn management_muscriptor_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::MuscriptorInstallStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.models.muscriptor.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_muscriptor_set_enabled(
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
            let cancelled = state.models.muscriptor.cancel_downloading();
            let mut models = preferences.muscriptor_models();
            models.retain(|model| {
                !cancelled.contains(model)
                    || ossia_backend::muscriptor::installed(&config.home, *model)
            });
            preferences.muscriptor_models = Some(models);
        }
        ossia_backend::preferences::save(&config.home, &preferences)?;
        if enabled {
            let status = state.models.muscriptor.status(&config.home)?;
            for model in preferences.muscriptor_models() {
                if !status
                    .models
                    .iter()
                    .any(|item| item.model == model && item.installed)
                {
                    state
                        .models
                        .muscriptor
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
pub(crate) async fn management_muscriptor_set_model(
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
                .models
                .muscriptor
                .status(&home)?
                .models
                .iter()
                .any(|item| item.model == model && item.installed)
        {
            state.models.muscriptor.reinstall(home, model);
        } else if !enabled {
            state.models.muscriptor.cancel(model);
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_muscriptor_cancel_download(
    state: tauri::State<'_, Management>,
    model: ossia_types::MuscriptorVariant,
) -> Result<()> {
    state.models.muscriptor.cancel(model);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_muscriptor_delete(
    state: tauri::State<'_, Management>,
    model: ossia_types::MuscriptorVariant,
) -> Result<()> {
    state
        .models
        .muscriptor
        .delete(&config(&state)?.home, model)
        .await
}

#[tauri::command]
pub(crate) async fn management_muscriptor_reinstall(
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
    state.models.muscriptor.reinstall(home, model);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_muscriptor_update(
    state: tauri::State<'_, Management>,
    model: ossia_types::MuscriptorVariant,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_update_backend(&home)?;
        let status = state.models.muscriptor.status(&home)?;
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
        state.models.muscriptor.reinstall(home, model);
        Ok(())
    })
    .await
    .map_err(storage)?
}
