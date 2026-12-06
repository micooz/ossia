//! Audiveris execution and MusicXML output validation.

pub mod process;
pub mod xml;

use crate::Result;
use ossia_types::Diagnostic;
use std::path::Path;

/// Run Audiveris and validate its single MusicXML result.
pub fn transcribe(
    job_dir: &Path,
    input: &Path,
    config: &process::ProcessConfig,
    check: &dyn Fn() -> Result<()>,
    on_validating: &dyn Fn(),
) -> Result<(xml::ValidatedOutput, Vec<Diagnostic>)> {
    let diagnostics = process::run(job_dir, input, config, check)?;
    on_validating();
    match xml::collect(&job_dir.join("out")) {
        Ok(output) => Ok((output, diagnostics)),
        Err(mut error) => {
            let detail = error.detail.get_or_insert_with(|| serde_json::json!({}));
            if let Some(fields) = detail.as_object_mut() {
                fields.insert("diagnostics".into(), serde_json::json!(diagnostics));
            }
            Err(error)
        }
    }
}
