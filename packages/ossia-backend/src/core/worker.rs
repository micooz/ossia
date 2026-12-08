use crate::{AppError, ErrorCode, Result};
use ossia_engine::RunContext;
use ossia_process::ProcessTree;
use std::{fs, path::Path, process::ExitStatus, time::Duration};

pub(super) fn wait_audio(
    child: &mut ProcessTree,
    log: &Path,
    model: &str,
    context: &RunContext,
) -> Result<ExitStatus> {
    loop {
        if let Err(error) = context.check() {
            child.terminate();
            return Err(error);
        }
        if fs::metadata(log).is_ok_and(|m| m.len() > 1024 * 1024) {
            child.terminate();
            return Err(AppError::new(
                ErrorCode::CompileFailed,
                format!("{model} worker log exceeded its limit"),
            ));
        }
        let status = child.try_wait().map_err(|error| {
            child.terminate();
            crate::storage(error)
        })?;
        if let Some(status) = status {
            child.terminate();
            context.check()?;
            return Ok(status);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
#[path = "../../tests/core/worker.rs"]
mod tests;
