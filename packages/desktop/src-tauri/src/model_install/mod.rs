pub(crate) mod audiveris_install;
pub(crate) mod audiveris_languages;
pub(crate) mod beat_this_install;
pub(crate) mod copisteria_install;
pub(crate) mod mobimml_piano_install;
pub(crate) mod muscriptor_install;
pub(crate) mod realesrgan_install;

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
