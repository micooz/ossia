use crate::{config, sounds, storage, Management};
use ossia_backend::Result;

#[tauri::command]
pub(crate) async fn management_sounds(
    state: tauri::State<'_, Management>,
) -> Result<Vec<ossia_types::SoundStatus>> {
    let config = config(&state)?;
    let manager = state.sounds.clone();
    tauri::async_runtime::spawn_blocking(move || manager.list(&config))
        .await
        .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_sound_change(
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
pub(crate) async fn management_sound_preview(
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
