use super::*;
use std::time::Duration;

impl Runtime {
    pub fn storage_status(&self) -> Result<StorageStatus> {
        let limit = crate::preferences::load(self.library.home())?.storage_cache_limit;
        let mut status = self.library.storage_status(limit)?;
        let state = self.state();
        status.idle = state.pending.is_empty() && state.running.is_empty();
        Ok(status)
    }

    /// Run a policy cleanup. The backend must be idle so cache files cannot race a compilation.
    pub fn storage_cleanup(&self) -> Result<StorageCleanupReport> {
        self.available()?;
        let state = self.state();
        if !state.pending.is_empty() || !state.running.is_empty() {
            return Err(AppError::new(
                ErrorCode::Conflict,
                "storage cleanup requires an idle runtime",
            ));
        }
        if self.maintenance.swap(true, Ordering::AcqRel) {
            return Err(AppError::new(
                ErrorCode::Conflict,
                "storage cleanup is already running",
            ));
        }
        drop(state);
        *self
            .last_maintenance
            .lock()
            .expect("maintenance clock poisoned") = Instant::now();
        let result = (|| {
            let limit = crate::preferences::load(self.library.home())?.storage_cache_limit;
            self.library.storage_cleanup(limit)
        })();
        self.maintenance.store(false, Ordering::Release);
        self.changed.notify_one();
        result
    }

    pub(crate) fn maybe_cleanup_storage(self: &Arc<Self>) {
        if self.stopping.load(Ordering::Acquire)
            || self.maintenance.load(Ordering::Acquire)
            || !self.automatic_cleanup_enabled()
            || self
                .last_maintenance
                .lock()
                .expect("maintenance clock poisoned")
                .elapsed()
                < Duration::from_secs(60 * 60)
        {
            return;
        }
        let busy = {
            let state = self.state();
            !state.pending.is_empty() || !state.running.is_empty()
        };
        if busy {
            return;
        }
        let runtime = self.clone();
        tokio::spawn(async move {
            if !runtime.automatic_cleanup_enabled() {
                return;
            }
            let worker = runtime.clone();
            let result = tokio::task::spawn_blocking(move || worker.storage_cleanup()).await;
            if let Ok(Err(error)) = result {
                if error.code != ErrorCode::Conflict {
                    runtime.emit("storage-error", None, None, json!({"error":error}));
                }
            }
        });
    }

    pub async fn maintain_storage(self: Arc<Self>) {
        // Let initial requests and starter imports run before scanning the library.
        let mut delay = Duration::from_secs(30);
        loop {
            tokio::select! {
                _ = self.stop_maintenance.notified() => break,
                _ = tokio::time::sleep(delay) => {}
            }
            if self.stopping.load(Ordering::Acquire) {
                break;
            }
            delay = Duration::from_secs(6 * 60 * 60);
            if !self.automatic_cleanup_enabled() {
                continue;
            }
            let runtime = self.clone();
            match tokio::task::spawn_blocking(move || runtime.storage_cleanup()).await {
                Ok(Ok(_)) => {}
                Ok(Err(error)) if error.code == ErrorCode::Conflict => {
                    delay = Duration::from_secs(5 * 60);
                }
                Ok(Err(error)) => {
                    self.emit("storage-error", None, None, json!({"error":error}));
                }
                Err(error) => {
                    self.emit("storage-error", None, None, json!({"error":storage(error)}));
                }
            }
        }
    }

    fn automatic_cleanup_enabled(&self) -> bool {
        crate::preferences::load(self.library.home())
            .is_ok_and(|preferences| preferences.storage_auto_cleanup)
    }
}
