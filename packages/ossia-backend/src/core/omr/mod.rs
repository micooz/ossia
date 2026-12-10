mod client;
pub(super) mod config;
mod copisteria;
mod homr;
mod local;
pub(super) use super::model_services as services;

#[cfg(test)]
pub(crate) use services::{fingerprint, list, select};

use crate::Result;
use ossia_engine::RunContext;
use ossia_types::{ContentHash, Diagnostic, OmrSourceFormat};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) fn transcribe(
    home: &Path,
    format: OmrSourceFormat,
    input: &[u8],
    context: &RunContext,
) -> Result<(Vec<u8>, Vec<Diagnostic>)> {
    let service = context
        .model_service
        .as_deref()
        .ok_or_else(|| crate::invalid("model service was not selected"))?;
    if service == "audiveris" {
        return local::transcribe(home, format, input, context);
    }
    if service == "copisteria" {
        return copisteria::transcribe(home, format, input, context);
    }
    if service == "homr" {
        return homr::transcribe(home, format, input, context);
    }
    let preferences = crate::preferences::load(home)?;
    if services::fingerprint_preferences(&preferences, service)? != context.model_service_config {
        return Err(crate::AppError::new(
            crate::ErrorCode::OmrConfigurationInvalid,
            "Selected model service configuration changed; submit the operation again",
        ));
    }
    let selected = match preferences.ossia_omr_provider {
        ossia_types::OssiaOmrProvider::Ossia => "ossia",
        ossia_types::OssiaOmrProvider::Custom => "custom",
    };
    if service != selected {
        return Err(crate::AppError::new(
            crate::ErrorCode::OmrConfigurationInvalid,
            "Selected model service is no longer configured",
        ));
    }
    let config = config::OssiaOmrConfig::from_preferences(&preferences)?;
    client::OssiaOmrClient::new(config)?.transcribe(format, input, context)
}

pub(crate) fn retain_musicxml(
    home: &Path,
    input: &[u8],
    musicxml: &[u8],
    service: &str,
) -> std::io::Result<PathBuf> {
    let path = home.join("imports").join("omr").join(format!(
        "{}-{}-{}.musicxml",
        ContentHash::of(input),
        service,
        ContentHash::of(musicxml)
    ));
    fs::create_dir_all(path.parent().expect("OMR import directory"))?;
    fs::write(&path, musicxml)?;
    Ok(path)
}

#[cfg(test)]
#[path = "../../../tests/core/omr.rs"]
mod tests;
