use crate::model_install::ensure_update_backend;
use crate::{config, storage, Management};
use ossia_backend::{AppError, ErrorCode, Result};

#[tauri::command]
pub(crate) async fn management_homr_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::HomrStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.models.homr.status(&config(&state)?.home))
        .await
        .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_homr_set_enabled(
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
        if enabled && !state.models.homr.status(&home)?.installed {
            state.models.homr.install(home);
        } else if !enabled {
            state.models.homr.cancel();
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_homr_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.homr.cancel();
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_homr_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.homr.delete(&config(&state)?.home).await
}

#[tauri::command]
pub(crate) async fn management_homr_reinstall(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    if !ossia_backend::homr::supported() || !ossia_backend::preferences::load(&home)?.homr_enabled {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "homr is not enabled or supported",
        ));
    }
    state.models.homr.install(home);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_homr_update(state: tauri::State<'_, Management>) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_update_backend(&home)?;
        let status = state.models.homr.status(&home)?;
        if !status.supported || !status.update_available || status.downloading {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "homr update is unavailable",
            ));
        }
        state.models.homr.install(home);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_copisteria_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::CopisteriaStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.models.copisteria.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_copisteria_set_enabled(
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
        if enabled && !state.models.copisteria.status(&home)?.installed {
            state.models.copisteria.install(home);
        } else if !enabled {
            state.models.copisteria.cancel();
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_copisteria_cancel(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    state.models.copisteria.cancel();
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_copisteria_delete(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    let home = config(&state)?.home;
    state.models.copisteria.delete(&home).await
}

#[tauri::command]
pub(crate) async fn management_copisteria_reinstall(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    let home = config(&state)?.home;
    if !ossia_backend::copisteria::supported()
        || !ossia_backend::preferences::load(&home)?.copisteria_enabled
    {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Copisteria is not enabled or supported",
        ));
    }
    state.models.copisteria.install(home);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_copisteria_update(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_update_backend(&home)?;
        let status = state.models.copisteria.status(&home)?;
        if !status.supported || !status.update_available || status.downloading {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Copisteria update is unavailable",
            ));
        }
        state.models.copisteria.install(home);
        Ok(())
    })
    .await
    .map_err(storage)?
}
