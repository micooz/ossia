use crate::{
    config,
    runtime::{snapshot, snapshot_from_discovery, stop_runtime},
    storage, Management,
};
use ossia_backend::{server, AppError, DoctorReport, ErrorCode, ManagementSnapshot, Result};

#[tauri::command]
pub(crate) async fn management_status(
    state: tauri::State<'_, Management>,
) -> Result<ManagementSnapshot> {
    Ok(snapshot(&config(&state)?).await)
}

#[tauri::command]
pub(crate) async fn management_start(
    state: tauri::State<'_, Management>,
) -> Result<ManagementSnapshot> {
    let config = config(&state)?;
    let _guard = state.runtime_lock.lock().await;
    if state.quit.stopping() {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "application is stopping",
        ));
    }
    let executable = std::env::current_exe().map_err(storage)?;
    let discovery = server::ensure_runtime_owned(&config, &executable, std::process::id()).await?;
    Ok(snapshot_from_discovery(&config, Ok(discovery)))
}

#[tauri::command]
pub(crate) async fn management_stop(state: tauri::State<'_, Management>) -> Result<()> {
    let config = config(&state)?;
    let _guard = state.runtime_lock.lock().await;
    stop_runtime(&config).await
}

#[tauri::command]
pub(crate) async fn management_open_data_directory(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    open_directory(config(&state)?.home).await
}

#[tauri::command]
pub(crate) async fn management_open_log_directory(
    state: tauri::State<'_, Management>,
) -> Result<()> {
    let home = config(&state)?.home;
    let directory = ossia_backend::diagnostics::ensure_directory(&home).map_err(storage)?;
    open_directory(directory).await
}

async fn open_directory(home: std::path::PathBuf) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        let mut command = std::process::Command::new("/usr/bin/open");
        #[cfg(target_os = "windows")]
        let mut command = std::process::Command::new("explorer.exe");
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let mut command = std::process::Command::new("xdg-open");
        let status = command.arg(home).status().map_err(storage)?;
        if !status.success() {
            return Err(storage("file manager could not open the data directory"));
        }
        Ok(())
    })
    .await
    .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_doctor(state: tauri::State<'_, Management>) -> Result<DoctorReport> {
    server::doctor(&config(&state)?).await
}
