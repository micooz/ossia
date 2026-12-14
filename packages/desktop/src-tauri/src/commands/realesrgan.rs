use crate::model_install::ensure_update_backend;
use crate::{config, storage, Management};
use ossia_backend::{AppError, ErrorCode, Result};

#[tauri::command]
pub(crate) async fn management_realesrgan_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::RealEsrganInstallStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.models.realesrgan.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_realesrgan_set_enabled(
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
            let cancelled = state.models.realesrgan.cancel_downloading();
            preferences.realesrgan_models.retain(|model| {
                !cancelled.contains(model) || ossia_backend::realesrgan::installed(&home, *model)
            });
        }
        ossia_backend::preferences::save(&home, &preferences)?;
        if enabled {
            let status = state.models.realesrgan.status(&home)?;
            for model in preferences.realesrgan_models {
                if !status
                    .models
                    .iter()
                    .any(|item| item.model == model && item.installed)
                {
                    state.models.realesrgan.install(home.clone(), model);
                }
            }
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_realesrgan_set_model(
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
                .models
                .realesrgan
                .status(&home)?
                .models
                .iter()
                .any(|item| item.model == model && item.installed)
        {
            state.models.realesrgan.install(home, model);
        } else if !enabled {
            state.models.realesrgan.cancel(model);
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_realesrgan_delete(
    state: tauri::State<'_, Management>,
    model: ossia_types::RealEsrganVariant,
) -> Result<()> {
    state
        .models
        .realesrgan
        .delete(&config(&state)?.home, model)
        .await
}

#[tauri::command]
pub(crate) async fn management_realesrgan_update(
    state: tauri::State<'_, Management>,
    model: ossia_types::RealEsrganVariant,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_update_backend(&home)?;
        let status = state.models.realesrgan.status(&home)?;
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
        state.models.realesrgan.install(home, model);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_realesrgan_cancel(
    state: tauri::State<'_, Management>,
    model: ossia_types::RealEsrganVariant,
) -> Result<()> {
    state.models.realesrgan.cancel(model);
    Ok(())
}
