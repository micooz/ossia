use super::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Filter the model catalog; supplying an ID includes detailed model information.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CatalogArgs {
    /// Model service ID to inspect. Omit for the compact catalog.
    pub id: Option<String>,
    /// Include disabled and unavailable models. An ID always returns its details.
    #[serde(default)]
    pub all: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    #[serde(flatten)]
    service: ModelService,
    enabled: bool,
    installed: Option<bool>,
    reason: Option<&'static str>,
    remedy: Option<&'static str>,
    settings: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    purpose: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<Value>,
}

pub(crate) fn catalog(home: &Path, args: CatalogArgs) -> Result<Vec<Value>> {
    let actual = crate::preferences::load(home)?;
    let enabled = list_with_preferences(home, None, None, &actual)?;
    let mut all = actual.clone();
    all.audiveris_enabled = true;
    all.copisteria_enabled = true;
    all.homr_enabled = true;
    all.muscriptor_enabled = true;
    all.muscriptor_models = Some(crate::muscriptor::VARIANTS.to_vec());
    if actual
        .muscriptor_models()
        .contains(&ossia_types::MuscriptorVariant::MediumInt4)
    {
        all.muscriptor_models
            .as_mut()
            .unwrap()
            .push(ossia_types::MuscriptorVariant::MediumInt4);
    }
    all.realesrgan_enabled = true;
    all.realesrgan_models = vec![
        ossia_types::RealEsrganVariant::Fp32,
        ossia_types::RealEsrganVariant::X4Fp32,
    ];
    all.mobimml_piano_enabled = true;
    all.dettato_enabled = true;
    all.scnet_enabled = true;
    all.transkun_enabled = true;
    all.basic_pitch_enabled = true;
    all.rosvot_enabled = true;
    all.ossia_omr_enabled = Some(true);
    all.ossia_omr_provider = OssiaOmrProvider::Ossia;
    let mut services = list_with_preferences(home, None, None, &all)?;
    all.ossia_omr_provider = OssiaOmrProvider::Custom;
    services.extend(
        list_with_preferences(home, Some("score_transcription"), None, &all)?
            .into_iter()
            .filter(|s| s.id == "custom"),
    );
    for (id, name, on, installed) in [
        (
            "beat-this",
            "Beat This!",
            actual.beat_this_enabled,
            crate::beat_this::installed_release(home)
                .is_some_and(|r| crate::dependency_updates::beat_this_error(home, r).is_none()),
        ),
        (
            "duet",
            "DuET",
            actual.duet_enabled,
            crate::duet::installed_release(home)
                .is_some_and(|r| crate::dependency_updates::duet_error(home, r).is_none()),
        ),
    ] {
        services.push(ModelService {
            id,
            name,
            location: "local",
            capabilities: vec![ModelCapability {
                id: if id == "duet" {
                    "midi_notation"
                } else {
                    "beat_detection"
                },
                formats: if id == "duet" {
                    vec!["midi"]
                } else {
                    vec!["wav", "midi"]
                },
                languages: None,
                audio_options: None,
                instruments: None,
            }],
            ready: on && installed,
            status: if installed {
                "installed"
            } else {
                "not-installed"
            },
        });
    }
    let mut output = Vec::new();
    for mut service in services {
        if args.id.as_deref().is_some_and(|id| id != service.id) {
            continue;
        }
        let id = service.id;
        let is_enabled = match id {
            "beat-this" => actual.beat_this_enabled,
            "duet" => actual.duet_enabled,
            _ => enabled.iter().any(|s| s.id == id),
        };
        let supported = match id {
            "ossia" | "custom" => true,
            "audiveris" => cfg!(any(
                target_os = "macos",
                all(target_os = "windows", target_arch = "x86_64")
            )),
            "homr" => crate::homr::supported(),
            "copisteria" => crate::copisteria::supported(),
            _ => crate::audio_models::supported(),
        };
        let settings = if id.starts_with("muscriptor-")
            || matches!(
                id,
                "mobimml-piano"
                    | "transkun"
                    | "basic-pitch"
                    | "rosvot"
                    | "dettato"
                    | "scnet"
                    | "beat-this"
                    | "duet"
            ) {
            "audio"
        } else {
            "score-recognition"
        };
        let installed =
            (service.location == "local" && supported).then_some(service.status == "installed");
        let corrupt = supported && !service.ready && has_complete_files(home, id);
        let (reason, remedy) = if !supported {
            (
                Some("unsupported-platform"),
                Some("Use a supported platform."),
            )
        } else if !is_enabled {
            (
                Some("disabled"),
                Some("Enable this model in Model services settings."),
            )
        } else if !service.ready && service.location == "remote" {
            (
                Some("configuration-invalid"),
                Some("Complete the service configuration in Model services settings."),
            )
        } else if corrupt {
            (
                Some("integrity-check-failed"),
                Some("Repair or reinstall the model in Model services settings."),
            )
        } else if !service.ready && has_installation_directory(home, id) {
            (
                Some("installation-incomplete"),
                Some("Check the download or reinstall the model in Model services settings."),
            )
        } else if !service.ready {
            (
                Some("not-installed"),
                Some("Download the model in Model services settings."),
            )
        } else {
            (None, None)
        };
        service.ready = is_enabled && supported && service.ready;
        if !args.all && args.id.is_none() && !service.ready {
            continue;
        }
        if !supported {
            service.status = "unsupported-platform";
        } else if !is_enabled {
            service.status = "disabled";
        } else if corrupt {
            service.status = "integrity-check-failed";
        } else if reason == Some("installation-incomplete") {
            service.status = "installation-incomplete";
        }
        let (purpose, detail) = if args.id.is_some() {
            (None, Some(details(home, id, installed)))
        } else {
            (Some(description(id).purpose), None)
        };
        output.push(
            serde_json::to_value(Entry {
                service,
                enabled: is_enabled,
                installed,
                reason,
                remedy,
                settings,
                purpose,
                detail,
            })
            .map_err(crate::storage)?,
        );
    }
    if output.is_empty() && args.id.is_some() {
        return Err(crate::invalid("unknown model service"));
    }
    Ok(output)
}

fn has_installation_directory(home: &Path, id: &str) -> bool {
    let path = match id {
        "audiveris" => home.join("models/omr/audiveris"),
        "copisteria" => crate::copisteria::model_root(home),
        "homr" => crate::homr::model_root(home),
        "beat-this" => home.join("models/audio/beat-this"),
        "duet" => home.join("models/audio/duet"),
        "dettato" => home.join("models/audio/dettato"),
        "scnet" => home.join("models/audio/scnet"),
        "transkun" => home.join("models/audio/transkun"),
        "basic-pitch" => home.join("models/audio/basic-pitch"),
        "rosvot" => home.join("models/audio/rosvot"),
        "mobimml-piano" => home.join("models/audio/mobimml-piano"),
        _ if id.starts_with("muscriptor-") => {
            return muscriptor_variant(id).is_some_and(|v| {
                crate::muscriptor::release_dir(home, v, &crate::muscriptor::model(v)).exists()
            });
        }
        _ if id.starts_with("realesrgan-") => {
            let v = if id == "realesrgan-x2-fp32" {
                ossia_types::RealEsrganVariant::Fp32
            } else {
                ossia_types::RealEsrganVariant::X4Fp32
            };
            return crate::realesrgan::release_path(home, crate::realesrgan::target(), v)
                .is_some_and(|p| p.exists());
        }
        _ => return false,
    };
    path.exists()
}

fn has_complete_files(home: &Path, id: &str) -> bool {
    match id {
        "copisteria" => crate::copisteria::installed_release(home).is_some(),
        "homr" => crate::homr::installed_release(home).is_some(),
        "beat-this" => crate::beat_this::installed_release(home).is_some(),
        "duet" => crate::duet::installed_release(home).is_some(),
        "dettato" => crate::dettato::installed_release(home).is_some(),
        "scnet" => crate::scnet::installed_release(home).is_some(),
        "transkun" => crate::transkun::installed_release(home).is_some(),
        "basic-pitch" => crate::basic_pitch::installed_release(home).is_some(),
        "rosvot" => crate::rosvot::installed_release(home).is_some(),
        "mobimml-piano" => crate::mobimml_piano::installed_release(home).is_some(),
        "realesrgan-x2-fp32" => {
            crate::realesrgan::installed_release(home, ossia_types::RealEsrganVariant::Fp32)
                .is_some()
        }
        "realesrgan-x4-fp32" => {
            crate::realesrgan::installed_release(home, ossia_types::RealEsrganVariant::X4Fp32)
                .is_some()
        }
        _ => muscriptor_variant(id)
            .is_some_and(|v| crate::muscriptor::installed_release(home, v).is_some()),
    }
}

struct Description {
    purpose: &'static str,
    limitations: &'static str,
    license: &'static str,
    license_notes: Option<&'static str>,
    source: Option<&'static str>,
}

fn description(id: &str) -> Description {
    let (purpose, limitations, license, license_notes, source) = match id {
        "audiveris" => (
            "Recognizes printed staff notation from scores.",
            "Without installed OCR languages, notation can still be recognized but lyrics and text may be missed. Ossia does not preserve page layout or breaks in the converted source.",
            "AGPL-3.0-or-later", None,
            Some("https://github.com/Audiveris/audiveris/blob/master/LICENSE"),
        ),
        "copisteria" => (
            "Recognizes staff notation from images and PDFs.",
            "Does not write lyrics or reconstruct multi-measure rests; rests and cross-system repeat endings may be refused or missed, silently shortening the score. Beams and other notation may be omitted; check measure counts and playback against the original.",
            "Apache-2.0 (copista model)", None,
            Some("https://huggingface.co/kobimusic/copista-28m"),
        ),
        "homr" => (
            "Recognizes staff notation from images and PDFs.",
            "Does not recognize beams, octave clefs or octave-shift lines; multi-measure rests are limited to ten measures. The standard MusicXML converter infers beams. Title detection is disabled in Ossia. Multi-page parts are joined by detected order; check staff continuity, octaves and measure counts against the original.",
            "AGPL-3.0 code; CC BY-SA 4.0 weights offered upstream",
            Some("Training data includes Camera-PrIMuS; review the upstream licensing FAQ when evaluating commercial use."),
            Some("https://github.com/liebharc/homr/blob/v0.7.1/LICENSE_FAQ.md"),
        ),
        "beat-this" => (
            "Detects beats and downbeats to guide Ossia MIDI notation. Audio transcription uses the original WAV; MIDI input is synthesized using enabled sounds first.",
            "Beat and downbeat estimates can be inaccurate; check inferred meter and rhythm. This model does not transcribe notes.",
            "MIT code and weights",
            Some("Some training files are copyrighted or under restricted Creative Commons licenses; review upstream terms for your use."),
            Some("https://github.com/CPJKU/beat_this#license"),
        ),
        "duet" => (
            "Infers MusicXML notation from piano performance MIDI. Audio can first be transcribed to MIDI by an audio transcription model.",
            "Designed for piano performance MIDI; does not transcribe audio directly. Beat source, meter, start and pickup overrides are unsupported. Review rhythm and staff assignment.",
            "CC BY-NC 4.0 weights; MIT code", None,
            Some("https://github.com/wei-zeng98/DuET"),
        ),
        "dettato" => (
            "Automatically separates instruments in WAV audio into named MIDI tracks, including drums.",
            "No instrument hints. Drum detection requires a source rate of at least 40 kHz. Upsampling cannot recover missing frequencies. Check for merged parts, incorrect instrument labels and extra drum hits. WAV input is limited to 128 MiB and 30 minutes.",
            "Apache-2.0 code and weights",
            Some("Some training data for grouping and drums carries non-commercial terms. Review the upstream model cards for your use."),
            Some("https://github.com/kobimusic/dettato#licence"),
        ),
        "scnet" => (
            "Separates WAV audio into vocals, accompaniment, drums, bass and other stem WAV files via ossia_utils separate-audio.",
            "Trained on 44.1 kHz stereo mixes; outputs 44.1 kHz stereo WAV stems. Separation artifacts or bleed can still occur in dense mixes; audition stems before transcribing. WAV input is limited to 128 MiB and 30 minutes.",
            "MIT code and weights",
            Some("Trained on MUSDB18-HQ; review upstream model card terms for your use."),
            Some("https://huggingface.co/ossia-music/scnet-onnx"),
        ),
        "mobimml-piano" => (
            "Transcribes solo piano audio to MIDI notes, velocity and sustain pedal events.",
            "Designed for solo piano; predictions can contain errors. Ossia accepts WAV up to 128 MiB and 30 minutes.",
            "Checkpoint CC BY 4.0; training-data terms require review",
            Some("The checkpoint is marked CC BY 4.0; its training data includes MAESTRO, licensed CC BY-NC-SA 4.0."),
            Some("https://doi.org/10.5281/zenodo.4034264"),
        ),
        "transkun" => (
            "Transcribes solo piano audio to expressive MIDI notes, velocity, sustain and soft pedal events using a Neural Semi-CRF.",
            "Designed for solo piano; accompaniment or vocals can cause false notes (separate stems first with SCNet for mixed recordings). Ossia accepts WAV up to 128 MiB and 30 minutes.",
            "MIT code and weights",
            Some("Trained on the MAESTRO dataset (CC BY-NC-SA 4.0); review upstream terms when evaluating commercial use."),
            Some("https://github.com/Yujia-Yan/Transkun"),
        ),
        "basic-pitch" => (
            "Lightweight instrument-agnostic model that transcribes single-track WAV audio (guitar, strings, winds, synth or melody) into polyphonic MIDI notes.",
            "Optimized for lightweight general-purpose single-track transcription; for solo piano prefer Transkun, and for full multi-instrument mixes prefer Dettato or separate stems first with SCNet. Ossia accepts WAV up to 128 MiB and 30 minutes.",
            "Apache-2.0 code and weights",
            None,
            Some("https://github.com/spotify/basic-pitch"),
        ),
        "rosvot" => (
            "Transcribes singing voice WAV audio into monophonic MIDI melody notes with word/note boundary detection and F0 pitch extraction.",
            "Designed for monophonic vocal melodies; for mixed songs with accompaniment, separate the vocals stem first with SCNet (ossia_utils separate-audio) before transcribing. Ossia accepts WAV up to 128 MiB and 30 minutes.",
            "MIT code and weights",
            Some("Trained primarily on M4Singer (CC BY-NC-SA 4.0) and MIR-ST500; review upstream dataset terms when evaluating commercial use."),
            Some("https://github.com/RickyL-2000/ROSVOT"),
        ),
        "ossia" | "custom" => (
            "Sends score images or PDFs to a remote service for transcription.",
            "Configuration does not establish connectivity or recognition quality. The source file is sent to the service; custom service capabilities depend on its provider.",
            "Determined by service provider", None, None,
        ),
        _ if id.starts_with("muscriptor-") => (
            "Transcribes multi-instrument audio to MIDI, including drum hits. Use midiNotation.partSelection to extract parts from a mix.",
            "Does not predict note velocity; Ossia writes a fixed velocity. Drums contain onsets only, with synthetic MIDI offsets. Overlapping notes of the same pitch and instrument cannot be fully represented. Dense mixes and unusual timbres may be less accurate. Ossia accepts WAV up to 128 MiB and 30 minutes.",
            "CC BY-NC 4.0 weights; MIT code",
            Some("Weights are for non-commercial use and subject to additional upstream terms."),
            Some(if id == "muscriptor-small-fp32" { "https://huggingface.co/MuScriptor/muscriptor-small" } else { "https://huggingface.co/MuScriptor/muscriptor-medium" }),
        ),
        "realesrgan-x2-fp32" | "realesrgan-x4-fp32" => (
            if id == "realesrgan-x2-fp32" { "Enhances and enlarges an image 2x, producing PNG." } else { "Enhances and enlarges an image 4x, producing PNG." },
            "Enhancement can alter visual details; compare the result against the original before recognition. Output is limited to 19 million pixels and 20,000 pixels per edge.",
            "BSD-3-Clause code; checkpoint license unspecified",
            Some("The upstream checkpoint has no separate license declaration."),
            Some("https://github.com/xinntao/Real-ESRGAN"),
        ),
        _ => unreachable!("catalog contains only known model IDs"),
    };
    Description {
        purpose,
        limitations,
        license,
        license_notes,
        source,
    }
}

fn details(home: &Path, id: &str, verified: Option<bool>) -> Value {
    let info = description(id);
    let (installed, target, bytes) = match id {
        "audiveris" => (
            crate::audiveris::installed(home).map(|(v, _)| v),
            Some(crate::audiveris::TARGET_VERSION),
            None,
        ),
        "copisteria" => (
            crate::copisteria::installed_release(home).map(|r| r.revision),
            Some(crate::copisteria::target().revision),
            Some(crate::copisteria::target().files.iter().map(|f| f.1).sum()),
        ),
        "homr" => (
            crate::homr::installed_release(home).map(|r| r.revision),
            Some(crate::homr::target().revision),
            Some(crate::homr::models().iter().map(|m| m.archive_size).sum()),
        ),
        "beat-this" => (
            crate::beat_this::installed_release(home).map(|r| r.revision),
            Some(crate::beat_this::target().revision),
            Some(crate::beat_this::target().files.iter().map(|f| f.1).sum()),
        ),
        "duet" => (
            crate::duet::installed_release(home).map(|r| r.revision),
            Some(crate::duet::target().revision),
            Some(crate::duet::target().files.iter().map(|f| f.1).sum()),
        ),
        "dettato" => (
            crate::dettato::installed_release(home).map(|r| r.revision),
            Some(crate::dettato::target().revision),
            Some(crate::dettato::target().files.iter().map(|f| f.1).sum()),
        ),
        "scnet" => (
            crate::scnet::installed_release(home).map(|r| r.revision),
            Some(crate::scnet::target().revision),
            Some(crate::scnet::target().files.iter().map(|f| f.1).sum()),
        ),
        "transkun" => (
            crate::transkun::installed_release(home).map(|r| r.revision),
            Some(crate::transkun::target().revision),
            Some(crate::transkun::target().files.iter().map(|f| f.1).sum()),
        ),
        "basic-pitch" => (
            crate::basic_pitch::installed_release(home).map(|r| r.revision),
            Some(crate::basic_pitch::target().revision),
            Some(crate::basic_pitch::target().files.iter().map(|f| f.1).sum()),
        ),
        "rosvot" => (
            crate::rosvot::installed_release(home).map(|r| r.revision),
            Some(crate::rosvot::target().revision),
            Some(crate::rosvot::target().files.iter().map(|f| f.1).sum()),
        ),
        "mobimml-piano" => (
            crate::mobimml_piano::installed_release(home).map(|r| r.revision),
            Some(crate::mobimml_piano::target().revision),
            Some(crate::mobimml_piano::target().size),
        ),
        _ if muscriptor_variant(id).is_some() => {
            let v = muscriptor_variant(id).unwrap();
            let m = crate::muscriptor::model(v);
            (
                crate::muscriptor::installed_release(home, v).map(|r| r.revision),
                Some(m.revision),
                Some(m.files.iter().map(|f| f.1).sum()),
            )
        }
        "realesrgan-x2-fp32" | "realesrgan-x4-fp32" => {
            let v = if id == "realesrgan-x2-fp32" {
                ossia_types::RealEsrganVariant::Fp32
            } else {
                ossia_types::RealEsrganVariant::X4Fp32
            };
            (
                crate::realesrgan::installed_release(home, v).map(|r| r.revision),
                Some(crate::realesrgan::target().revision),
                Some(crate::realesrgan::file(v).1),
            )
        }
        _ => (None, None, None),
    };
    json!({
        "purpose": info.purpose,
        "limitations": info.limitations,
        "license": info.license,
        "licenseUrl": info.source,
        "licenseNotes": info.license_notes,
        "installedVersion": if verified == Some(true) { installed } else { None },
        "availableVersion": target,
        "updateAvailable": if verified == Some(true) { installed.zip(target).map(|(a,b)| a != b) } else { None },
        "downloadBytes": bytes,
    })
}

#[cfg(test)]
#[path = "../../../tests/core/model_services/catalog.rs"]
mod tests;
