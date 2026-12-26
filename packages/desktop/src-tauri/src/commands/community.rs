use crate::{community::Community, config, storage, Management};
use ossia_backend::Result;
use ossia_types::UpdateSource;
use serde_json::Value;

async fn run<T: Send + 'static>(
    state: &Management,
    source: UpdateSource,
    task: impl FnOnce(Community) -> std::io::Result<T> + Send + 'static,
) -> Result<T> {
    let service = Community::new(&config(state)?.home, source);
    tauri::async_runtime::spawn_blocking(move || task(service))
        .await
        .map_err(storage)?
        .map_err(storage)
}

#[tauri::command]
pub(crate) async fn get_community_channels(
    state: tauri::State<'_, Management>,
    source: UpdateSource,
) -> Result<Vec<Value>> {
    run(&state, source, |service| service.channels(false)).await
}

#[tauri::command]
pub(crate) async fn refresh_community_channels(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, Management>,
    source: UpdateSource,
) -> Result<Option<Vec<Value>>> {
    // Some WebViews keep reporting a visible document when hidden in the tray.
    if !window.is_visible().map_err(storage)? || window.is_minimized().map_err(storage)? {
        return Ok(None);
    }
    run(&state, source, |service| service.channels(true))
        .await
        .map(Some)
}

#[tauri::command]
pub(crate) async fn get_community_qrcode(
    state: tauri::State<'_, Management>,
    source: UpdateSource,
    id: String,
) -> Result<String> {
    run(&state, source, move |service| service.qrcode(&id)).await
}
