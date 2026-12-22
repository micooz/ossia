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
    tauri::async_runtime::spawn_blocking(move || open_in_file_manager(&home))
        .await
        .map_err(storage)?
}

#[cfg(windows)]
fn open_in_file_manager(directory: &std::path::Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{
        Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    };

    if !directory.metadata().map_err(storage)?.is_dir() {
        return Err(storage("expected a directory"));
    }
    let path: Vec<u16> = dunce::simplified(directory)
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    // Explorer can exit with a nonzero status after successfully opening a folder.
    let mut request = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpVerb: windows_sys::core::w!("open"),
        lpFile: path.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: Both strings are null-terminated and live through the synchronous call.
    if unsafe { ShellExecuteExW(&mut request) } == 0 {
        return Err(storage(std::io::Error::last_os_error()));
    }
    Ok(())
}

#[cfg(not(windows))]
fn open_in_file_manager(directory: &std::path::Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("/usr/bin/open");
    #[cfg(not(target_os = "macos"))]
    let mut command = std::process::Command::new("xdg-open");
    let status = command.arg(directory).status().map_err(storage)?;
    if !status.success() {
        return Err(storage("file manager could not open the data directory"));
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn management_doctor(state: tauri::State<'_, Management>) -> Result<DoctorReport> {
    server::doctor(&config(&state)?).await
}

#[cfg(all(test, windows))]
#[path = "../../tests/commands/service.rs"]
mod tests;
