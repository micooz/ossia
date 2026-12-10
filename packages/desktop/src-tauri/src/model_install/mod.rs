pub(crate) mod audiveris_install;
pub(crate) mod audiveris_languages;
pub(crate) mod beat_this_install;
pub(crate) mod copisteria_install;
pub(crate) mod duet_install;
pub(crate) mod homr_install;
mod homr_provision;
pub(crate) mod mobimml_piano_install;
pub(crate) mod muscriptor_install;
pub(crate) mod realesrgan_install;

fn install_cancelled(tool: &'static str, model: Option<serde_json::Value>) {
    ossia_backend::diagnostics::event(
        "info",
        "model.install_cancelled",
        serde_json::json!({"tool":tool,"model":model}),
    );
}

fn model_deleted(tool: &'static str, model: Option<serde_json::Value>) {
    ossia_backend::diagnostics::event(
        "info",
        "model.deleted",
        serde_json::json!({"tool":tool,"model":model}),
    );
}

fn install_started(tool: &'static str, model: Option<serde_json::Value>) {
    ossia_backend::diagnostics::event(
        "info",
        "model.install_started",
        serde_json::json!({"tool":tool,"model":model}),
    );
}

fn install_finished(
    tool: &'static str,
    model: Option<serde_json::Value>,
    started: std::time::Instant,
    result: &ossia_backend::Result<()>,
    cancelled: bool,
) {
    ossia_backend::diagnostics::event(
        if result.is_ok() || cancelled {
            "info"
        } else {
            "warn"
        },
        "model.install_finished",
        serde_json::json!({"tool":tool,"model":model,"success":result.is_ok(),"state":if cancelled {"cancelled"} else if result.is_ok() {"done"} else {"error"},"errorCode":result.as_ref().err().map(|error| error.code),"durationMs":started.elapsed().as_millis() as u64}),
    );
}

async fn publish_lease(
    home: &std::path::Path,
    model: &str,
    cancelled: &mut tokio::sync::watch::Receiver<bool>,
) -> ossia_backend::Result<std::fs::File> {
    let name = format!("install-{model}");
    loop {
        if *cancelled.borrow() {
            return Err(ossia_backend::AppError::new(
                ossia_backend::ErrorCode::RuntimeUnavailable,
                "Download cancelled",
            ));
        }
        if let Some(lease) =
            ossia_backend::model_lease::try_exclusive(home, &name).map_err(|e| {
                ossia_backend::AppError::new(ossia_backend::ErrorCode::StorageError, e.to_string())
            })?
        {
            return Ok(lease);
        }
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => {},
            _ = cancelled.changed() => return Err(ossia_backend::AppError::new(ossia_backend::ErrorCode::RuntimeUnavailable, "Download cancelled")),
        }
    }
}
