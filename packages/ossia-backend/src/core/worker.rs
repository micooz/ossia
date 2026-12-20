use crate::{AppError, ErrorCode, Result};
use ossia_engine::RunContext;
use ossia_process::ProcessTree;
use std::{fs, path::Path, process::ExitStatus, time::Duration};

pub(super) fn wait_audio(
    child: &mut ProcessTree,
    log: &Path,
    progress_file: &Path,
    model: &str,
    context: &RunContext,
) -> Result<ExitStatus> {
    wait_audio_with_phase(
        child,
        log,
        progress_file,
        model,
        "transcribing-audio",
        context,
    )
}

pub(crate) fn wait_audio_with_phase(
    child: &mut ProcessTree,
    log: &Path,
    progress_file: &Path,
    model: &str,
    phase: &str,
    context: &RunContext,
) -> Result<ExitStatus> {
    let started = std::time::Instant::now();
    crate::diagnostics::event(
        "info",
        "model.worker_started",
        serde_json::json!({"tool":model}),
    );
    let mut last_progress: Option<(u32, u32)> = None;
    let result = (|| loop {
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
        // A read can overlap the worker's write; incomplete snapshots are retried.
        if fs::metadata(progress_file).is_ok_and(|m| m.len() <= 256) {
            if let Ok(bytes) = fs::read(progress_file) {
                if let Ok(progress) =
                    serde_json::from_slice::<ossia_models::audio_progress::AudioProgress>(&bytes)
                {
                    let valid = progress.total > 0
                        && progress.completed <= progress.total
                        && last_progress.is_none_or(|(done, total)| {
                            progress.total == total && progress.completed >= done
                        });
                    if valid && last_progress != Some((progress.completed, progress.total)) {
                        context.report_progress(
                            phase,
                            Some((progress.completed, progress.total)),
                        );
                        if context.progress().is_some_and(|p| {
                            p.completed == Some(progress.completed)
                                && p.total == Some(progress.total)
                        }) {
                            last_progress = Some((progress.completed, progress.total));
                        }
                    }
                }
            }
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
    })();
    crate::diagnostics::event(
        if result.as_ref().is_ok_and(ExitStatus::success) {
            "info"
        } else {
            "warn"
        },
        "model.worker_finished",
        serde_json::json!({"tool":model,"success":result.as_ref().is_ok_and(ExitStatus::success),"exitCode":result.as_ref().ok().and_then(ExitStatus::code),"errorCode":result.as_ref().err().map(|error| error.code),"durationMs":started.elapsed().as_millis() as u64}),
    );
    result
}

#[cfg(test)]
#[path = "../../tests/core/worker.rs"]
mod tests;
