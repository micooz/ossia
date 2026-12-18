//! Local backend discovery, startup, migration and coordinated desktop shutdown.

use crate::{storage, update, window, Management};
use ossia_backend::{
    ipc, normalize_outbound_error, path_text, server, AppError, ErrorCode, ManagementSnapshot,
    Result,
};
use serde_json::json;
use std::{
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::{Emitter, Manager};

const RUNNING: u8 = 0;
const STOPPING: u8 = 1;
const APPROVED: u8 = 2;
const UPDATING: u8 = 3;

pub(crate) struct QuitState {
    phase: AtomicU8,
}

impl QuitState {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            phase: AtomicU8::new(RUNNING),
        })
    }

    fn request(&self) -> bool {
        self.phase
            .compare_exchange(RUNNING, STOPPING, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    pub(crate) fn stopping(&self) -> bool {
        self.phase.load(Ordering::Acquire) != RUNNING
    }

    pub(crate) fn approve(&self) {
        self.phase.store(APPROVED, Ordering::Release);
    }

    pub(crate) fn approved(&self) -> bool {
        self.phase.load(Ordering::Acquire) >= APPROVED
    }

    pub(crate) fn approve_update(&self) {
        self.phase.store(UPDATING, Ordering::Release);
    }

    pub(crate) fn record_exit(&self) {
        let action = if self.phase.load(Ordering::Acquire) == UPDATING {
            "update"
        } else {
            "quit"
        };
        ossia_backend::diagnostics::event("info", "desktop.stop", json!({"action":action}));
        ossia_backend::diagnostics::flush();
    }
}

pub(crate) async fn snapshot(config: &server::Config) -> ManagementSnapshot {
    snapshot_from_discovery(config, ipc::connect(&config.home).await)
}

pub(crate) fn snapshot_from_discovery(
    config: &server::Config,
    discovery: Result<ipc::Discovery>,
) -> ManagementSnapshot {
    let (runtime, error) = match discovery {
        Ok(discovery) => (Some(discovery.runtime), None),
        // Discovery may not exist yet during startup, or after an intentional stop.
        Err(error) if error.code == ErrorCode::RuntimeUnavailable => (None, None),
        Err(mut error) => {
            normalize_outbound_error(&mut error);
            (None, Some(error))
        }
    };
    ManagementSnapshot {
        home: path_text(&config.home),
        engine_root: path_text(&config.engine_root),
        runtime,
        error,
    }
}

pub(crate) async fn stop_runtime(config: &server::Config) -> Result<()> {
    let discovery = ipc::connect(&config.home).await?;
    ipc::call(&discovery.endpoint, "stop", json!({})).await?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(current) = ipc::connect(&config.home).await {
            if current.runtime.instance_id != discovery.runtime.instance_id {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "another Ossia backend started during shutdown",
                ));
            }
        }
        if ossia_backend::model_paths::library_lock_available(&config.home)? {
            return Ok(());
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(AppError::new(
                ErrorCode::Conflict,
                "runtime did not stop within 20 seconds",
            ));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub(crate) async fn prepare_model_migration(config: &server::Config) -> Result<()> {
    prepare_model_migration_with_timeout(config, Duration::from_secs(30)).await
}

async fn prepare_model_migration_with_timeout(
    config: &server::Config,
    timeout: Duration,
) -> Result<()> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        match ossia_backend::model_paths::migrate_desktop(&config.home) {
            Ok(()) => return Ok(()),
            Err(error) if error.code == ErrorCode::LibraryBusy => {
                if let Ok(discovery) = ipc::connect(&config.home).await {
                    match ipc::call(&discovery.endpoint, "status", json!({})).await {
                        Ok(status) => {
                            let jobs = status
                                .get("jobs")
                                .and_then(|jobs| jobs.as_array())
                                .ok_or_else(|| {
                                    storage("Cannot inspect running jobs before model migration")
                                })?;
                            if jobs.is_empty() {
                                match ipc::call(&discovery.endpoint, "stop", json!({})).await {
                                    Ok(_) => {}
                                    Err(error) if error.code == ErrorCode::RuntimeUnavailable => {}
                                    Err(error) => return Err(error),
                                }
                            }
                        }
                        Err(error) if error.code == ErrorCode::RuntimeUnavailable => {}
                        Err(error) => return Err(error),
                    }
                }
                if tokio::time::Instant::now() >= deadline {
                    return Err(AppError::new(ErrorCode::LibraryBusy,
                        "Model migration is waiting for the existing Ossia backend to finish its work; retry after it stops"));
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Err(error) => return Err(error),
        }
    }
}

pub(crate) async fn restart_after_preferences_save(
    config: &server::Config,
    file_guard: std::fs::File,
    executable: &std::path::Path,
    parent_pid: u32,
) -> Result<ipc::Discovery> {
    // The backend migrates preferences at startup and needs this same file lock.
    drop(file_guard);
    match stop_runtime(config).await {
        Ok(()) => {}
        Err(error) if error.code == ErrorCode::RuntimeUnavailable => {}
        Err(error) => return Err(error),
    }
    server::ensure_runtime_owned(config, executable, parent_pid).await
}

pub(crate) fn start_runtime(
    app: tauri::AppHandle,
    config: Result<server::Config>,
    management: Management,
) {
    tauri::async_runtime::spawn(async move {
        let _guard = management.runtime_lock.lock().await;
        if management.quit.stopping() {
            return;
        }
        let Ok(config) = config else {
            return;
        };
        let executable = match std::env::current_exe() {
            Ok(executable) => executable,
            Err(error) => {
                eprintln!("ossia: cannot resolve executable: {error}");
                return;
            }
        };
        match server::ensure_runtime_owned(&config, &executable, std::process::id()).await {
            Ok(discovery) => {
                let _ = app.emit_to(
                    window::LABEL,
                    "runtime-started",
                    snapshot_from_discovery(&config, Ok(discovery)),
                );
            }
            Err(error) => {
                eprintln!("ossia: cannot start local backend: {error}");
                let _ = app.emit("runtime-start-failed", error);
            }
        }
    });
}

/// Stop the backend before allowing the desktop process to exit.
pub(crate) fn request_quit(app: &tauri::AppHandle) {
    let state = app.state::<Management>();
    if !state.quit.request() {
        return;
    }
    let management = state.inner().clone();
    let config = state.config.clone();
    let runtime_lock = state.runtime_lock.clone();
    let quit = state.quit.clone();
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let _guard = runtime_lock.lock().await;
        if let Ok(config) = config {
            match tokio::time::timeout(Duration::from_secs(20), stop_runtime(&config)).await {
                Ok(Ok(())) => {}
                Ok(Err(error)) if error.code == ErrorCode::RuntimeUnavailable => {}
                Ok(Err(error)) => {
                    ossia_backend::diagnostics::event(
                        "warn",
                        "backend.stop_failed",
                        json!({"errorCode":error.code}),
                    );
                    eprintln!("ossia: cannot stop local backend: {error}")
                }
                Err(_) => {
                    ossia_backend::diagnostics::event(
                        "warn",
                        "backend.stop_failed",
                        json!({"errorCode":"timeout"}),
                    );
                    eprintln!("ossia: local backend did not stop within 20 seconds")
                }
            }
        }
        update::runtime::finish_update_on_quit(&management);
        quit.approve();
        handle.exit(0);
    });
}

#[cfg(test)]
#[path = "../tests/runtime.rs"]
mod tests;
