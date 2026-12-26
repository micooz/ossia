//! Website activation is accepted only as a standalone OS argument or macOS Opened event.
mod receiver;

use crate::{config, preferences, storage, window, Management};
use clap::Parser;
use ossia_backend::{cli, ipc, server, AppError, DocumentId, ErrorCode, Result, UiLanguage};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    ffi::OsString,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{Emitter, Manager, Url};

const MAX_BYTES: usize = 32 * 1024 * 1024;
// Leave room for IPC framing below the 64 MiB frame limit.
const MAX_FILE_BYTES: usize = 56 * 1024 * 1024;
// Deflate can add framing overhead to incompressible inputs.
const MAX_COMPRESSED_BYTES: usize = MAX_FILE_BYTES + 1024 * 1024;
const EXTENSION: &str = "ossia";

#[derive(Default)]
pub(crate) struct Bridge {
    selection: Mutex<Option<DocumentId>>,
    receiver: receiver::Receiver,
}

impl Bridge {
    pub(crate) fn take_selection(&self) -> Option<DocumentId> {
        self.selection.lock().unwrap().take()
    }
}

fn package_path(path: &Path) -> bool {
    path.is_absolute()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(EXTENSION))
}

fn argument(mut args: impl Iterator<Item = OsString>) -> Option<String> {
    let first = args.next()?;
    if args.next().is_some() {
        return None;
    }
    let path = Path::new(&first);
    if package_path(path) {
        return Url::from_file_path(path).ok().map(String::from);
    }
    let url = first.to_str()?;
    url.starts_with("ossia://").then(|| url.to_owned())
}

pub(super) fn launch_argument() -> Option<String> {
    argument(std::env::args_os().skip(1))
}

/// A deep link or an import package selects the GUI with its normal library.
pub fn desktop_arguments() -> cli::Args {
    if launch_argument().is_some() {
        cli::Args::parse_from(["ossia"])
    } else {
        cli::arguments()
    }
}

// Never replay an import or pass a private session token into an update installer.
pub(crate) fn relaunch_arguments() -> impl Iterator<Item = OsString> {
    std::env::args_os().skip(if launch_argument().is_some() { 2 } else { 1 })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    v: u32,
    slug: String,
    revision: String,
    snapshot: Value,
    embedded: Option<Value>,
}

fn valid_score(slug: &str, revision: &str) -> bool {
    slug.len() <= 128
        && slug.split('-').all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
        && revision.len() == 64
        && revision
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

impl Package {
    // The browser must never be able to submit code through the loopback listener.
    fn decode(bytes: &[u8]) -> Result<Self> {
        Self::decode_payload(bytes, false)
    }

    // Accept one complete gzip member only. Bound expansion independently of the trailer.
    fn decode_file(bytes: &[u8], limit: usize) -> Result<Self> {
        let mut decoder = flate2::bufread::GzDecoder::new(bytes);
        let mut payload = Vec::new();
        decoder
            .by_ref()
            .take(limit as u64 + 1)
            .read_to_end(&mut payload)
            .map_err(|_| AppError::invalid("invalid compressed Ossia file"))?;
        if payload.len() > limit || !decoder.into_inner().is_empty() {
            return Err(AppError::invalid(
                "oversized Ossia file or unexpected trailing data",
            ));
        }
        Self::decode_payload(&payload, true)
    }

    fn decode_payload(bytes: &[u8], offline: bool) -> Result<Self> {
        let package: Self = serde_json::from_slice(bytes)
            .map_err(|_| AppError::invalid("invalid Ossia import package"))?;
        if package.v != 1 {
            return Err(AppError::unsupported("unsupported Ossia import version"));
        }
        if !valid_score(&package.slug, &package.revision)
            || !package.snapshot.is_object()
            || (!offline && package.embedded.is_some())
            || (offline
                && !package
                    .embedded
                    .as_ref()
                    .is_some_and(|file| file["ly"].is_string()))
        {
            return Err(AppError::invalid("invalid Ossia import data"));
        }
        Ok(package)
    }

    fn read(path: PathBuf) -> Result<Self> {
        if !package_path(&path) || !path.symlink_metadata().map_err(storage)?.is_file() {
            return Err(AppError::invalid("expected an .ossia file"));
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(storage)?
            .take((MAX_COMPRESSED_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(storage)?;
        if bytes.len() > MAX_COMPRESSED_BYTES {
            return Err(AppError::invalid("compressed Ossia file exceeds 57 MiB"));
        }
        Self::decode_file(&bytes, MAX_FILE_BYTES)
    }
}

async fn backend(app: &tauri::AppHandle) -> Result<String> {
    let state = app.state::<Management>();
    let config = config(&state)?;
    let _guard = state.runtime_lock.lock().await;
    if state.quit.stopping() {
        return Err(AppError::invalid("Ossia is stopping"));
    }
    let executable = std::env::current_exe().map_err(storage)?;
    let discovery = server::ensure_runtime_owned(&config, &executable, std::process::id()).await?;
    Ok(discovery.endpoint)
}

fn reveal(app: &tauri::AppHandle, document: DocumentId) -> Result<()> {
    *app.state::<Bridge>().selection.lock().unwrap() = Some(document);
    window::show(app)?;
    // The webview may still be starting. Its subscription also drains the pending selection.
    app.emit_to(window::LABEL, "website-score-ready", ())
        .map_err(storage)
}

async fn import(app: &tauri::AppHandle, endpoint: &str, package: Package) -> Result<()> {
    let result = ipc::call(
        endpoint,
        "website.import",
        json!({
            "slug":package.slug, "revision":package.revision, "snapshot":package.snapshot, "embedded":package.embedded
        }),
    )
    .await?;
    reveal(
        app,
        serde_json::from_value(result["documentId"].clone()).map_err(storage)?,
    )
}

fn language(app: &tauri::AppHandle) -> UiLanguage {
    config(&app.state::<Management>())
        .and_then(|c| ossia_backend::preferences::load(&c.home))
        .map(|p| preferences::language(&p))
        .unwrap_or_else(|_| preferences::system_language())
}

// A digest inside a local file can detect corruption but cannot authenticate its author.
async fn confirm_source(lang: UiLanguage, slug: &str) -> bool {
    let (title,message)=match lang{
        UiLanguage::ZhCn=>("导入本地乐谱？",format!("这份文件包含 LilyPond 源谱，编译时可能运行代码。请仅在信任文件来源时继续。\n\n乐谱标识：{slug}")),
        UiLanguage::EnUs=>("Import local score?",format!("This file contains LilyPond source that may run code during compilation. Continue only if you trust the file’s origin.\n\nScore ID: {slug}")),
    };
    rfd::AsyncMessageDialog::new()
        .set_title(title)
        .set_description(message)
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show()
        .await
        == rfd::MessageDialogResult::Ok
}

async fn handle(app: &tauri::AppHandle, url: Url) -> Result<()> {
    if url.scheme() == "file" {
        if url.host_str().is_some() || url.query().is_some() || url.fragment().is_some() {
            return Err(AppError::invalid("expected a local import file"));
        }
        let path = url
            .to_file_path()
            .map_err(|_| AppError::invalid("invalid import path"))?;
        let package = tauri::async_runtime::spawn_blocking(move || Package::read(path))
            .await
            .map_err(storage)??;
        let endpoint = backend(app).await?;
        let lookup = ipc::call(&endpoint, "website.lookup", json!({"slug":package.slug})).await?;
        let existing: Option<DocumentId> =
            serde_json::from_value(lookup["documentId"].clone()).map_err(storage)?;
        if let Some(id) = existing {
            return reveal(app, id);
        }
        if !confirm_source(language(app), &package.slug).await {
            return Ok(());
        }
        return import(app, &endpoint, package).await;
    }
    let link = receiver::Link::parse(url)?;
    let endpoint = backend(app).await?;
    let lookup = ipc::call(&endpoint, "website.lookup", json!({"slug":link.slug})).await?;
    let existing: Option<DocumentId> =
        serde_json::from_value(lookup["documentId"].clone()).map_err(storage)?;
    let bridge = app.state::<Bridge>();
    match bridge.receiver.receive(link, existing.is_some()).await? {
        Some(receiver::Action::Reveal) => reveal(
            app,
            existing.ok_or_else(|| AppError::invalid("missing score"))?,
        ),
        Some(receiver::Action::Import(package, reply)) => {
            let result = import(app, &endpoint, package).await;
            let _ = reply.send(result.is_ok());
            result
        }
        None => Ok(()),
    }
}

fn guidance(code: ErrorCode, language: UiLanguage, file: bool) -> &'static str {
    let (zh, en) = match code {
        ErrorCode::RuntimeIncompatible | ErrorCode::UnsupportedSource => (
            "请退出 Ossia，安装或更新至最新版后重试。",
            "Quit Ossia, install or update to the latest version, then try again.",
        ),
        ErrorCode::Conflict | ErrorCode::InvalidInput | ErrorCode::InvalidRequest => (
            "请刷新官网乐谱页后重试，或重新下载乐谱文件包。",
            "Reload the score page and try again, or download a new score package.",
        ),
        ErrorCode::Forbidden => (
            "这份乐谱暂不支持导入。",
            "This score is unavailable for import.",
        ),
        ErrorCode::CompileFailed => (
            "乐谱编译失败。请更新至最新版 Ossia 后重试。",
            "The score could not be compiled. Update Ossia and try again.",
        ),
        _ if file => (
            "请检查本地乐谱库和文件是否可用，然后重新打开 .ossia 文件。",
            "Check the local library and reopen the .ossia file.",
        ),
        _ => (
            "请在官网乐谱页重试，或下载乐谱文件包后用 Ossia 打开。",
            "Try again on the score page, or download the score package and open it with Ossia.",
        ),
    };
    match language {
        UiLanguage::ZhCn => zh,
        UiLanguage::EnUs => en,
    }
}

pub(super) fn open(app: &tauri::AppHandle, raw: &str) {
    let Ok(url) = Url::parse(raw) else { return };
    if !matches!(url.scheme(), "ossia" | "file") {
        return;
    }
    let file = url.scheme() == "file";
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = handle(&app, url).await {
            let lang = language(&app);
            let title = match lang {
                UiLanguage::ZhCn => "无法导入乐谱",
                UiLanguage::EnUs => "Could not import score",
            };
            let message = format!("{}\n\n{}", guidance(error.code, lang, file), error.message);
            let _ = window::show(&app);
            rfd::AsyncMessageDialog::new()
                .set_title(title)
                .set_description(message)
                .set_level(rfd::MessageLevel::Error)
                .show()
                .await;
        }
    });
}

#[cfg(test)]
#[path = "../../tests/website/mod.rs"]
mod tests;
