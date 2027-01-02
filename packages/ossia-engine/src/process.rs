use crate::{failure, io_error};
use ossia_types::{AppError, ErrorCode, JobProgress};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tempfile::TempDir;

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Clone)]
pub struct RunContext {
    pub cancellation: Cancellation,
    /// Selected model service for this operation.
    pub model_service: Option<String>,
    /// Parameters for the selected audio transcription service.
    pub audio_options: Option<ossia_types::AudioOptions>,
    /// Per-operation optional banks. Standalone engine callers can supply a complete catalog instead.
    pub sound_banks: Option<std::collections::HashMap<&'static str, Result<PathBuf, &'static str>>>,
    /// Limit WAV output to the clipped playback timeline, including a short final fade.
    pub audio_excerpt: bool,
    /// Optional acoustic space for score WAV output.
    pub reverb: Option<ossia_types::Reverb>,
    /// Converter for MusicXML input and intermediates.
    pub musicxml_converter: Option<ossia_types::MusicXmlConverter>,
    /// Settings for converting MIDI to notation.
    pub midi_notation: Option<ossia_types::MidiNotation>,
    /// Title for a newly imported automatically notated score.
    pub notation_title: Option<String>,
    /// Installed Beat This! model directory resolved by the backend.
    pub beat_this_model_dir: Option<PathBuf>,
    /// Installed DuET model directory resolved by the backend.
    pub duet_model_dir: Option<PathBuf>,
    /// Fingerprint of the selected service configuration at submission.
    pub model_service_config: Option<ossia_types::ContentHash>,
    /// Deadline for the entire operation, including cache lock waits and all passes.
    deadline: Instant,
    started: Instant,
    progress: Arc<Mutex<Option<(JobProgress, Instant)>>>,
    stage: Arc<Mutex<Option<(String, Instant)>>>,
}
impl RunContext {
    pub fn new(timeout: Duration) -> Self {
        Self {
            cancellation: Cancellation::default(),
            model_service: None,
            audio_options: None,
            audio_excerpt: false,
            reverb: None,
            sound_banks: None,
            midi_notation: None,
            notation_title: None,
            beat_this_model_dir: None,
            duet_model_dir: None,
            musicxml_converter: None,
            model_service_config: None,
            deadline: Instant::now() + timeout,
            started: Instant::now(),
            progress: Arc::new(Mutex::new(None)),
            stage: Arc::new(Mutex::new(None)),
        }
    }
    /// Record elapsed time when a job enters a new execution stage.
    pub fn timing_stage(&self, phase: Option<&str>) {
        let now = Instant::now();
        let mut stage = self.stage.lock().unwrap_or_else(|e| e.into_inner());
        if stage
            .as_ref()
            .is_some_and(|(current, _)| Some(current.as_str()) == phase)
        {
            return;
        }
        if let Some((previous, started)) = stage.take() {
            let fields = serde_json::json!({"phase": previous, "durationMs": now.duration_since(started).as_millis() as u64}).to_string();
            tracing::info!(target: "ossia_diagnostics", event_name = "job.stage_finished", event_fields = fields.as_str());
        }
        *stage = phase.map(|name| (name.to_owned(), now));
    }

    /// Active timing stage, including work between visible progress updates.
    pub fn current_stage(&self) -> Option<String> {
        self.stage
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|(stage, _)| stage.clone())
    }

    /// Report a stage and optional stage-local counts, limiting frequent updates.
    pub fn report_progress(&self, phase: &str, counts: Option<(u32, u32)>) {
        self.timing_stage(Some(phase));
        let mut progress = self.progress.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let (completed, total) = counts.map_or((None, None), |(c, t)| (Some(c), Some(t)));
        let next = JobProgress {
            phase: phase.into(),
            completed,
            total,
            elapsed_ms: None,
            audio_transcription_reused: if phase == "reusing-audio-transcription" {
                Some(true)
            } else {
                progress
                    .as_ref()
                    .and_then(|(previous, _)| previous.audio_transcription_reused)
            },
        };
        if let Some((previous, at)) = progress.as_ref()
            && (previous == &next
                || (previous.phase == phase
                    && now.duration_since(*at) < Duration::from_millis(200)
                    && completed != total))
        {
            return;
        }
        *progress = Some((next, now));
    }

    /// Read the latest progress snapshot.
    pub fn progress(&self) -> Option<JobProgress> {
        self.progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|(p, _)| {
                let mut progress = p.clone();
                progress.elapsed_ms =
                    Some(self.started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64);
                progress
            })
    }

    pub fn check(&self) -> Result<(), AppError> {
        if self.cancellation.is_cancelled() {
            Err(AppError::new(
                ErrorCode::Cancelled,
                "engine operation cancelled",
            ))
        } else if Instant::now() >= self.deadline {
            Err(failure("timeout", "engine operation timed out"))
        } else {
            Ok(())
        }
    }
}
impl Default for RunContext {
    fn default() -> Self {
        Self::new(Duration::from_secs(180))
    }
}

pub(crate) struct Scratch(pub TempDir);
impl Scratch {
    pub fn new(root: &Path) -> Result<Self, AppError> {
        fs::create_dir_all(root).map_err(io_error)?;
        let dir = tempfile::Builder::new()
            .prefix("ossia-engine-")
            .tempdir_in(root)
            .map_err(io_error)?;
        for name in ["home", "cache", "tmp"] {
            fs::create_dir(dir.path().join(name)).map_err(io_error)?;
        }
        #[cfg(windows)]
        write_fontconfig(dir.path())?;
        Ok(Self(dir))
    }
    pub fn path(&self) -> &Path {
        self.0.path()
    }
    #[cfg(windows)]
    fn fontconfig(&self) -> PathBuf {
        self.path().join("fonts.conf")
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
}

pub(crate) struct Output {
    pub success: bool,
    pub log: String,
}

pub(crate) fn run(
    program: &Path,
    prefix: &[String],
    args: &[&str],
    scratch: &Scratch,
    log_root: Option<&Path>,
    context: &RunContext,
) -> Result<Output, AppError> {
    context.check()?;
    let tool = match program.file_stem().and_then(|name| name.to_str()) {
        Some("lilypond") => "lilypond",
        Some("musicxml2ly") => "musicxml2ly",
        _ => "engine-tool",
    };
    let started = Instant::now();
    let fields = serde_json::json!({"tool":tool}).to_string();
    tracing::debug!(target: "ossia_diagnostics", event_name = "engine.started", event_fields = fields.as_str());
    let mut builder = tempfile::Builder::new();
    builder.prefix("engine-").suffix(".log");
    let log_file = match log_root {
        Some(root) => builder
            .tempfile_in(root)
            .or_else(|_| builder.tempfile_in(scratch.path())),
        None => builder.tempfile_in(scratch.path()),
    }
    .map_err(io_error)?;
    let log_path = log_file.path();
    let log = log_file.reopen().map_err(io_error)?;
    let program = executable_path(program);
    let mut command = Command::new(&program);
    command
        .args(prefix)
        .args(args)
        .current_dir(scratch.path())
        .env("HOME", scratch.path().join("home"))
        .env("USERPROFILE", scratch.path().join("home"))
        .env("XDG_CACHE_HOME", scratch.path().join("cache"))
        .env("TMPDIR", scratch.path().join("tmp"))
        .env("TMP", scratch.path().join("tmp"))
        .env("TEMP", scratch.path().join("tmp"))
        .env("GUILE_AUTO_COMPILE", "0")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("LC_ALL", "C.UTF-8")
        .env("LANG", "C.UTF-8")
        .env_remove("GUILE_LOAD_PATH")
        .env_remove("GUILE_LOAD_COMPILED_PATH")
        .env_remove("PYTHONHOME")
        .env_remove("PYTHONPATH")
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(io_error)?)
        .stderr(log);
    if program.file_stem().is_some_and(|name| name == "gs") {
        command.env_remove("GS_OPTIONS").env_remove("GS_LIB");
    }
    #[cfg(windows)]
    {
        command.env("FONTCONFIG_FILE", scratch.fontconfig());
        configure_guile(
            &mut command,
            tool,
            windows_version::OsVersion::current(),
            windows_version::is_server(),
            std::env::var_os("GUILE_JIT_THRESHOLD").as_deref(),
        );
    }
    let mut tree = ossia_process::ProcessTree::spawn(&mut command).map_err(|_| {
        let fields = serde_json::json!({"tool":tool,"phase":"spawn"}).to_string();
        tracing::error!(target: "ossia_diagnostics", event_name = "engine.failed", event_fields = fields.as_str());
        failure("spawn", "cannot start engine tool")
    })?;
    loop {
        if let Err(error) = context.check() {
            let phase = if error.code == ErrorCode::Cancelled {
                "cancelled"
            } else {
                "timeout"
            };
            let fields = serde_json::json!({"tool":tool,"phase":phase,"errorCode":error.code,"durationMs":started.elapsed().as_millis() as u64}).to_string();
            tracing::warn!(target: "ossia_diagnostics", event_name = "engine.interrupted", event_fields = fields.as_str());
            return Err(error);
        }
        if fs::metadata(log_path).map_err(io_error)?.len() > 16 * 1024 * 1024 {
            let fields = serde_json::json!({"tool":tool,"phase":"output-limit"}).to_string();
            tracing::warn!(target: "ossia_diagnostics", event_name = "engine.failed", event_fields = fields.as_str());
            return Err(failure("output-limit", "engine log exceeded 16 MiB"));
        }
        if let Some(status) = tree.try_wait().map_err(io_error)? {
            let fields = serde_json::json!({"tool":tool,"success":status.success(),"exitCode":status.code(),"durationMs":started.elapsed().as_millis() as u64}).to_string();
            if status.success() {
                tracing::debug!(target: "ossia_diagnostics", event_name = "engine.finished", event_fields = fields.as_str());
            } else {
                tracing::warn!(target: "ossia_diagnostics", event_name = "engine.finished", event_fields = fields.as_str());
            }
            // A successful parent may still leave descendants holding files open.
            tree.terminate();
            let bytes = fs::read(log_path).map_err(io_error)?;
            return Ok(Output {
                success: status.success(),
                log: String::from_utf8_lossy(&bytes).into_owned(),
            });
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(windows)]
fn configure_guile(
    command: &mut Command,
    tool: &str,
    version: windows_version::OsVersion,
    server: bool,
    inherited_threshold: Option<&std::ffi::OsStr>,
) {
    // Avoid intermittent Guile crashes on 1809 without changing Server 2019
    // (the same build), other engine tools, or an explicit user setting.
    if tool == "lilypond"
        && !server
        && version == windows_version::OsVersion::new(10, 0, 0, 17763)
        && inherited_threshold.is_none()
    {
        command.env("GUILE_JIT_THRESHOLD", "-1");
    }
}

#[cfg(windows)]
fn write_fontconfig(root: &Path) -> Result<(), AppError> {
    let windows = std::env::var_os("WINDIR")
        .or_else(|| std::env::var_os("SystemRoot"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let mut directories = vec![windows.join("Fonts")];
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        directories.push(PathBuf::from(local).join("Microsoft/Windows/Fonts"));
    }
    let directories = directories
        .into_iter()
        .filter(|path| path.is_dir())
        .map(|path| {
            format!(
                "  <dir>{}</dir>\n",
                xml_escape(&path.to_string_lossy().replace('\\', "/"))
            )
        })
        .collect::<String>();
    let config = format!(
        "<?xml version=\"1.0\"?>\n\
         <!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n\
         <fontconfig>\n\
         {directories}  <cachedir prefix=\"xdg\">fontconfig</cachedir>\n\
         </fontconfig>\n"
    );
    fs::write(root.join("fonts.conf"), config).map_err(io_error)
}

#[cfg(windows)]
fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn executable_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = text.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    path.to_path_buf()
}

pub(crate) fn tool_path(root: &Path, relative: &str) -> Result<PathBuf, AppError> {
    let p = crate::cache::confined(root, relative)?;
    if !p.is_file() {
        return Err(failure("missing-tool", "engine tool is missing"));
    }
    Ok(p)
}

#[cfg(test)]
#[path = "../tests/process.rs"]
mod tests;
