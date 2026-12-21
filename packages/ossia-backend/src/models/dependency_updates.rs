//! Shared installed dependency update detection for management and Agent status.
use crate::{
    audiveris, basic_pitch, beat_this, copisteria, dettato, duet, homr, mobimml_piano, muscriptor,
    ocr_data, realesrgan, rosvot, scnet, transkun,
};
use ossia_types::{
    AgentDependencyUpdate, AudiverisLanguage, DependencyDescriptionKey as Key, DependencySettings,
    RealEsrganVariant, UiLanguage,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, Weak},
    time::SystemTime,
};

type Stamp = (u64, SystemTime);
type OcrCache = HashMap<PathBuf, (Stamp, Option<&'static str>)>;
type ModelCache = HashMap<(PathBuf, u64, String), (Stamp, Option<String>)>;
type ModelLocks = HashMap<(PathBuf, u64, String), Weak<Mutex<()>>>;

/// Whether a known installed revision differs from the current target.
pub fn is_update(installed: Option<&str>, target: &str) -> bool {
    installed.is_some_and(|revision| revision != target)
}

fn stamp(path: &Path) -> Option<Stamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.len(), metadata.modified().ok()?))
}

/// Identify an OCR release, caching checksums by file metadata outside Windows.
pub fn ocr_version(home: &Path, language: AudiverisLanguage) -> Option<&'static str> {
    if cfg!(windows) {
        return ocr_data::version_from(home, language, ocr_data::RELEASES);
    }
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

/// Verify pinned model files, caching checksums by file metadata outside Windows.
pub fn model_error(directory: &Path, files: &[(&str, u64, &str)]) -> Option<String> {
    static CACHE: OnceLock<Mutex<ModelCache>> = OnceLock::new();
    static LOCKS: OnceLock<Mutex<ModelLocks>> = OnceLock::new();
    for &(name, size, hash) in files {
        let path = directory.join(name);
        let key = (path, size, hash.to_owned());
        let lock = {
            let mut locks = LOCKS
                .get_or_init(Default::default)
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            locks.retain(|_, lock| lock.strong_count() > 0);
            match locks.get(&key).and_then(Weak::upgrade) {
                Some(lock) => lock,
                None => {
                    let lock = Arc::new(Mutex::new(()));
                    locks.insert(key.clone(), Arc::downgrade(&lock));
                    lock
                }
            }
        };
        let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
        let current = stamp(&key.0);
        // Windows can report the same modification time for successive writes.
        if let Some(current) = current.filter(|_| !cfg!(windows)) {
            let cache = CACHE
                .get_or_init(Default::default)
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some((old, error)) = cache.get(&key) {
                if *old == current {
                    if error.is_some() {
                        return error.clone();
                    }
                    continue;
                }
            }
        }
        let result = crate::model_lease::verify_files(directory, &[(name, size, hash)]);
        let cacheable = result
            .as_ref()
            .err()
            .is_none_or(|error| error.kind() == std::io::ErrorKind::InvalidData);
        let error = result.err().map(|e| e.to_string());
        if let Some(current) = current {
            if stamp(&key.0) != Some(current) {
                return Some("model changed during verification".into());
            }
            if cacheable && !cfg!(windows) {
                CACHE
                    .get_or_init(Default::default)
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(key, (current, error.clone()));
            }
        }
        if error.is_some() {
            return error;
        }
    }
    None
}

/// Verify a Copisteria release.
pub fn copisteria_error(home: &Path, release: &copisteria::Release) -> Option<String> {
    model_error(&copisteria::release_dir(home, release), release.files)
}

/// Verify homr models, reusing the result while their files are unchanged.
pub fn homr_error(home: &Path) -> Option<String> {
    homr_release_error(home, homr::active(home))
}

pub fn homr_release_error(home: &Path, release: &homr::Release) -> Option<String> {
    let files: Vec<_> = release
        .models
        .iter()
        .map(|m| (m.file, m.size, m.sha256))
        .collect();
    model_error(&homr::release_path(home, release), &files)
}

fn homr_update_available(
    home: &Path,
    installed: Option<&homr::Release>,
    target: &homr::Release,
) -> bool {
    installed.is_some_and(|release| {
        is_update(Some(release.revision), target.revision)
            && homr_release_error(home, release).is_none()
    })
}

pub fn duet_error(home: &Path, release: &duet::Release) -> Option<String> {
    model_error(&duet::release_dir(home, release), release.files)
}

pub fn dettato_error(home: &Path, release: &dettato::Release) -> Option<String> {
    model_error(&dettato::release_dir(home, release), release.files)
}

pub fn scnet_error(home: &Path, release: &scnet::Release) -> Option<String> {
    model_error(&scnet::release_dir(home, release), release.files)
}

pub fn transkun_error(home: &Path, release: &transkun::Release) -> Option<String> {
    model_error(&transkun::release_dir(home, release), release.files)
}

pub fn basic_pitch_error(home: &Path, release: &basic_pitch::Release) -> Option<String> {
    model_error(&basic_pitch::release_dir(home, release), release.files)
}

pub fn rosvot_error(home: &Path, release: &rosvot::Release) -> Option<String> {
    model_error(&rosvot::release_dir(home, release), release.files)
}

pub fn beat_this_error(home: &Path, release: &beat_this::Release) -> Option<String> {
    model_error(&beat_this::release_dir(home, release), release.files)
}

pub fn piano_error(home: &Path, release: &mobimml_piano::Release) -> Option<String> {
    model_error(
        &mobimml_piano::release_dir(home, release),
        &[(release.filename, release.size, release.sha256)],
    )
}

pub fn muscriptor_error(
    home: &Path,
    variant: ossia_types::MuscriptorVariant,
    model: &muscriptor::Model,
) -> Option<String> {
    model_error(&muscriptor::release_dir(home, variant, model), model.files)
}

pub fn realesrgan_error(
    home: &Path,
    variant: RealEsrganVariant,
    release: &realesrgan::Release,
) -> Option<String> {
    let Some((name, size, hash)) = release.file(variant) else {
        return Some("unknown Real-ESRGAN model variant".into());
    };
    let Some(path) = realesrgan::release_path(home, release, variant) else {
        return Some("unknown Real-ESRGAN model path".into());
    };
    let Some(directory) = path.parent() else {
        return Some("invalid Real-ESRGAN model path".into());
    };
    model_error(directory, &[(name, size, hash)])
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
            muscriptor::installed_release(home, variant).is_some_and(|r| {
                is_update(Some(r.revision), muscriptor::model(variant).revision)
                    && muscriptor_error(home, variant, &r).is_none()
            }),
            "MuScriptor",
            Some(variant.id()),
            Key::AudioModelDescription,
            audio,
        );
    }
    add(
        beat_this::installed_release(home).is_some_and(|r| {
            is_update(Some(r.revision), beat_this::target().revision)
                && beat_this_error(home, r).is_none()
        }),
        "Beat This!",
        None,
        Key::BeatThisDescription,
        audio,
    );
    add(
        duet::installed_release(home).is_some_and(|r| {
            is_update(Some(r.revision), duet::target().revision) && duet_error(home, r).is_none()
        }),
        "DuET",
        None,
        Key::DuetDescription,
        audio,
    );
    add(
        dettato::installed_release(home).is_some_and(|r| {
            is_update(Some(r.revision), dettato::target().revision)
                && dettato_error(home, r).is_none()
        }),
        "Dettato",
        None,
        Key::DettatoDescription,
        audio,
    );
    add(
        scnet::installed_release(home).is_some_and(|r| {
            is_update(Some(r.revision), scnet::target().revision) && scnet_error(home, r).is_none()
        }),
        "SCNet",
        None,
        Key::ScnetDescription,
        audio,
    );
    add(
        transkun::installed_release(home).is_some_and(|r| {
            is_update(Some(r.revision), transkun::target().revision)
                && transkun_error(home, r).is_none()
        }),
        "Transkun",
        None,
        Key::TranskunDescription,
        audio,
    );
    add(
        basic_pitch::installed_release(home).is_some_and(|r| {
            is_update(Some(r.revision), basic_pitch::target().revision)
                && basic_pitch_error(home, r).is_none()
        }),
        "Basic Pitch",
        None,
        Key::BasicPitchDescription,
        audio,
    );
    add(
        rosvot::installed_release(home).is_some_and(|r| {
            is_update(Some(r.revision), rosvot::target().revision)
                && rosvot_error(home, r).is_none()
        }),
        "ROSVOT",
        None,
        Key::RosvotDescription,
        audio,
    );
    add(
        mobimml_piano::installed_release(home).is_some_and(|r| {
            is_update(Some(r.revision), mobimml_piano::target().revision)
                && piano_error(home, r).is_none()
        }),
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
            realesrgan::installed_release(home, variant).is_some_and(|r| {
                is_update(Some(r.revision), realesrgan::target().revision)
                    && realesrgan_error(home, variant, r).is_none()
            }),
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
        homr_update_available(home, homr::installed_release(home), homr::target()),
        "homr",
        None,
        Key::HomrDescription,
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
