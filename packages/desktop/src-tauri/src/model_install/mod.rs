pub(crate) mod audio_bundle;
pub(crate) mod audiveris_install;
mod audiveris_languages;
mod beat_this_install;
mod copisteria_install;
mod homr_install;
mod homr_provision;
mod mobimml_piano_install;
mod muscriptor_install;
mod realesrgan_install;

use crate::storage;
use ossia_backend::{AppError, ErrorCode, Result};
use serde_json::json;

pub(crate) fn ensure_update_backend(home: &std::path::Path) -> Result<()> {
    ossia_backend::model_lease::try_mutation(home, "upgrade-gate")
        .map_err(storage)?
        .ok_or_else(|| AppError {
            code: ErrorCode::RuntimeUnavailable,
            message: "An incompatible Ossia backend is running. Restart it after its current work finishes, then retry the model update".into(),
            detail: Some(json!({"reason": "model-backend-incompatible"})),
        })?;
    Ok(())
}

#[derive(Clone)]
pub(crate) struct Installers {
    pub(crate) audiveris: audiveris_install::AudiverisInstallManager,
    pub(crate) audiveris_languages: audiveris_languages::AudiverisLanguageManager,
    pub(crate) muscriptor: muscriptor_install::Manager,
    pub(crate) realesrgan: realesrgan_install::Manager,
    pub(crate) mobimml_piano: mobimml_piano_install::Manager,
    pub(crate) beat_this: beat_this_install::Manager,
    pub(crate) duet: audio_bundle::Manager,
    pub(crate) dettato: audio_bundle::Manager,
    pub(crate) scnet: audio_bundle::Manager,
    pub(crate) transkun: audio_bundle::Manager,
    pub(crate) basic_pitch: audio_bundle::Manager,
    pub(crate) rosvot: audio_bundle::Manager,
    pub(crate) copisteria: copisteria_install::Manager,
    pub(crate) homr: homr_install::Manager,
}

impl Default for Installers {
    fn default() -> Self {
        Self {
            audiveris: audiveris_install::AudiverisInstallManager::default(),
            audiveris_languages: audiveris_languages::AudiverisLanguageManager::default(),
            muscriptor: muscriptor_install::Manager::default(),
            realesrgan: realesrgan_install::Manager::default(),
            mobimml_piano: mobimml_piano_install::Manager::default(),
            beat_this: beat_this_install::Manager::default(),
            duet: audio_bundle::Manager::new(audio_bundle::Model::Duet),
            dettato: audio_bundle::Manager::new(audio_bundle::Model::Dettato),
            scnet: audio_bundle::Manager::new(audio_bundle::Model::Scnet),
            transkun: audio_bundle::Manager::new(audio_bundle::Model::Transkun),
            basic_pitch: audio_bundle::Manager::new(audio_bundle::Model::BasicPitch),
            rosvot: audio_bundle::Manager::new(audio_bundle::Model::Rosvot),
            copisteria: copisteria_install::Manager::default(),
            homr: homr_install::Manager::default(),
        }
    }
}

impl Installers {
    /// Start missing downloads for enabled models and clean up old installations.
    pub(crate) fn initialize(
        &self,
        home: &std::path::Path,
        preferences: &ossia_backend::UiPreferences,
    ) {
        if preferences.audiveris_enabled {
            self.audiveris.set_enabled(home.to_path_buf(), true);
        }
        self.audiveris.cleanup(home.to_path_buf());
        if preferences.muscriptor_enabled {
            for model in preferences.muscriptor_models() {
                if !ossia_backend::muscriptor::installed(home, model) {
                    self.muscriptor.reinstall(home.to_path_buf(), model);
                }
            }
        }
        for model in ossia_backend::muscriptor::VARIANTS {
            self.muscriptor.cleanup(home.to_path_buf(), model);
        }
        if preferences.realesrgan_enabled {
            for &model in &preferences.realesrgan_models {
                if !ossia_backend::realesrgan::installed(home, model) {
                    self.realesrgan.install(home.to_path_buf(), model);
                }
            }
        }
        for model in [
            ossia_types::RealEsrganVariant::Fp32,
            ossia_types::RealEsrganVariant::X4Fp32,
        ] {
            self.realesrgan.cleanup(home.to_path_buf(), model);
        }
        if preferences.mobimml_piano_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::mobimml_piano::installed(home)
        {
            self.mobimml_piano.install(home.to_path_buf());
        }
        self.mobimml_piano.cleanup(home.to_path_buf());
        if preferences.beat_this_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::beat_this::installed(home)
        {
            self.beat_this.install(home.to_path_buf());
        }
        self.beat_this.cleanup(home.to_path_buf());
        if preferences.duet_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::duet::installed(home)
        {
            self.duet.install(home.to_path_buf());
        }
        self.duet.cleanup(home.to_path_buf());
        if preferences.dettato_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::dettato::installed(home)
        {
            self.dettato.install(home.to_path_buf());
        }
        self.dettato.cleanup(home.to_path_buf());
        if preferences.scnet_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::scnet::installed(home)
        {
            self.scnet.install(home.to_path_buf());
        }
        self.scnet.cleanup(home.to_path_buf());
        if preferences.transkun_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::transkun::installed(home)
        {
            self.transkun.install(home.to_path_buf());
        }
        self.transkun.cleanup(home.to_path_buf());
        if preferences.basic_pitch_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::basic_pitch::installed(home)
        {
            self.basic_pitch.install(home.to_path_buf());
        }
        self.basic_pitch.cleanup(home.to_path_buf());
        if preferences.rosvot_enabled
            && ossia_backend::audio_models::supported()
            && !ossia_backend::rosvot::installed(home)
        {
            self.rosvot.install(home.to_path_buf());
        }
        self.rosvot.cleanup(home.to_path_buf());
        if preferences.copisteria_enabled
            && ossia_backend::copisteria::supported()
            && !ossia_backend::copisteria::installed(home)
        {
            self.copisteria.install(home.to_path_buf());
        }
        self.copisteria.cleanup(home.to_path_buf());
        if preferences.homr_enabled
            && ossia_backend::homr::supported()
            && !ossia_backend::homr::installed(home)
        {
            self.homr.install(home.to_path_buf());
        }
        self.homr.cleanup(home.to_path_buf());
        for &language in &preferences.audiveris_languages {
            self.audiveris_languages
                .set_enabled(home.to_path_buf(), language, true);
        }
    }
}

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

async fn download(
    asset: crate::transfer::Asset<'_>,
    request: reqwest::RequestBuilder,
    output: impl std::io::Write,
    cancelled: &mut tokio::sync::watch::Receiver<bool>,
    progress: impl FnMut(u64) + Send,
) -> Result<()> {
    if *cancelled.borrow() {
        return Err(storage("Download cancelled"));
    }
    tokio::select! {
        biased;
        _ = cancelled.changed() => Err(storage("Download cancelled")),
        result = asset.download(request, output, progress) => result.map_err(storage),
    }
}
