use crate::{AppError, ErrorCode, Result};
use ossia_types::{OssiaOmrProvider, UiPreferences};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub(crate) mod catalog;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelService {
    id: &'static str,
    name: &'static str,
    location: &'static str,
    capabilities: Vec<ModelCapability>,
    ready: bool,
    status: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelCapability {
    id: &'static str,
    formats: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    languages: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    audio_options: Option<Vec<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    instruments: Option<Vec<&'static str>>,
}

pub(crate) fn executable(home: &Path) -> Option<PathBuf> {
    crate::audiveris::installed(home).map(|(_, path)| path)
}

pub(crate) fn languages(home: &Path, preferences: &UiPreferences) -> Vec<&'static str> {
    preferences
        .audiveris_languages
        .iter()
        .filter_map(|language| {
            crate::ocr_data::installed(home, *language).then_some(crate::ocr_data::code(*language))
        })
        .collect()
}

pub(crate) fn list(home: &Path) -> Result<Vec<ModelService>> {
    list_for(home, None, None)
}

fn list_for(
    home: &Path,
    capability: Option<&str>,
    requested_audio: Option<&str>,
) -> Result<Vec<ModelService>> {
    let preferences = crate::preferences::load(home)?;
    list_with_preferences(home, capability, requested_audio, &preferences)
}

fn list_with_preferences(
    home: &Path,
    capability: Option<&str>,
    requested_audio: Option<&str>,
    preferences: &UiPreferences,
) -> Result<Vec<ModelService>> {
    let mut services = Vec::new();
    let score = capability.is_none_or(|value| value == "score_transcription");
    let audio = capability.is_none_or(|value| value == "audio_transcription");
    let separation = capability.is_none_or(|value| value == "audio_separation");
    let image = capability.is_none_or(|value| value == "image_enhancement");
    // Score selection only needs enabled service IDs; recognition validates the model later.
    if score && preferences.audiveris_enabled {
        let installed = executable(home).is_some();
        services.push(ModelService {
            id: "audiveris",
            name: "Audiveris",
            location: "local",
            capabilities: vec![ModelCapability {
                id: "score_transcription",
                formats: vec!["pdf", "png", "jpeg", "tiff"],
                languages: Some(languages(home, preferences)),
                audio_options: None,
                instruments: None,
            }],
            ready: installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    if score && preferences.copisteria_enabled {
        let installed = capability.is_none()
            && crate::copisteria::installed_release(home).is_some_and(|release| {
                crate::dependency_updates::copisteria_error(home, release).is_none()
            });
        services.push(ModelService {
            id: "copisteria",
            name: "Copisteria",
            location: "local",
            capabilities: vec![ModelCapability {
                id: "score_transcription",
                formats: vec!["pdf", "png", "jpeg"],
                languages: None,
                audio_options: None,
                instruments: None,
            }],
            ready: installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    if score && preferences.homr_enabled {
        let installed = capability.is_none()
            && crate::homr::supported()
            && crate::homr::installed(home)
            && crate::dependency_updates::homr_error(home).is_none();
        services.push(ModelService {
            id: "homr",
            name: "homr",
            location: "local",
            capabilities: vec![ModelCapability {
                id: "score_transcription",
                formats: vec!["pdf", "png", "jpeg"],
                languages: None,
                audio_options: None,
                instruments: None,
            }],
            ready: installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    if image && preferences.realesrgan_enabled {
        for model in &preferences.realesrgan_models {
            let (id, name) = match model {
                ossia_types::RealEsrganVariant::Fp32 => {
                    ("realesrgan-x2-fp32", "Real-ESRGAN x2 FP32")
                }
                ossia_types::RealEsrganVariant::X4Fp32 => {
                    ("realesrgan-x4-fp32", "Real-ESRGAN x4 FP32")
                }
            };
            let installed = crate::audio_models::supported()
                && crate::realesrgan::installed_release(home, *model).is_some_and(|release| {
                    crate::dependency_updates::realesrgan_error(home, *model, release).is_none()
                });
            services.push(ModelService {
                id,
                name,
                location: "local",
                capabilities: vec![ModelCapability {
                    id: "image_enhancement",
                    formats: vec!["png", "jpeg"],
                    languages: None,
                    audio_options: None,
                    instruments: None,
                }],
                ready: installed,
                status: if installed {
                    "installed"
                } else {
                    "not-installed"
                },
            });
        }
    }
    if audio && preferences.muscriptor_enabled {
        for variant in preferences.muscriptor_models() {
            let (id, name) = muscriptor_service(variant);
            let relevant = requested_audio
                .is_none_or(|requested| requested == "muscriptor" || requested == id);
            let installed = relevant
                && crate::muscriptor::installed_release(home, variant).is_some_and(|release| {
                    crate::dependency_updates::muscriptor_error(home, variant, &release).is_none()
                });
            services.push(ModelService {
                id,
                name,
                location: "local",
                capabilities: vec![ModelCapability {
                    id: "audio_transcription",
                    formats: vec!["wav"],
                    languages: None,
                    audio_options: Some(vec!["instruments"]),
                    instruments: Some(
                        ossia_types::MUSCRIPTOR_INSTRUMENT_GROUPS
                            .iter()
                            .map(|(name, _)| *name)
                            .collect(),
                    ),
                }],
                ready: installed,
                status: if installed {
                    "installed"
                } else {
                    "not-installed"
                },
            });
        }
    }
    if audio && preferences.transkun_enabled {
        let installed = requested_audio.is_none_or(|requested| requested == "transkun")
            && crate::transkun::installed_release(home).is_some_and(|release| {
                crate::dependency_updates::transkun_error(home, release).is_none()
            });
        services.push(ModelService {
            id: "transkun",
            name: "Transkun",
            location: "local",
            capabilities: vec![ModelCapability {
                id: "audio_transcription",
                formats: vec!["wav"],
                languages: None,
                audio_options: Some(vec![]),
                instruments: None,
            }],
            ready: installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    if audio && preferences.mobimml_piano_enabled {
        let installed = requested_audio.is_none_or(|requested| requested == "mobimml-piano")
            && crate::mobimml_piano::installed_release(home).is_some_and(|release| {
                crate::dependency_updates::piano_error(home, release).is_none()
            });
        services.push(ModelService {
            id: "mobimml-piano",
            name: "Piano Transcription (ByteDance)",
            location: "local",
            capabilities: vec![ModelCapability {
                id: "audio_transcription",
                formats: vec!["wav"],
                languages: None,
                audio_options: Some(vec![]),
                instruments: None,
            }],
            ready: installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    if audio && preferences.dettato_enabled {
        let installed = requested_audio.is_none_or(|requested| requested == "dettato")
            && crate::dettato::installed_release(home).is_some_and(|release| {
                crate::dependency_updates::dettato_error(home, release).is_none()
            });
        services.push(ModelService {
            id: "dettato",
            name: "Dettato",
            location: "local",
            capabilities: vec![ModelCapability {
                id: "audio_transcription",
                formats: vec!["wav"],
                languages: None,
                audio_options: Some(vec![]),
                instruments: None,
            }],
            ready: installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    if audio && preferences.basic_pitch_enabled {
        let installed = requested_audio.is_none_or(|requested| requested == "basic-pitch")
            && crate::basic_pitch::installed_release(home).is_some_and(|release| {
                crate::dependency_updates::basic_pitch_error(home, release).is_none()
            });
        services.push(ModelService {
            id: "basic-pitch",
            name: "Basic Pitch",
            location: "local",
            capabilities: vec![ModelCapability {
                id: "audio_transcription",
                formats: vec!["wav"],
                languages: None,
                audio_options: Some(vec![]),
                instruments: None,
            }],
            ready: installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    if audio && preferences.rosvot_enabled {
        let installed = requested_audio.is_none_or(|requested| requested == "rosvot")
            && crate::rosvot::installed_release(home).is_some_and(|release| {
                crate::dependency_updates::rosvot_error(home, release).is_none()
            });
        services.push(ModelService {
            id: "rosvot",
            name: "ROSVOT",
            location: "local",
            capabilities: vec![ModelCapability {
                id: "audio_transcription",
                formats: vec!["wav"],
                languages: None,
                audio_options: Some(vec![]),
                instruments: None,
            }],
            ready: installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    if separation && preferences.scnet_enabled {
        let installed = crate::scnet::installed_release(home)
            .is_some_and(|release| crate::dependency_updates::scnet_error(home, release).is_none());
        services.push(ModelService {
            id: "scnet",
            name: "SCNet",
            location: "local",
            capabilities: vec![ModelCapability {
                id: "audio_separation",
                formats: vec!["wav"],
                languages: None,
                audio_options: None,
                instruments: None,
            }],
            ready: installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    if score && preferences.ossia_omr_enabled() {
        let (id, name) = match preferences.ossia_omr_provider {
            OssiaOmrProvider::Ossia => ("ossia", "Ossia OMR"),
            OssiaOmrProvider::Custom => ("custom", "Custom OMR"),
        };
        let configured = super::omr::config::OssiaOmrConfig::from_preferences(preferences).is_ok();
        services.push(ModelService {
            id,
            name,
            location: "remote",
            capabilities: vec![ModelCapability {
                id: "score_transcription",
                formats: vec!["pdf", "png", "jpeg", "tiff"],
                languages: None,
                audio_options: None,
                instruments: None,
            }],
            ready: configured,
            status: if configured {
                "configured"
            } else {
                "configuration-invalid"
            },
        });
    }
    Ok(services)
}

pub(crate) fn select(home: &Path, requested: Option<&str>) -> Result<String> {
    let services: Vec<_> = list_for(home, Some("score_transcription"), None)?
        .into_iter()
        .filter(|service| {
            service
                .capabilities
                .iter()
                .any(|capability| capability.id == "score_transcription")
        })
        .collect();
    match requested {
        Some(id) => services
            .iter()
            .find(|service| service.id == id)
            .map(|service| service.id.to_string())
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::OmrConfigurationInvalid,
                    format!("Model service '{id}' is not enabled for score transcription"),
                )
            }),
        None if services.is_empty() => Err(AppError::new(
            ErrorCode::OmrNotConfigured,
            "No score transcription service is enabled",
        )),
        None if services.len() == 1 => Ok(services[0].id.to_string()),
        None => Err(AppError {
            code: ErrorCode::OmrConfigurationInvalid,
            message: "Choose a model service for score transcription".into(),
            detail: Some(
                serde_json::json!({"reason":"model-service-required", "services": services.iter().map(|s| s.id).collect::<Vec<_>>() }),
            ),
        }),
    }
}

pub(crate) fn muscriptor_service(
    variant: ossia_types::MuscriptorVariant,
) -> (&'static str, &'static str) {
    use ossia_types::MuscriptorVariant::*;
    match variant {
        SmallFp32 => ("muscriptor-small-fp32", "MuScriptor Small FP32"),
        MediumInt4 => ("muscriptor-medium-int4", "MuScriptor Medium INT4"),
        MediumFp16 => ("muscriptor-medium-fp16", "MuScriptor Medium FP16"),
        MediumFp8 => ("muscriptor-medium-fp8", "MuScriptor Medium FP8"),
    }
}

pub(crate) fn muscriptor_variant(id: &str) -> Option<ossia_types::MuscriptorVariant> {
    crate::muscriptor::VARIANTS
        .into_iter()
        .chain(std::iter::once(ossia_types::MuscriptorVariant::MediumInt4))
        .find(|variant| muscriptor_service(*variant).0 == id)
}

pub(crate) fn select_audio(
    home: &Path,
    requested: Option<&str>,
    format: ossia_types::InputFormat,
) -> Result<String> {
    let format = match format {
        ossia_types::InputFormat::Wav => "wav",
        _ => return Err(crate::invalid("unsupported audio input format")),
    };
    select_audio_from(
        list_for(home, Some("audio_transcription"), requested)?,
        requested,
        format,
    )
}

pub(super) fn select_multitrack_audio(home: &Path, requested: Option<&str>) -> Result<String> {
    let mut services = list_for(home, Some("audio_transcription"), requested)?;
    services.retain(|s| is_multitrack(s.id));
    select_audio_from(services, requested, "wav")
}

pub(super) fn is_multitrack(service: &str) -> bool {
    service == "dettato" || muscriptor_variant(service).is_some()
}

fn select_audio_from(
    services: Vec<ModelService>,
    requested: Option<&str>,
    format: &str,
) -> Result<String> {
    let legacy_muscriptor = requested == Some("muscriptor");
    let services: Vec<_> = services
        .into_iter()
        .filter(|service| {
            (!legacy_muscriptor || muscriptor_variant(service.id).is_some())
                && service.capabilities.iter().any(|capability| {
                    capability.id == "audio_transcription" && capability.formats.contains(&format)
                })
        })
        .collect();
    let requested = if requested == Some("muscriptor") {
        let ready: Vec<_> = services
            .iter()
            .filter(|service| service.ready && muscriptor_variant(service.id).is_some())
            .collect();
        if ready.len() == 1 {
            Some(ready[0].id)
        } else {
            None
        }
    } else {
        requested
    };
    let selected = match requested {
        Some(id) => services
            .iter()
            .find(|service| service.id == id)
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::InvalidRequest,
                    format!(
                        "Model service '{id}' does not support this audio format or is not enabled"
                    ),
                )
            })?,
        None if services.is_empty() => {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "No audio transcription service is enabled for this format",
            ))
        }
        None if services.iter().filter(|service| service.ready).count() == 1 => {
            services.iter().find(|service| service.ready).unwrap()
        }
        None if !services.iter().any(|service| service.ready) => {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                "No audio transcription service is ready for this format",
            ))
        }
        None => {
            return Err(AppError {
                code: ErrorCode::InvalidRequest,
                message: "Choose a model service for audio transcription".into(),
                detail: Some(
                    serde_json::json!({"reason":"model-service-required", "services":services.iter().filter(|s| s.ready).map(|s| s.id).collect::<Vec<_>>() }),
                ),
            })
        }
    };
    if !selected.ready {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            format!("Audio transcription service '{}' is not ready", selected.id),
        ));
    }
    Ok(selected.id.to_string())
}

/// Bind queued remote operations to the address and key selected at submission.
pub(crate) fn fingerprint(home: &Path, service: &str) -> Result<Option<ossia_types::ContentHash>> {
    if service == "homr" {
        return Ok(Some(ossia_types::ContentHash::of(
            crate::homr::active(home).revision.as_bytes(),
        )));
    }
    if service == "copisteria" {
        return Ok(Some(copisteria_fingerprint(home)));
    }
    if service == "dettato" {
        return Ok(Some(crate::dettato::fingerprint(crate::dettato::active(
            home,
        ))));
    }
    if service == "transkun" {
        return Ok(Some(crate::transkun::fingerprint(crate::transkun::active(
            home,
        ))));
    }
    if service == "basic-pitch" {
        return Ok(Some(crate::basic_pitch::fingerprint(
            crate::basic_pitch::active(home),
        )));
    }
    if service == "rosvot" {
        return Ok(Some(crate::rosvot::fingerprint(crate::rosvot::active(
            home,
        ))));
    }
    if service == "mobimml-piano" {
        return Ok(Some(mobimml_piano_fingerprint(home)));
    }
    if let Some(variant) = muscriptor_variant(service) {
        return Ok(Some(muscriptor_fingerprint(home, variant)));
    }
    if list(home)?
        .iter()
        .any(|entry| entry.id == service && entry.location == "local")
    {
        return Ok(None);
    }
    let preferences = crate::preferences::load(home)?;
    fingerprint_preferences(&preferences, service)
}

pub(super) fn copisteria_fingerprint(home: &Path) -> ossia_types::ContentHash {
    copisteria_release_fingerprint(crate::copisteria::active(home))
}

pub(super) fn copisteria_release_fingerprint(
    model: &crate::copisteria::Release,
) -> ossia_types::ContentHash {
    let files: Vec<_> = model
        .files
        .iter()
        .map(|(name, size, hash)| (*name, *size, *hash))
        .collect();
    let bytes = serde_json::to_vec(&(
        model.repository,
        model.revision,
        model.adapter_version,
        files,
    ))
    .expect("static Copisteria model metadata");
    ossia_types::ContentHash::of(&bytes)
}

pub(super) fn mobimml_piano_fingerprint(home: &Path) -> ossia_types::ContentHash {
    mobimml_piano_release_fingerprint(crate::mobimml_piano::active(home))
}

pub(super) fn mobimml_piano_release_fingerprint(
    model: &crate::mobimml_piano::Release,
) -> ossia_types::ContentHash {
    ossia_types::ContentHash::of(
        format!(
            "{}:{}:{}:{}",
            model.repository, model.revision, model.sha256, model.adapter_version
        )
        .as_bytes(),
    )
}

pub(super) fn muscriptor_fingerprint(
    home: &Path,
    variant: ossia_types::MuscriptorVariant,
) -> ossia_types::ContentHash {
    muscriptor_release_fingerprint(variant, &crate::muscriptor::active(home, variant))
}

pub(super) fn muscriptor_release_fingerprint(
    variant: ossia_types::MuscriptorVariant,
    model: &crate::muscriptor::Model,
) -> ossia_types::ContentHash {
    ossia_types::ContentHash::of(
        format!(
            "{}:{}:{}:{}",
            model.repository,
            model.revision,
            variant.id(),
            model.adapter_version
        )
        .as_bytes(),
    )
}

pub(super) fn fingerprint_preferences(
    preferences: &UiPreferences,
    service: &str,
) -> Result<Option<ossia_types::ContentHash>> {
    let (url, token) = match service {
        "ossia" => (None, preferences.ossia_omr_token.as_deref()),
        "custom" => (
            preferences.ossia_omr_url.as_deref(),
            preferences.ossia_omr_custom_token.as_deref(),
        ),
        _ => return Err(crate::invalid("unknown model service")),
    };
    let bytes = serde_json::to_vec(&(service, url, token)).map_err(crate::storage)?;
    Ok(Some(ossia_types::ContentHash::of(&bytes)))
}

#[cfg(test)]
#[path = "../../tests/core/model_services.rs"]
mod tests;
