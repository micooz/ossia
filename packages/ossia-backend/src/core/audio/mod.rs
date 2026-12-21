//! Audio transcription routing; each provider owns its execution and artifacts.
mod local;
mod muscriptor;

use crate::{invalid, Result};
use ossia_engine::RunContext;
use ossia_types::{AudioTranscriptionModel, ContentHash, InputFormat};
use std::path::{Path, PathBuf};

pub(super) struct Transcription {
    pub bytes: Vec<u8>,
    pub format: InputFormat,
    pub retained: PathBuf,
    pub original: PathBuf,
    pub model: AudioTranscriptionModel,
}

pub(super) fn confirmed_local(
    home: &Path,
    input: &[u8],
    confirmation: &ContentHash,
) -> Option<&'static str> {
    local::confirmed(home, input, confirmation)
}

pub(super) fn confirmed_variant(
    home: &Path,
    input: &[u8],
    confirmation: &ContentHash,
    options: Option<&ossia_types::AudioOptions>,
) -> Option<ossia_types::MuscriptorVariant> {
    muscriptor::confirmed_variant(home, input, confirmation, options)
}

pub(super) fn transcribe(
    home: &Path,
    input: &[u8],
    format: InputFormat,
    confirmation: Option<&ContentHash>,
    context: &RunContext,
) -> Result<Transcription> {
    match context.model_service.as_deref() {
        Some(service @ ("mobimml-piano" | "dettato" | "transkun" | "basic-pitch" | "rosvot"))
            if format == InputFormat::Wav =>
        {
            let _lease = crate::model_lease::shared(home, service).map_err(crate::storage)?;
            let model = match service {
                "dettato" => local::Model::Dettato(crate::dettato::active(home)),
                "transkun" => local::Model::Transkun(crate::transkun::active(home)),
                "basic-pitch" => local::Model::BasicPitch(crate::basic_pitch::active(home)),
                "rosvot" => local::Model::Rosvot(crate::rosvot::active(home)),
                _ => local::Model::Piano(crate::mobimml_piano::active(home)),
            };
            let (bytes, retained, original, model) =
                local::transcribe(home, model, input, confirmation, context)?;
            Ok(Transcription {
                bytes,
                format: InputFormat::Midi,
                retained,
                original,
                model: model.metadata(),
            })
        }
        Some(service)
            if super::model_services::muscriptor_variant(service).is_some()
                && format == InputFormat::Wav =>
        {
            let (bytes, retained, original, variant, model) =
                muscriptor::transcribe(home, input, confirmation, context)?;
            Ok(Transcription {
                bytes,
                format: InputFormat::Midi,
                retained,
                original,
                model: AudioTranscriptionModel {
                    model: model.repository.into(),
                    variant: Some(variant.id().into()),
                    instruments: context
                        .audio_options
                        .as_ref()
                        .and_then(|o| o.instruments.clone()),
                    revision: model.revision.into(),
                    runtime: "ONNX Runtime 1.31 CPU".into(),
                    adapter_version: model.adapter_version.into(),
                },
            })
        }
        Some(_) => Err(invalid("unknown audio transcription service")),
        None => Err(invalid("audio transcription service was not selected")),
    }
}
