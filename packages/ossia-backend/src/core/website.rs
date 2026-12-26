//! Import published scores from verified publications or confirmed offline packages.
use super::*;
use ossia_library::WebsiteImport;
use serde::Deserialize;
use std::{io::Read, time::Duration};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lookup {
    slug: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    slug: String,
    revision: ContentHash,
    snapshot: Value,
    embedded: Option<Embedded>,
}

/// Supplied by the desktop or local library after accepting the offline file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Embedded {
    ly: String,
    title: Localized,
    instruments: std::collections::BTreeMap<String, SampleInstrument>,
}

#[derive(Deserialize)]
struct Localized {
    zh: String,
    en: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    source: String,
    source_hash: ContentHash,
    #[serde(default)]
    instruments: std::collections::BTreeMap<String, SampleInstrument>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    schema_version: u32,
    slug: String,
    revision: ContentHash,
    title: Localized,
    import: Option<Source>,
}

fn check_slug(slug: &str) -> Result<()> {
    if slug.len() > 128
        || slug.split('-').any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
    {
        return Err(invalid("invalid published score identifier"));
    }
    Ok(())
}

fn unavailable(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::RuntimeUnavailable, error.to_string())
}

#[cfg(all(debug_assertions, any(target_os = "macos", windows)))]
fn development_root(home: &Path) -> Option<&'static Path> {
    // The same backend may be started by the CLI, dev server or Finder.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2)?;
    // Windows canonicalizes the runtime directory with a verbatim prefix.
    // Resolve the checkout only, never follow a library symlink into another home.
    let checkout = root.canonicalize().ok()?;
    (path_text(home) == path_text(checkout.join(".ossia"))).then_some(root)
}

#[cfg(all(debug_assertions, any(target_os = "macos", windows)))]
fn development_file(root: &Path, slug: &str, file: &str, max: u64) -> Result<Vec<u8>> {
    check_slug(slug)?;
    if !matches!(file, "manifest.json" | "score.ly") {
        return Err(invalid("invalid publication asset"));
    }
    let path = root.join("website/public/scores").join(slug).join(file);
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(unavailable)?
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(unavailable)?;
    if bytes.is_empty() || bytes.len() as u64 > max {
        return Err(invalid("invalid published score size"));
    }
    Ok(bytes)
}

fn download(
    client: &reqwest::blocking::Client,
    slug: &str,
    file: &str,
    max: u64,
) -> Result<Vec<u8>> {
    let response = client
        .get(format!("https://ossia.apporz.com/scores/{slug}/{file}"))
        .send()
        .map_err(unavailable)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(unavailable(format!(
            "Cannot fetch published {file}: {}",
            response.status()
        )));
    }
    let mut bytes = Vec::new();
    response
        .take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(unavailable)?;
    if bytes.is_empty() || bytes.len() as u64 > max {
        return Err(invalid("invalid published score size"));
    }
    Ok(bytes)
}

/// Serialize competing attempts for one score without blocking unrelated launches.
#[derive(Default)]
pub(super) struct Imports(Mutex<HashMap<String, std::sync::Weak<Mutex<()>>>>);

impl Imports {
    fn for_score(&self, slug: &str) -> Result<Arc<Mutex<()>>> {
        let mut entries = self.0.lock().map_err(storage)?;
        entries.retain(|_, lock| lock.strong_count() != 0);
        if let Some(lock) = entries.get(slug).and_then(std::sync::Weak::upgrade) {
            return Ok(lock);
        }
        let lock = Arc::new(Mutex::new(()));
        entries.insert(slug.to_owned(), Arc::downgrade(&lock));
        Ok(lock)
    }
}

impl Runtime {
    pub(super) fn restore_website_snapshot(
        &self,
        document: DocumentId,
        snapshot: Value,
    ) -> Result<()> {
        self.import_score_memory(document, snapshot)?;
        self.library.finish_website_import(document)
    }

    // Recover a crash after document publication but before the memory transaction.
    fn website_existing(&self, slug: &str) -> Result<Option<DocumentId>> {
        let Some(copy) = self.library.website_document(slug)? else {
            return Ok(None);
        };
        if let Some(snapshot) = copy.pending {
            self.restore_website_snapshot(copy.id, snapshot)?;
        }
        Ok(Some(copy.id))
    }

    pub(crate) fn website_lookup(&self, request: Lookup) -> Result<Value> {
        check_slug(&request.slug)?;
        let lock = self.website_imports.for_score(&request.slug)?;
        let _guard = lock.lock().map_err(storage)?;
        Ok(json!({"documentId": self.website_existing(&request.slug)?}))
    }

    pub(crate) fn website_import(&self, request: Request) -> Result<Value> {
        self.import_published(request, |slug, file, limit| {
            // Never accept a source path or server from a link or browser.
            #[cfg(all(debug_assertions, any(target_os = "macos", windows)))]
            if let Some(root) = development_root(self.library.home()) {
                return development_file(root, slug, file, limit);
            }
            let client = reqwest::blocking::Client::builder()
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(20))
                .build()
                .map_err(unavailable)?;
            download(&client, slug, file, limit)
        })
    }

    fn import_published(
        &self,
        request: Request,
        fetch: impl Fn(&str, &str, u64) -> Result<Vec<u8>>,
    ) -> Result<Value> {
        let Request {
            slug,
            revision,
            snapshot,
            embedded,
        } = request;
        check_slug(&slug)?;
        self.available()?;
        let lock = self.website_imports.for_score(&slug)?;
        let _guard = lock.lock().map_err(storage)?;
        if let Some(id) = self.website_existing(&slug)? {
            return Ok(json!({"documentId":id,"existing":true}));
        }
        Self::validate_import_memory(&snapshot)?;
        let (bytes, title, instruments) = if let Some(file) = embedded {
            let bytes = file.ly.into_bytes();
            if bytes.is_empty()
                || bytes.len() > 16 * 1024 * 1024
                || bytes.contains(&0)
                || snapshot["sourceHash"].as_str() != Some(ContentHash::of(&bytes).as_str())
                || file.title.zh.trim().is_empty()
                || file.title.en.trim().is_empty()
            {
                return Err(invalid("invalid embedded score or source digest"));
            }
            (bytes, file.title, file.instruments)
        } else {
            let manifest: Manifest =
                serde_json::from_slice(&fetch(&slug, "manifest.json", 2 * 1024 * 1024)?)
                    .map_err(|_| invalid("invalid website score manifest"))?;
            if manifest.schema_version != 1
                || manifest.slug != slug
                || manifest.revision != revision
            {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "published score changed; reload the score page",
                ));
            }
            let source = manifest
                .import
                .filter(|s| s.source == "score.ly")
                .ok_or_else(|| {
                    AppError::new(ErrorCode::Forbidden, "score unavailable for import")
                })?;
            if snapshot["sourceHash"]
                .as_str()
                .is_some_and(|hash| hash != source.source_hash.as_str())
            {
                return Err(invalid("practice snapshot belongs to a different source"));
            }
            let bytes = fetch(&slug, "score.ly", 16 * 1024 * 1024)?;
            if ContentHash::of(&bytes) != source.source_hash || std::str::from_utf8(&bytes).is_err()
            {
                return Err(invalid("website source failed integrity check"));
            }
            (bytes, manifest.title, source.instruments)
        };
        let title = match self.ui_language() {
            Some(UiLanguage::ZhCn) => title.zh,
            _ => title.en,
        };
        let args = ImportArgs {
            title: Some(title),
            path: "score.ly".into(),
            format: Some(InputFormat::Ly),
            musicxml_converter: None,
            midi_notation: None,
            audio_options: None,
            model_service: None,
            confirmation: None,
            author: Some("Ossia".into()),
            expect: None,
            reference: None,
            wait_ms: Some(0),
        };
        let origin = WebsiteImport {
            slug: slug.clone(),
            revision,
            snapshot,
            settings: ScoreSettings {
                revision: 0,
                instruments,
            },
        };
        let id = self
            .enqueue_import(args, bytes, Some(Box::new(origin)))?
            .job_id;
        for _ in 0..4 {
            let job = self.wait_for_job(id, Some(30000))?;
            if matches!(job.state, JobState::Queued | JobState::Running) {
                continue;
            }
            if let Some(error) = job.error {
                return Err(error);
            }
            if job.state != JobState::Done {
                return Err(AppError::new(
                    ErrorCode::Cancelled,
                    "website import interrupted",
                ));
            }
            let document = self.website_existing(&slug)?.ok_or_else(|| {
                AppError::new(
                    ErrorCode::ImportRefused,
                    "published source could not be imported",
                )
            })?;
            return Ok(json!({"documentId":document,"existing":false}));
        }
        Err(unavailable("website import still running; retry later"))
    }
}

#[cfg(test)]
#[path = "../../tests/core/website.rs"]
mod tests;
