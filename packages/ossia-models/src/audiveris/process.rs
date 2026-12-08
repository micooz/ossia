use crate::Result;
use ossia_types::{AppError, Diagnostic, ErrorCode, Severity};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct ProcessConfig {
    pub audiveris_bin: PathBuf,
    pub tessdata_dir: PathBuf,
    pub languages: Vec<String>,
    pub max_job_seconds: u64,
    pub log_limit_bytes: u64,
    /// Keep process logs inside the temporary job directory.
    pub temporary_log: bool,
}

pub fn run(
    job_dir: &Path,
    input: &Path,
    config: &ProcessConfig,
    check: &dyn Fn() -> Result<()>,
) -> Result<Vec<Diagnostic>> {
    let output = job_dir.join("out");
    let home = job_dir.join("home");
    let xdg = job_dir.join("config");
    let cache = job_dir.join("cache");
    let temporary = job_dir.join("tmp");
    for directory in [&output, &home, &xdg, &cache, &temporary] {
        fs::create_dir_all(directory).map_err(storage)?;
    }
    let home_root = job_dir
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| storage("invalid OMR job directory"))?;
    let log_dir = if config.temporary_log {
        job_dir.to_path_buf()
    } else {
        home_root.join("logs")
    };
    fs::create_dir_all(&log_dir).map_err(storage)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&log_dir, fs::Permissions::from_mode(0o700)).map_err(storage)?;
    }
    let log_path = log_dir.join(format!(
        "omr-{}.log",
        job_dir
            .file_name()
            .ok_or_else(|| storage("invalid OMR job directory"))?
            .to_string_lossy()
    ));
    let log = File::create(&log_path).map_err(storage)?;
    let language = format!(
        "org.audiveris.omr.text.Language.defaultSpecification={}",
        config.languages.join("+")
    );
    let mut command = Command::new(&config.audiveris_bin);
    command
        .arg("-batch")
        .arg("-transcribe")
        .arg("-export")
        .arg("-save")
        .arg("-swap")
        .arg("-constant")
        .arg("org.audiveris.omr.sheet.BookManager.useCompression=false")
        .arg("-constant")
        .arg("org.audiveris.omr.sheet.BookManager.useOpus=false")
        .arg("-constant")
        .arg("org.audiveris.omr.sheet.BookManager.useSeparateBookFolders=false")
        .args(if config.languages.is_empty() {
            vec![]
        } else {
            vec!["-constant".to_string(), language]
        })
        .arg("-output")
        .arg(&output)
        .arg("--")
        .arg(input)
        .current_dir(job_dir)
        .env("HOME", &home)
        .env("APPDATA", &xdg)
        .env("LOCALAPPDATA", &cache)
        .env("XDG_CONFIG_HOME", &xdg)
        .env("XDG_CACHE_HOME", &cache)
        .env("TESSDATA_PREFIX", &config.tessdata_dir)
        .env("TMPDIR", &temporary)
        .env("TMP", &temporary)
        .env("TEMP", &temporary)
        .env("LANG", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(storage)?)
        .stderr(log);
    // Windows shell folder lookup requires the real user profile.
    #[cfg(not(windows))]
    command.env("USERPROFILE", &home);
    #[cfg(target_os = "macos")]
    {
        let mut options = std::env::var_os("JAVA_TOOL_OPTIONS").unwrap_or_default();
        options.push(" -Djava.awt.headless=true");
        command.env("JAVA_TOOL_OPTIONS", options);
    }
    let mut tree = ossia_process::ProcessTree::spawn(&mut command).map_err(|error| AppError {
        code: ErrorCode::CompileFailed,
        message: "cannot start Audiveris".into(),
        detail: Some(serde_json::json!({"reason": "omr-spawn", "error": error.to_string()})),
    })?;
    let deadline = Instant::now() + Duration::from_secs(config.max_job_seconds);
    let status = loop {
        if let Err(error) = check() {
            tree.terminate();
            return Err(error);
        }
        if Instant::now() >= deadline {
            tree.terminate();
            return Err(failure(
                "omr-timeout",
                &format!(
                    "Audiveris exceeded the {} second job limit",
                    config.max_job_seconds
                ),
            ));
        }
        if fs::metadata(&log_path).map_err(storage)?.len() > config.log_limit_bytes {
            tree.terminate();
            return Err(failure(
                "omr-log-limit",
                "Audiveris log exceeded the configured limit",
            ));
        }
        if let Some(status) = tree.try_wait().map_err(storage)? {
            break status;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    tree.terminate();
    let mut bytes = fs::read(&log_path).map_err(storage)?;
    bytes.truncate(config.log_limit_bytes as usize);
    let log = String::from_utf8_lossy(&bytes);
    let diagnostics = diagnostics(&log, job_dir);
    if !status.success() {
        return Err(AppError {
            code: ErrorCode::CompileFailed,
            message: "Audiveris failed to transcribe the input".into(),
            detail: Some(serde_json::json!({
                "reason": "omr-process",
                "exitCode": status.code(),
                "diagnostics": diagnostics,
            })),
        });
    }
    Ok(diagnostics)
}

fn diagnostics(log: &str, job_dir: &Path) -> Vec<Diagnostic> {
    let home = job_dir.parent().and_then(Path::parent).unwrap_or(job_dir);
    let job = job_dir.to_string_lossy();
    let home = home.to_string_lossy();
    let mut messages = BTreeSet::new();
    for line in log.lines() {
        let lower = line.to_ascii_lowercase();
        if !(lower.contains("warn")
            || lower.contains("error")
            || lower.contains("exception")
            || lower.contains("failed"))
        {
            continue;
        }
        let message = redact(line, &job, &home);
        if !message.is_empty() {
            messages.insert(message.chars().take(4096).collect::<String>());
        }
        if messages.len() >= 64 {
            break;
        }
    }
    messages
        .into_iter()
        .map(|message| Diagnostic {
            severity: if ["error", "exception", "failed"]
                .iter()
                .any(|word| message.to_ascii_lowercase().contains(word))
            {
                Severity::Error
            } else {
                Severity::Warning
            },
            message,
            raw_position: None,
            position: None,
        })
        .collect()
}

fn redact(line: &str, job: &str, home: &str) -> String {
    line.replace(job, "<job>")
        .replace(home, "<omr-home>")
        .split_whitespace()
        .map(redact_absolute_token)
        .collect::<Vec<_>>()
        .join(" ")
}

fn redact_absolute_token(token: &str) -> String {
    let core = token.trim_matches(|character: char| {
        matches!(
            character,
            '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | ',' | ';' | ':' | '"' | '\''
        )
    });
    let absolute = core.starts_with('/')
        || core
            .as_bytes()
            .get(1)
            .is_some_and(|character| *character == b':')
            && core.as_bytes().first().is_some_and(u8::is_ascii_alphabetic);
    if absolute {
        token.replace(core, "<path>")
    } else {
        token.to_string()
    }
}

fn failure(reason: &str, message: &str) -> AppError {
    AppError {
        code: ErrorCode::CompileFailed,
        message: message.into(),
        detail: Some(serde_json::json!({"reason": reason})),
    }
}

fn storage(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

#[cfg(test)]
#[path = "../../tests/audiveris/process.rs"]
mod tests;
