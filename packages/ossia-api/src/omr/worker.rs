use super::{process, queue::Queue, CancelSignal};
use ossia_models::audiveris;
use ossia_types::{AppError, Diagnostic, ErrorCode, JobId, JobState};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

pub(crate) fn spawn(
    queue: Queue,
    process: process::ProcessConfig,
    cancels: Arc<Mutex<HashMap<JobId, CancelSignal>>>,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        while !stop.load(Ordering::Acquire) {
            let record = match queue.claim_next() {
                Ok(Some(record)) => record,
                Ok(None) => {
                    thread::sleep(Duration::from_millis(200));
                    continue;
                }
                Err(error) => {
                    crate::diagnostic(
                        "omr.queue_failed",
                        serde_json::json!({"success":false,"phase":"claim","errorCode":error.code}),
                    );
                    println!("ossia-api OMR queue error: {}", error.message);
                    thread::sleep(Duration::from_secs(1));
                    continue;
                }
            };
            let started = std::time::Instant::now();
            crate::diagnostic("omr.started", serde_json::json!({"jobId":record.job_id}));
            let cancel = Arc::new(AtomicBool::new(false));
            cancels
                .lock()
                .expect("OMR cancellation map poisoned")
                .insert(record.job_id, cancel.clone());
            if queue
                .get(record.job_id)
                .is_ok_and(|job| job.state != JobState::Running || job.phase == "cancelling")
            {
                cancel.store(true, Ordering::Release);
            }
            let result = audiveris::transcribe(
                &queue.job_dir(record.job_id),
                &queue.input_path(&record),
                &process,
                &|| {
                    if cancel.load(Ordering::Acquire) {
                        Err(AppError::new(ErrorCode::Cancelled, "OMR job cancelled"))
                    } else {
                        Ok(())
                    }
                },
                &|| {
                    let _ = queue.set_phase(record.job_id, "validating");
                },
            );
            crate::diagnostic(
                "omr.finished",
                serde_json::json!({"jobId":record.job_id,"success":result.is_ok(),"errorCode":result.as_ref().err().map(|error| error.code),"durationMs":started.elapsed().as_millis() as u64}),
            );
            if stop.load(Ordering::Acquire) {
                break;
            }
            match result {
                Ok((output, diagnostics)) => {
                    if let Err(error) = queue.finish(
                        record.job_id,
                        JobState::Done,
                        "finished",
                        Some(output.output_hash),
                        &diagnostics,
                        None,
                    ) {
                        crate::diagnostic(
                            "omr.queue_failed",
                            serde_json::json!({"success":false,"phase":"finish","jobId":record.job_id,"errorCode":error.code}),
                        );
                        println!("ossia-api OMR queue error: {}", error.message);
                    }
                }
                Err(error) if error.code == ErrorCode::Cancelled => {
                    let _ = queue.finish(
                        record.job_id,
                        JobState::Cancelled,
                        "cancelled",
                        None,
                        &[],
                        None,
                    );
                }
                Err(error) => {
                    let diagnostics = error_diagnostics(&error);
                    if let Err(error) = queue.finish(
                        record.job_id,
                        JobState::Error,
                        "finished",
                        None,
                        &diagnostics,
                        Some(&error),
                    ) {
                        crate::diagnostic(
                            "omr.queue_failed",
                            serde_json::json!({"success":false,"phase":"finish","jobId":record.job_id,"errorCode":error.code}),
                        );
                        println!("ossia-api OMR queue error: {}", error.message);
                    }
                }
            }
            cancels
                .lock()
                .expect("OMR cancellation map poisoned")
                .remove(&record.job_id);
            if let Err(error) = queue.prune_terminal() {
                crate::diagnostic(
                    "omr.queue_failed",
                    serde_json::json!({"success":false,"phase":"cleanup","errorCode":error.code}),
                );
                println!("ossia-api OMR cleanup error: {}", error.message);
            }
        }
    })
}

fn error_diagnostics(error: &AppError) -> Vec<Diagnostic> {
    error
        .detail
        .as_ref()
        .and_then(|detail| detail.get("diagnostics"))
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

#[cfg(all(test, unix))]
#[path = "../../tests/omr/worker.rs"]
mod tests;
