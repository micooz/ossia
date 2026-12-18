//! Claim a verified package and arrange the platform-specific restart.

use super::*;
use crate::update::install::{self, Installation};
use std::future::Future;

#[derive(Debug)]
pub enum InstallOutcome {
    NotStarted(UpdateSnapshot),
    Failed(UpdateSnapshot),
    Exit(UpdateSnapshot),
}

impl UpdateService {
    /// Install only the verified package for the version shown in the dialog.
    pub async fn install(
        &self,
        confirmed_version: &str,
        home: &Path,
        stop_backend: impl Future<Output = Result<()>>,
    ) -> InstallOutcome {
        self.install_with(confirmed_version, home, stop_backend, |staged| {
            let installation = install::prepare()?;
            installation.apply(staged, true)?;
            Ok(installation)
        })
        .await
    }

    async fn install_with(
        &self,
        confirmed_version: &str,
        home: &Path,
        stop_backend: impl Future<Output = Result<()>>,
        apply: impl FnOnce(&Path) -> Result<Installation> + Send + 'static,
    ) -> InstallOutcome {
        let staged = match self.begin_install(confirmed_version) {
            Ok(staged) => staged,
            Err(outcome) => return *outcome,
        };
        // Claim the confirmed package before interrupting running jobs.
        if let Err(error) = stop_backend.await {
            return self.settle_install(home, Ok(Err(error)));
        }
        let outcome = tokio::task::spawn_blocking(move || apply(&staged)).await;
        self.settle_install(home, outcome)
    }

    fn begin_install(
        &self,
        confirmed_version: &str,
    ) -> std::result::Result<PathBuf, Box<InstallOutcome>> {
        if !self.is_updatable() {
            let failed = self.fail(&Error::other("this build cannot install updates"));
            self.set(failed.clone());
            return Err(Box::new(InstallOutcome::Failed(failed)));
        }
        // A check may have announced a new version while we waited for the
        // runtime lock, even if the old package is still on disk.
        let mut snapshot = self.snapshot.lock().unwrap();
        if snapshot.state != UpdateState::Ready
            || snapshot.error.is_some()
            || snapshot.latest.as_deref() != Some(confirmed_version)
        {
            drop(snapshot);
            return Err(Box::new(InstallOutcome::NotStarted(self.snapshot())));
        }
        let staged = self.staged.lock().unwrap().clone();
        let Some(staged) = staged.filter(|package| package.version == confirmed_version) else {
            drop(snapshot);
            let failed = self.fail(&Error::other("no matching downloaded update to install"));
            self.set(failed.clone());
            return Err(Box::new(InstallOutcome::Failed(failed)));
        };
        self.installing.store(true, Ordering::SeqCst);
        snapshot.state = UpdateState::Installing;
        drop(snapshot);
        self.notify();
        Ok(staged.path)
    }

    fn settle_install(
        &self,
        home: &Path,
        outcome: std::result::Result<Result<Installation>, tokio::task::JoinError>,
    ) -> InstallOutcome {
        let result = match outcome {
            Ok(Ok(installation)) => {
                // NSIS owns the file after spawn. Only macOS has already replaced the app.
                if matches!(installation, Installation::Windows) {
                    self.staged.lock().unwrap().take();
                    ossia_backend::diagnostics::event(
                        "info",
                        "update.installer_started",
                        serde_json::json!({"phase":"install"}),
                    );
                } else {
                    self.discard_staged();
                    ossia_backend::diagnostics::event(
                        "info",
                        "update.installed",
                        serde_json::json!({"phase":"install"}),
                    );
                }
                match installation.relaunch(home) {
                    Ok(()) => InstallOutcome::Exit(self.snapshot()),
                    Err(error) => {
                        let failed = UpdateSnapshot {
                            state: UpdateState::RestartRequired,
                            latest: None,
                            error: Some(format!("the update is installed but could not be started ({error}). Quit and start Ossia again")),
                            ..self.base_snapshot()
                        };
                        self.set(failed.clone());
                        InstallOutcome::Failed(failed)
                    }
                }
            }
            failed => {
                let error = match failed {
                    Ok(Err(error)) => error,
                    Err(error) => Error::other(format!("install: {error}")),
                    Ok(Ok(_)) => unreachable!(),
                };
                let failed = self.fail(&error);
                self.set(failed.clone());
                InstallOutcome::Failed(failed)
            }
        };
        self.clear_installing();
        result
    }
}

#[cfg(test)]
#[path = "../../../tests/update/service/install.rs"]
mod tests;
