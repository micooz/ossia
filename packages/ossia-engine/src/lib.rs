#![doc = include_str!("../README.md")]

mod audio;
mod cache;
mod compile;
mod convert;
mod diagnostics;
mod duet_notation;
mod musicxml;
mod musicxml_direct;
mod musicxml_overlap;
mod mxl;
mod ossia_notation;
mod pdf;
mod process;
mod raster;
mod resources;
mod source;
mod verify;

pub use audio::{render_sound_preview, render_wav};
pub use compile::render_options_hash;
pub use musicxml_direct::run_worker as run_musicxml_worker;
/// LilyPond version required by the bundled engine.
pub use ossia_convert_ly::TARGET as LILYPOND_VERSION;
pub use ossia_ly2xml::ExportResult as MusicXmlExport;
pub use ossia_notation::synthesize as render_beat_input;
pub use ossia_types::*;
pub use pdf::{overlay_pdf_drawing, protect_pdf, select_pdf_pages};
pub use process::{Cancellation, RunContext};

use process::{executable_path, run, tool_path, Scratch};
use resources::Target;
use serde::Serialize;
use std::path::{Path, PathBuf};

pub(crate) fn failure(reason: &str, message: &str) -> AppError {
    AppError {
        code: ErrorCode::CompileFailed,
        message: message.into(),
        detail: Some(serde_json::json!({"reason":reason})),
    }
}

pub(crate) fn io_error(error: std::io::Error) -> AppError {
    failure(
        &format!("io-{:?}", error.kind()),
        "engine resource or artifact I/O failed",
    )
}

/// Verified toolchain and directories used for engine operations.
#[derive(Clone, Debug)]
pub struct Engine {
    root: PathBuf,
    scratch_root: PathBuf,
    log_root: Option<PathBuf>,
    version: String,
    target: Target,
    audio_root: Option<PathBuf>,
}

/// Requested outputs and source links for a score compilation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompileOptions {
    pub formats: Vec<RenderFormat>,
    pub point_and_click: bool,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            formats: vec![RenderFormat::Svg],
            point_and_click: true,
        }
    }
}

/// Options for MusicXML conversion.
#[derive(Debug, Clone, Copy, Default)]
pub struct ConvertOptions {
    /// Discard imported page layout and break information.
    pub ignore_page_layout: bool,
    /// Let LilyPond infer beams when the recognition model does not supply them.
    pub infer_beaming: bool,
}

/// Return the engine lock target for the current platform.
pub fn host_target() -> Result<&'static str, AppError> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("darwin-arm64"),
        ("macos", "x86_64") => Ok("darwin-x86_64"),
        ("windows", "x86_64") => Ok("mingw-x86_64"),
        // Ubuntu CI runs score verification with the locked Linux engine.
        ("linux", "x86_64") => Ok("linux-x86_64"),
        _ => Err(AppError::new(
            ErrorCode::RuntimeIncompatible,
            "unsupported engine target",
        )),
    }
}

impl Engine {
    /// LilyPond version of the verified distribution.
    pub fn lilypond_version(&self) -> &str {
        &self.version
    }

    /// Configure the shared audio resource directory used for WAV export.
    pub fn with_audio_root(mut self, root: PathBuf) -> Self {
        self.audio_root = Some(root);
        self
    }

    /// Render audio using the configured shared resource directory.
    pub fn render_wav(
        &self,
        playback: &ScorePlayback,
        context: &RunContext,
    ) -> Result<Vec<u8>, AppError> {
        let root = self
            .audio_root
            .as_deref()
            .ok_or_else(|| AppError::invalid("audio resource directory is not configured"))?;
        audio::render_wav(playback, root, context)
    }

    /// `resources` is resolved by the executable/bundle owner, never from the process cwd.
    pub fn from_resources(
        resources: &Path,
        scratch_root: &Path,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        Ok(
            Self::verify(&resources.join("engine"), scratch_root, context)?
                .with_audio_root(resources.join("ui/audio")),
        )
    }

    /// Identifier of the verified engine build.
    pub fn build_id(&self) -> &str {
        &self.target.engine_build_id
    }

    fn run(
        &self,
        name: &str,
        args: &[&str],
        scratch: &Scratch,
        context: &RunContext,
    ) -> Result<process::Output, AppError> {
        let tool = &self.target.tools[name];
        let prefix: Vec<_> = tool
            .args
            .iter()
            .map(|arg| {
                cache::confined(&self.root, arg)
                    .map(|p| executable_path(&p).to_string_lossy().into_owned())
            })
            .collect::<Result<_, _>>()?;
        run(
            &tool_path(&self.root, &tool.program)?,
            &prefix,
            args,
            scratch,
            self.log_root.as_deref(),
            context,
        )
    }
}
