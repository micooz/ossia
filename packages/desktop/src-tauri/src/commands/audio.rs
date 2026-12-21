use crate::model_install::ensure_update_backend;
use crate::{config, model_install::audio_bundle, storage, Management};
use ossia_backend::{AppError, ErrorCode, Result};

#[tauri::command]
pub(crate) async fn management_mobimml_piano_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::MobimmlPianoStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.models.mobimml_piano.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_mobimml_piano_set_enabled(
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
        if enabled && !state.models.mobimml_piano.status(&home)?.installed {
            state.models.mobimml_piano.install(home);
        }
        if !enabled {
            state.models.mobimml_piano.cancel();
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_mobimml_piano_cancel(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    state.models.mobimml_piano.cancel();
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_mobimml_piano_delete(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    let home = config(&state)?.home;
    state.models.mobimml_piano.delete(&home).await
}

#[tauri::command]
pub(crate) async fn management_mobimml_piano_reinstall(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    let home = config(&state)?.home;
    if !ossia_backend::audio_models::supported()
        || !ossia_backend::preferences::load(&home)?.mobimml_piano_enabled
    {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "Piano Transcription (ByteDance) is not enabled or supported",
        ));
    }
    state.models.mobimml_piano.install(home);
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_mobimml_piano_update(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_update_backend(&home)?;
        let status = state.models.mobimml_piano.status(&home)?;
        if !status.supported || !status.update_available || status.downloading {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Piano model update is unavailable",
            ));
        }
        state.models.mobimml_piano.install(home);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_beat_this_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::BeatThisStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.models.beat_this.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_beat_this_set_enabled(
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
        if enabled && !state.models.beat_this.status(&home)?.installed {
            state.models.beat_this.install(home);
        } else if !enabled {
            state.models.beat_this.cancel();
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_beat_this_delete(state: tauri::State<'_, Management>) -> Result<()> {
    let home = config(&state)?.home;
    state.models.beat_this.delete(&home).await
}

#[tauri::command]
pub(crate) async fn management_beat_this_update(state: tauri::State<'_, Management>) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let home = config(&state)?.home;
        ensure_update_backend(&home)?;
        let status = state.models.beat_this.status(&home)?;
        if !status.supported || !status.update_available || status.downloading {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "Beat This! update is unavailable",
            ));
        }
        state.models.beat_this.install(home);
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_beat_this_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.beat_this.cancel();
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_duet_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudioBundleStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.models.duet.status(&config(&state)?.home))
        .await
        .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_dettato_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudioBundleStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.models.dettato.status(&config(&state)?.home))
        .await
        .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_scnet_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudioBundleStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.models.scnet.status(&config(&state)?.home))
        .await
        .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_transkun_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudioBundleStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.models.transkun.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_basic_pitch_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudioBundleStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        state.models.basic_pitch.status(&config(&state)?.home)
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_rosvot_status(
    state: tauri::State<'_, Management>,
) -> Result<ossia_types::AudioBundleStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || state.models.rosvot.status(&config(&state)?.home))
        .await
        .map_err(storage)?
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
        ensure_update_backend(&home)?;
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
pub(crate) async fn management_duet_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    set_audio_bundle_enabled(&state, state.models.duet.clone(), enabled).await
}

#[tauri::command]
pub(crate) async fn management_duet_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.duet.delete(&config(&state)?.home).await
}

#[tauri::command]
pub(crate) async fn management_duet_update(state: tauri::State<'_, Management>) -> Result<()> {
    update_audio_bundle(config(&state)?.home, state.models.duet.clone()).await
}

#[tauri::command]
pub(crate) async fn management_duet_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.duet.cancel();
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_dettato_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    set_audio_bundle_enabled(&state, state.models.dettato.clone(), enabled).await
}

#[tauri::command]
pub(crate) async fn management_dettato_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.dettato.delete(&config(&state)?.home).await
}

#[tauri::command]
pub(crate) async fn management_dettato_update(state: tauri::State<'_, Management>) -> Result<()> {
    update_audio_bundle(config(&state)?.home, state.models.dettato.clone()).await
}

#[tauri::command]
pub(crate) async fn management_dettato_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.dettato.cancel();
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_scnet_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    set_audio_bundle_enabled(&state, state.models.scnet.clone(), enabled).await
}

#[tauri::command]
pub(crate) async fn management_scnet_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.scnet.delete(&config(&state)?.home).await
}

#[tauri::command]
pub(crate) async fn management_scnet_update(state: tauri::State<'_, Management>) -> Result<()> {
    update_audio_bundle(config(&state)?.home, state.models.scnet.clone()).await
}

#[tauri::command]
pub(crate) async fn management_scnet_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.scnet.cancel();
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_transkun_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    set_audio_bundle_enabled(&state, state.models.transkun.clone(), enabled).await
}

#[tauri::command]
pub(crate) async fn management_transkun_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.transkun.delete(&config(&state)?.home).await
}

#[tauri::command]
pub(crate) async fn management_transkun_update(state: tauri::State<'_, Management>) -> Result<()> {
    update_audio_bundle(config(&state)?.home, state.models.transkun.clone()).await
}

#[tauri::command]
pub(crate) async fn management_transkun_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.transkun.cancel();
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_basic_pitch_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    set_audio_bundle_enabled(&state, state.models.basic_pitch.clone(), enabled).await
}

#[tauri::command]
pub(crate) async fn management_basic_pitch_delete(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    state.models.basic_pitch.delete(&config(&state)?.home).await
}

#[tauri::command]
pub(crate) async fn management_basic_pitch_update(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    update_audio_bundle(config(&state)?.home, state.models.basic_pitch.clone()).await
}

#[tauri::command]
pub(crate) async fn management_basic_pitch_cancel(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    state.models.basic_pitch.cancel();
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_rosvot_set_enabled(
    state: tauri::State<'_, Management>,
    enabled: bool,
) -> Result<()> {
    set_audio_bundle_enabled(&state, state.models.rosvot.clone(), enabled).await
}

#[tauri::command]
pub(crate) async fn management_rosvot_delete(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.rosvot.delete(&config(&state)?.home).await
}

#[tauri::command]
pub(crate) async fn management_rosvot_update(state: tauri::State<'_, Management>) -> Result<()> {
    update_audio_bundle(config(&state)?.home, state.models.rosvot.clone()).await
}

#[tauri::command]
pub(crate) async fn management_rosvot_cancel(state: tauri::State<'_, Management>) -> Result<()> {
    state.models.rosvot.cancel();
    Ok(())
}
