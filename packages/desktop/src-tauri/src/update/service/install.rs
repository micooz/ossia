//! Installing a verified download and handing it back to the caller.

use super::*;
use crate::update::install::{self, Installation};
use std::future::Future;

#[derive(Debug)]
pub enum InstallOutcome {
    NotStarted(UpdateSnapshot),
    Failed(UpdateSnapshot),
    Completed(UpdateSnapshot, Installation),
}

impl UpdateService {
    /// Install only the verified package for the version shown in the dialog.
    pub async fn install(
        &self,
        confirmed_version: &str,
        stop_backend: impl Future<Output = Result<()>>,
    ) -> InstallOutcome {
        self.install_with(confirmed_version, stop_backend, |staged| {
            let installation = install::prepare()?;
            installation.apply(staged, true)?;
            Ok(installation)
        })
        .await
    }

    async fn install_with(
        &self,
        confirmed_version: &str,
        stop_backend: impl Future<Output = Result<()>>,
        apply: impl FnOnce(&Path) -> Result<Installation> + Send + 'static,
    ) -> InstallOutcome {
        let staged = match self.begin_install(confirmed_version) {
            Ok(staged) => staged,
            Err(outcome) => return *outcome,
        };
        // Claim the confirmed package before interrupting running jobs.
        if let Err(error) = stop_backend.await {
            return self.settle_install(Ok(Err(error)));
        }
        let outcome = tokio::task::spawn_blocking(move || apply(&staged)).await;
        self.settle_install(outcome)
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
        if !self.begin_with(true) {
            return Err(Box::new(InstallOutcome::NotStarted(self.snapshot())));
        }
        // The staged package can change while waiting for the runtime lock.
        let staged = self.staged.lock().unwrap().clone();
        let Some(staged) = staged else {
            self.clear_installing();
            let failed = self.fail(&Error::other("no downloaded update to install"));
            self.set(failed.clone());
            return Err(Box::new(InstallOutcome::Failed(failed)));
        };
        if staged.version != confirmed_version {
            self.clear_installing();
            self.set(UpdateSnapshot {
                state: UpdateState::Ready,
                latest: Some(staged.version),
                ..self.base_snapshot()
            });
            return Err(Box::new(InstallOutcome::NotStarted(self.snapshot())));
        }
        self.set(UpdateSnapshot {
            state: UpdateState::Installing,
            error: None,
            ..self.base_snapshot()
        });
        Ok(staged.path)
    }

    fn settle_install(
        &self,
        outcome: std::result::Result<Result<Installation>, tokio::task::JoinError>,
    ) -> InstallOutcome {
        self.clear_installing();
        match outcome {
            Ok(Ok(installation)) => {
                ossia_backend::diagnostics::event(
                    "info",
                    "update.installed",
                    serde_json::json!({"phase":"install"}),
                );
                if !cfg!(target_os = "windows") {
                    if let Some(dir) = self
                        .staged()
                        .and_then(|path| path.parent().map(Path::to_path_buf))
                    {
                        let _ = std::fs::remove_dir_all(dir);
                    }
                }
                *self.staged.lock().unwrap() = None;
                self.set(UpdateSnapshot {
                    state: UpdateState::Installing,
                    error: None,
                    ..self.base_snapshot()
                });
                InstallOutcome::Completed(self.snapshot(), installation)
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
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/update/service/install.rs"]
mod tests;
