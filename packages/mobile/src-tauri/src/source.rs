//! Read a single score snapshot. Scanned URLs never become WebView navigations.
use crate::error::Error;
use ossia_types::{
    ContentHash, DocumentContext, DocumentId, RenderGeometry, RenderReference, ScoreSettings,
};
use quick_xml::{Reader, events::Event};
use serde::{Deserialize, Serialize};
use std::{fs, net::SocketAddrV4, path::Path, time::Duration};
use uuid::Uuid;

mod history;
mod link;
mod network;
pub(crate) mod pairing;

const WEBSITE: &str = "ossia.apporz.com";
pub(crate) const MIB: u64 = 1024 * 1024;
const MAX_PAGE: u64 = 16 * MIB;
const MAX_PAGES: usize = 512;

/// A verified destination. Only the two existing score routes are accepted.
#[derive(Debug)]
pub(crate) struct Link(Target);

#[derive(Debug)]
enum Target {
    Website(String),
    Desktop(SocketAddrV4, DocumentId, Option<Uuid>),
}

/// Website titles are localized. A private score uses its original title in both locales.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Title {
    pub zh: String,
    pub en: String,
}

/// The revision also covers private instrument choices or public assets.
/// Geometry and playback retain the original render key.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Snapshot {
    #[serde(skip)]
    pub head: Option<ossia_types::VersionId>,
    #[serde(skip)]
    pub draft: bool,
    pub title: Title,
    pub revision: ContentHash,
    pub render: RenderReference,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Publication {
    schema_version: u32,
    slug: String,
    #[serde(flatten)]
    snapshot: Snapshot,
}

impl Link {
    pub(crate) fn audio_base(&self) -> String {
        match self.0 {
            Target::Website(_) => format!("https://{WEBSITE}/audio/"),
            Target::Desktop(address, ..) => format!("http://{address}/audio/"),
        }
    }

    pub(crate) fn playback_url(&self, snapshot: &Snapshot) -> String {
        match self.0 {
            Target::Website(_) => format!("{}playback.json?v={}", self.url(), snapshot.revision),
            Target::Desktop(address, ..) => format!(
                "http://{address}/api/v1/renders/{}/playback",
                snapshot.render.render_key
            ),
        }
    }

    pub(crate) fn playback_settings(
        &self,
        get: impl Fn(String, u64) -> Result<Vec<u8>, Error>,
    ) -> Result<Option<ScoreSettings>, Error> {
        match self.0 {
            Target::Website(_) => Ok(None),
            Target::Desktop(address, document, _) => settings(address, document, get).map(Some),
        }
    }

    /// Fetch and validate metadata before deciding whether the edition has changed.
    pub(crate) fn snapshot(&self) -> Result<Snapshot, Error> {
        self.snapshot_with(self.requests(Duration::from_secs(40))?)
    }

    fn snapshot_with(
        &self,
        get: impl Fn(String, u64) -> Result<Vec<u8>, Error>,
    ) -> Result<Snapshot, Error> {
        let snapshot = match &self.0 {
            Target::Desktop(address, id, _) => {
                let url = format!("http://{address}/api/v1/documents/{id}/context");
                let context: DocumentContext =
                    serde_json::from_slice(&get(url, 4 * MIB)?).map_err(|_| Error::Corrupt)?;
                let render = context.render.ok_or(Error::Corrupt)?;
                let document = context.document;
                if document.document_id != *id
                    || document.source_hash != render.manifest.source_hash
                    || document.last_successful_render.as_ref() != Some(&render.manifest)
                {
                    return Err(Error::Corrupt);
                }
                let settings = settings(*address, *id, get).map_err(after_context)?;
                Snapshot {
                    head: document.head_version_id,
                    draft: document.dirty || document.head_version_id.is_none(),
                    title: Title {
                        zh: document.title.clone(),
                        en: document.title,
                    },
                    revision: private_revision(&render.render_key, &settings)?,
                    render,
                }
            }
            Target::Website(slug) => {
                let url = format!("{}manifest.json", self.url());
                let publication: Publication =
                    serde_json::from_slice(&get(url, 4 * MIB)?).map_err(|_| Error::Corrupt)?;
                if publication.schema_version != 1 || publication.slug != *slug {
                    return Err(Error::Corrupt);
                }
                publication.snapshot
            }
        };
        snapshot.validate()?;
        Ok(snapshot)
    }
}

impl Snapshot {
    fn validate(&self) -> Result<(), Error> {
        let snapshot = self;
        let render = &snapshot.render;
        let pages = &render.manifest.pages;
        // Bound what a remote host can add to the startup index using the
        // same title limits as the desktop library.
        if [&snapshot.title.zh, &snapshot.title.en]
            .iter()
            .any(|title| {
                title.trim().is_empty()
                    || title.chars().count() > 200
                    || title.chars().any(char::is_control)
            })
            || pages.is_empty()
            || pages.len() > MAX_PAGES
        {
            return Err(Error::Corrupt);
        }
        let mut remaining = 256 * MIB;
        for (index, page) in pages.iter().enumerate() {
            let bytes = page.artifact.bytes;
            if page.page as usize != index + 1
                || !(1..=MAX_PAGE).contains(&bytes)
                || bytes > remaining
            {
                return Err(Error::Corrupt);
            }
            remaining -= bytes;
        }

        Ok(())
    }
}

impl Link {
    /// Fetch into the caller's staging directory, one bounded resource at a time.
    pub(crate) fn download_pages(&self, dir: &Path, snapshot: &Snapshot) -> Result<(), Error> {
        self.pages_with(dir, snapshot, self.requests(Duration::from_secs(120))?)
    }

    fn pages_with(
        &self,
        dir: &Path,
        snapshot: &Snapshot,
        get: impl Fn(String, u64) -> Result<Vec<u8>, Error>,
    ) -> Result<(), Error> {
        let render = &snapshot.render;
        let pages = &render.manifest.pages;
        // Derive every resource from the checked destination and revision.
        // Never follow artifact paths supplied by a remote manifest.
        let resource = |path: &str, limit| {
            let url = match &self.0 {
                Target::Desktop(address, ..) => {
                    format!(
                        "http://{address}/api/v1/renders/{}/{path}",
                        render.render_key
                    )
                }
                Target::Website(_) => {
                    let ext = if path == "geometry" { "json" } else { "svg" };
                    format!("{}{path}.{ext}?v={}", self.url(), snapshot.revision)
                }
            };
            get(url, limit).map_err(after_context)
        };
        {
            let bytes = resource("geometry", 64 * MIB)?;
            let geometry: RenderGeometry =
                serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
            if geometry.render_key != render.render_key
                || geometry.source_hash != render.manifest.source_hash
                || geometry.pages.len() != pages.len()
                || geometry
                    .pages
                    .iter()
                    .zip(pages)
                    .any(|(g, p)| g.page != p.page)
            {
                return Err(Error::Corrupt);
            }
            fs::write(dir.join("geometry.json"), bytes)?;
        }
        for page in pages {
            let number = page.page;
            let path = dir.join(format!("{number}.svg"));
            if fs::metadata(&path).is_ok_and(|meta| meta.len() == page.artifact.bytes) {
                let bytes = fs::read(&path)?;
                if ContentHash::of(&bytes) == page.artifact.sha256 {
                    validate_svg(&bytes)?;
                    continue;
                }
            }
            let bytes = resource(&format!("pages/{number}"), page.artifact.bytes)?;
            if bytes.len() as u64 != page.artifact.bytes
                || ContentHash::of(&bytes) != page.artifact.sha256
            {
                return Err(Error::Corrupt);
            }
            validate_svg(&bytes)?;
            fs::write(path, bytes)?;
        }
        Ok(())
    }
}

// Once the server has identified a specific render, a disconnect must not
// silently open an older copy as if no metadata had been received.
fn after_context(error: Error) -> Error {
    match error {
        Error::Unavailable => Error::Interrupted,
        other => other,
    }
}

fn settings(
    address: SocketAddrV4,
    document: DocumentId,
    get: impl Fn(String, u64) -> Result<Vec<u8>, Error>,
) -> Result<ScoreSettings, Error> {
    let url = format!("http://{address}/api/v1/documents/{document}/settings");
    serde_json::from_slice(&get(url, MIB)?).map_err(|_| Error::Corrupt)
}

// The desktop allows changing part instruments without recompiling a score.
// Only include the settings actually applied by the mobile player.
pub(crate) fn private_revision(
    render: &ContentHash,
    settings: &ScoreSettings,
) -> Result<ContentHash, Error> {
    let data = serde_json::to_vec(&(render, &settings.instruments)).map_err(|_| Error::Corrupt)?;
    Ok(ContentHash::of(&data))
}

// Catch malformed/truncated pages before promotion. The viewer separately
// imports only allowlisted inert drawing primitives into its DOM.
fn validate_svg(bytes: &[u8]) -> Result<(), Error> {
    let mut xml = Reader::from_str(std::str::from_utf8(bytes).map_err(|_| Error::Corrupt)?);
    let mut depth = 0;
    let mut root = false;
    loop {
        let event = xml.read_event().map_err(|_| Error::Corrupt)?;
        match &event {
            Event::Start(tag) | Event::Empty(tag) => {
                if depth == 0 {
                    let xmlns = tag.try_get_attribute("xmlns").map_err(|_| Error::Corrupt)?;
                    if root
                        || tag.name().as_ref() != "svg"
                        || !xmlns.is_some_and(|a| a.value.as_ref() == "http://www.w3.org/2000/svg")
                    {
                        return Err(Error::Corrupt);
                    }
                    root = true;
                }
                if matches!(event, Event::Start(_)) {
                    depth += 1;
                    if depth > 128 {
                        return Err(Error::Corrupt);
                    }
                }
            }
            Event::End(_) => depth -= 1,
            Event::DocType(_) => return Err(Error::Corrupt),
            Event::Text(text) if depth == 0 && !text.trim().is_empty() => {
                return Err(Error::Corrupt);
            }
            Event::Eof => {
                return if root && depth == 0 {
                    Ok(())
                } else {
                    Err(Error::Corrupt)
                };
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "../tests/source.rs"]
mod tests;
