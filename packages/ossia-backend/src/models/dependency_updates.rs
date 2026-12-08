//! Shared installed dependency update detection for management and Agent status.
use crate::{
    audiveris, beat_this, copisteria, duet, mobimml_piano, muscriptor, ocr_data, realesrgan,
};
use ossia_types::{
    AgentDependencyUpdate, AudiverisLanguage, DependencyDescriptionKey as Key, DependencySettings,
    RealEsrganVariant, UiLanguage,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::SystemTime,
};

type Stamp = (u64, SystemTime);
type OcrCache = HashMap<PathBuf, (Stamp, Option<&'static str>)>;
type CopisteriaCache = HashMap<PathBuf, (Vec<Stamp>, Option<String>)>;

/// Whether a known installed revision differs from the current target.
pub fn is_update(installed: Option<&str>, target: &str) -> bool {
    installed.is_some_and(|revision| revision != target)
}

fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.len(), metadata.modified().ok()?))
}

/// Identify an OCR release, reusing the checksum while its file is unchanged.
pub fn ocr_version(home: &Path, language: AudiverisLanguage) -> Option<&'static str> {
    static CACHE: OnceLock<Mutex<OcrCache>> = OnceLock::new();
    let path = ocr_data::path(home, language);
    let current = stamp(&path)?;
    let mut cache = CACHE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some((old, version)) = cache.get(&path) {
        if *old == current {
            return *version;
        }
    }
    let version = ocr_data::version_from(home, language, ocr_data::RELEASES);
    cache.insert(path, (current, version));
    version
}

/// Verify a Copisteria release, reusing the result while its files are unchanged.
pub fn copisteria_error(home: &Path, release: &copisteria::Release) -> Option<String> {
    static CACHE: OnceLock<Mutex<CopisteriaCache>> = OnceLock::new();
    let directory = copisteria::release_dir(home, release);
    let stamps: Option<Vec<_>> = release
        .files
        .iter()
        .map(|(name, _, _)| stamp(&directory.join(name)))
        .collect();
    let mut cache = CACHE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(ref stamps) = stamps {
        if let Some((old, error)) = cache.get(&directory) {
            if old == stamps {
                return error.clone();
            }
        }
    }
    let error = copisteria::verify_release_with(home, release, &|| Ok(()))
        .err()
        .map(|e| e.to_string());
    if let Some(stamps) = stamps {
        cache.insert(directory, (stamps, error.clone()));
    }
    error
}

fn description(key: &str, language: Option<UiLanguage>) -> &'static str {
    static DESCRIPTIONS: OnceLock<serde_json::Value> = OnceLock::new();
    let descriptions = DESCRIPTIONS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../ossia-types/resources/i18n.json"))
            .expect("valid dependency descriptions")
    });
    let locale = if language == Some(UiLanguage::ZhCn) {
        "zh-CN"
    } else {
        "en-US"
    };
    descriptions[key][locale]
        .as_str()
        .expect("dependency description exists")
}

/// Installed compatible dependencies for which this application offers an update.
pub fn available(home: &Path, language: Option<UiLanguage>) -> Vec<AgentDependencyUpdate> {
    let mut result = Vec::new();
    let mut add =
        |condition: bool, name: &str, variant: Option<&str>, description_key: Key, settings| {
            if condition {
                result.push(AgentDependencyUpdate {
                    name: name.into(),
                    variant: variant.map(str::to_owned),
                    description: description(description_key.key(), language).into(),
                    settings,
                });
            }
        };
    let audio = DependencySettings::Audio;
    let score = DependencySettings::ScoreRecognition;
    for variant in muscriptor::VARIANTS {
        add(
            is_update(
                muscriptor::installed_release(home, variant).map(|r| r.revision),
                muscriptor::model(variant).revision,
            ),
            "MuScriptor",
            Some(variant.id()),
            Key::AudioModelDescription,
            audio,
        );
    }
    add(
        is_update(
            beat_this::installed_release(home).map(|r| r.revision),
            beat_this::target().revision,
        ),
        "Beat This!",
        None,
        Key::BeatThisDescription,
        audio,
    );
    add(
        is_update(
            duet::installed_release(home).map(|r| r.revision),
            duet::target().revision,
        ),
        "DuET",
        None,
        Key::DuetDescription,
        audio,
    );
    add(
        is_update(
            mobimml_piano::installed_release(home).map(|r| r.revision),
            mobimml_piano::target().revision,
        ),
        "Piano Transcription (ByteDance)",
        None,
        Key::MobimmlPianoDescription,
        audio,
    );
    for (variant, label) in [
        (RealEsrganVariant::Fp32, "x2 FP32"),
        (RealEsrganVariant::X4Fp32, "x4 FP32"),
    ] {
        add(
            is_update(
                realesrgan::installed_release(home, variant).map(|r| r.revision),
                realesrgan::target().revision,
            ),
            "Real-ESRGAN",
            Some(label),
            Key::RealesrganDescription,
            score,
        );
    }
    let installed = copisteria::installed_release(home);
    add(
        installed.is_some_and(|r| {
            is_update(Some(r.revision), copisteria::target().revision)
                && copisteria_error(home, r).is_none()
        }),
        "Copisteria",
        None,
        Key::CopisteriaDescription,
        score,
    );
    add(
        is_update(
            audiveris::installed(home).map(|(v, _)| v),
            audiveris::TARGET_VERSION,
        ),
        "Audiveris",
        None,
        Key::OmrLocalLicense,
        score,
    );
    for (language, label, descriptions) in [
        (
            AudiverisLanguage::Eng,
            "English",
            Key::OmrLanguageEnglishInstalledDescription,
        ),
        (
            AudiverisLanguage::ChiSim,
            "Simplified Chinese",
            Key::OmrLanguageChineseInstalledDescription,
        ),
    ] {
        add(
            is_update(ocr_version(home, language), ocr_data::target().version),
            "OCR language data",
            Some(label),
            descriptions,
            score,
        );
    }
    result
}

#[cfg(test)]
#[path = "../../tests/models/dependency_updates.rs"]
mod tests;
