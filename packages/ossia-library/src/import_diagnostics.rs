use ossia_types::{
    AppError, ContentHash, ErrorCode, ImportReport, ImportStatus, MusicXmlConverter,
    RenderManifest, Severity,
};

/// Add notation losses observed while rendering experimental imports.
pub fn add_recognition_render_diagnostics(
    report: &mut ImportReport,
    render: &RenderManifest,
) -> Result<(), AppError> {
    let copisteria = report.model_service.as_deref() == Some("copisteria");
    let musicxml = report.musicxml_converter == Some(MusicXmlConverter::Ossia);
    if !copisteria && !musicxml {
        return Ok(());
    }
    let mut changed = false;
    for diagnostic in &render.diagnostics {
        let message = diagnostic.message.to_ascii_lowercase();
        let relevant = (copisteria
            && (message.contains("discarding event")
                || message.contains("unattached ")
                || message.contains("programming error")))
            || (musicxml && message.contains("slur"));
        if diagnostic.severity == Severity::Info || !relevant {
            continue;
        }
        if !report.diagnostics.contains(diagnostic) {
            report.diagnostics.push(diagnostic.clone());
        }
        if !report.losses.contains(&diagnostic.message) {
            report.losses.push(diagnostic.message.clone());
            changed = true;
        }
    }
    if changed && report.status != ImportStatus::Refused {
        report.losses.sort();
        report.losses.dedup();
        let payload = serde_json::to_vec(&(
            &report.input_hash,
            &report.engine_build_id,
            &report.model_service,
            &report.midi_notation,
            &report.musicxml_converter,
            &report.source_hash,
            &report.losses,
        ))
        .map_err(|error| AppError::new(ErrorCode::StorageError, error.to_string()))?;
        report.status = ImportStatus::NeedsConfirmation;
        report.confirmation = Some(ContentHash::of(&payload));
        report.confirmed = false;
    }
    Ok(())
}
