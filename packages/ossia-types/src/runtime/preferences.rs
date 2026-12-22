use crate::*;
use schemars::JsonSchema;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum UiTheme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
pub enum UiLanguage {
    #[serde(rename = "en-US")]
    #[default]
    EnUs,
    #[serde(rename = "zh-CN")]
    ZhCn,
}

impl UiLanguage {
    pub fn from_locale(locale: &str) -> Option<Self> {
        let primary = locale
            .split(['-', '_'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match primary.as_str() {
            "en" => Some(Self::EnUs),
            "zh" => Some(Self::ZhCn),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnUs => "en-US",
            Self::ZhCn => "zh-CN",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TrayClickAction {
    Menu,
    #[default]
    Window,
}

impl TrayClickAction {
    pub fn effective(self) -> Self {
        if cfg!(target_os = "linux") {
            Self::Menu
        } else {
            self
        }
    }
}

/// Initial management window behavior when the desktop application starts.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum StartupAction {
    #[default]
    Window,
    Tray,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UiPreferences {
    pub theme: UiTheme,
    pub language: Option<UiLanguage>,
    pub tray_click_action: TrayClickAction,
    #[serde(default)]
    pub startup_action: StartupAction,
    #[serde(default)]
    pub storage_cache_limit: StorageCacheLimit,
    #[serde(default = "default_storage_auto_cleanup")]
    pub storage_auto_cleanup: bool,
    #[serde(default)]
    pub lan_access: bool,
    /// Permit sending and receiving full score copies across devices.
    #[serde(default)]
    pub allow_lan_score_copy: bool,
    #[serde(default = "default_auto_download")]
    pub auto_download: bool,
    #[serde(default = "legacy_update_source")]
    pub update_source: UpdateSource,
    #[serde(default)]
    pub update_channel: UpdateChannelPreference,
    /// Persisted only; management UI receives a masked snapshot.
    #[ts(skip)]
    #[serde(default)]
    pub github_token: Option<String>,
    #[serde(default)]
    pub ossia_omr_provider: OssiaOmrProvider,
    /// User intent to enable local Audiveris; this does not indicate service availability.
    #[serde(default)]
    pub audiveris_enabled: bool,
    /// User intent to enable local Copisteria OMR.
    #[serde(default)]
    pub copisteria_enabled: bool,
    /// User intent to enable local homr OMR.
    #[serde(default)]
    pub homr_enabled: bool,
    /// Whether local MuScriptor audio transcription is enabled.
    #[serde(default)]
    pub muscriptor_enabled: bool,
    /// Enabled models.
    #[serde(default)]
    pub muscriptor_models: Option<Vec<crate::MuscriptorVariant>>,
    /// Whether Real-ESRGAN image enhancement is enabled.
    #[serde(default)]
    pub realesrgan_enabled: bool,
    /// Enabled Real-ESRGAN model variants.
    #[serde(default, deserialize_with = "deserialize_realesrgan_models")]
    pub realesrgan_models: Vec<crate::RealEsrganVariant>,
    /// Whether local piano transcription is enabled.
    #[serde(default)]
    pub mobimml_piano_enabled: bool,
    /// Optional banks enabled for score playback and export.
    #[serde(default)]
    #[ts(skip)]
    pub enabled_sounds: Vec<SampleInstrument>,
    /// Whether the local Beat This! beat detector is enabled.
    #[serde(default)]
    pub beat_this_enabled: bool,
    /// Whether local DuET score interpretation is enabled.
    #[serde(default)]
    pub duet_enabled: bool,
    /// Enable automatic multi-instrument transcription with Dettato.
    #[serde(default)]
    pub dettato_enabled: bool,
    /// Enable local 4-stem audio source separation with SCNet.
    #[serde(default)]
    pub scnet_enabled: bool,
    /// Enable local solo piano transcription with Transkun v2.
    #[serde(default)]
    pub transkun_enabled: bool,
    /// Enable local lightweight general-purpose audio transcription with Basic Pitch.
    #[serde(default)]
    pub basic_pitch_enabled: bool,
    /// Enable local singing voice melody transcription with ROSVOT.
    #[serde(default)]
    pub rosvot_enabled: bool,
    #[serde(default)]
    pub audiveris_languages: Vec<AudiverisLanguage>,
    /// None denotes preferences saved before the explicit OMR switch existed.
    #[serde(default)]
    pub ossia_omr_enabled: Option<bool>,
    /// Custom OMR server address; unused by the built-in Ossia OMR service.
    #[serde(default)]
    pub ossia_omr_url: Option<String>,
    /// Persisted only; management UI receives a masked snapshot.
    #[ts(skip)]
    #[serde(default)]
    pub ossia_omr_token: Option<String>,
    /// Persisted only; management UI receives a masked snapshot.
    #[ts(skip)]
    #[serde(default)]
    pub ossia_omr_custom_token: Option<String>,
}

fn default_storage_auto_cleanup() -> bool {
    true
}

fn legacy_update_source() -> UpdateSource {
    UpdateSource::Ossia
}

fn default_auto_download() -> bool {
    true
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            theme: UiTheme::System,
            language: None,
            tray_click_action: TrayClickAction::Window,
            startup_action: StartupAction::Window,
            storage_cache_limit: StorageCacheLimit::Gib1,
            storage_auto_cleanup: true,
            lan_access: false,
            allow_lan_score_copy: false,
            auto_download: true,
            update_source: UpdateSource::Github,
            update_channel: UpdateChannelPreference::Auto,
            github_token: None,
            ossia_omr_provider: OssiaOmrProvider::Custom,
            audiveris_enabled: false,
            copisteria_enabled: false,
            homr_enabled: false,
            muscriptor_enabled: false,
            muscriptor_models: Some(Vec::new()),
            realesrgan_enabled: false,
            realesrgan_models: Vec::new(),
            mobimml_piano_enabled: false,
            enabled_sounds: Vec::new(),
            beat_this_enabled: false,
            duet_enabled: false,
            dettato_enabled: false,
            scnet_enabled: false,
            transkun_enabled: false,
            basic_pitch_enabled: false,
            rosvot_enabled: false,
            audiveris_languages: Vec::new(),
            ossia_omr_enabled: Some(false),
            ossia_omr_url: None,
            ossia_omr_token: None,
            ossia_omr_custom_token: None,
        }
    }
}

impl UiPreferences {
    /// Resolve enabled models from the saved selection.
    pub fn muscriptor_models(&self) -> Vec<crate::MuscriptorVariant> {
        self.muscriptor_models
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|model| *model != crate::MuscriptorVariant::MediumInt4)
            .collect()
    }

    /// Resolve OMR state for both current and legacy preferences.
    pub fn ossia_omr_enabled(&self) -> bool {
        self.ossia_omr_enabled.unwrap_or(
            self.ossia_omr_provider == OssiaOmrProvider::Custom || self.ossia_omr_token.is_some(),
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ManagementPreferences {
    pub theme: UiTheme,
    pub language: Option<UiLanguage>,
    pub tray_click_action: TrayClickAction,
    pub startup_action: StartupAction,
    pub tray_click_action_editable: bool,
    pub storage_cache_limit: StorageCacheLimit,
    pub storage_auto_cleanup: bool,
    pub lan_access: bool,
    /// Permit sending and receiving full score copies across devices.
    #[serde(default)]
    pub allow_lan_score_copy: bool,
    pub auto_download: bool,
    pub update_channel: UpdateChannel,
    pub update_channel_preference: UpdateChannelPreference,
    pub update_source: UpdateSource,
    pub github_token_masked: Option<String>,
    pub ossia_omr_provider: OssiaOmrProvider,
    /// User intent to enable local Audiveris, independently of installation or readiness.
    pub audiveris_enabled: bool,
    pub ossia_omr_enabled: bool,
    pub ossia_omr_official_url: String,
    pub ossia_omr_url: Option<String>,
    pub ossia_omr_token_masked: Option<String>,
    pub ossia_omr_custom_token_masked: Option<String>,
    pub launch_at_login: bool,
    pub launch_at_login_editable: bool,
    pub app_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManagementPreferencesChange {
    #[serde(default)]
    #[ts(optional)]
    pub theme: Option<UiTheme>,
    #[serde(default)]
    #[ts(optional)]
    pub language: Option<UiLanguage>,
    #[serde(default)]
    #[ts(optional)]
    pub tray_click_action: Option<TrayClickAction>,
    #[serde(default)]
    #[ts(optional)]
    pub startup_action: Option<StartupAction>,
    #[serde(default)]
    #[ts(optional)]
    pub storage_cache_limit: Option<StorageCacheLimit>,
    #[serde(default)]
    #[ts(optional)]
    pub storage_auto_cleanup: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    pub lan_access: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    pub allow_lan_score_copy: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    pub auto_download: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    pub update_channel: Option<UpdateChannelPreference>,
    #[serde(default)]
    #[ts(optional)]
    pub update_source: Option<UpdateSource>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ManagementSnapshot {
    pub home: String,
    pub engine_root: String,
    pub runtime: Option<RuntimeInfo>,
    pub error: Option<AppError>,
}

fn deserialize_realesrgan_models<'de, D>(
    deserializer: D,
) -> Result<Vec<crate::RealEsrganVariant>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    Vec::<String>::deserialize(deserializer)?
        .into_iter()
        .filter_map(|value| match value.as_str() {
            "fp32" => Some(Ok(crate::RealEsrganVariant::Fp32)),
            "x4-fp32" => Some(Ok(crate::RealEsrganVariant::X4Fp32)),
            "fp16" => None,
            _ => Some(Err(D::Error::custom(format!(
                "unknown Real-ESRGAN variant: {value}"
            )))),
        })
        .collect()
}
