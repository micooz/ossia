use super::*;
use serde_json::{Value, json};
use url::Url;

const ID: &str = "00820ceb-2044-48d7-a4f9-418491edabcf";
const DESKTOP: &str = "http://192.168.2.10:3212";
const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg"><g/></svg>"#;

impl Link {
    /// Supply a known identity to library unit tests that simulate remote downloads.
    pub(crate) fn with_identity(mut self, id: Uuid) -> Self {
        let Target::Desktop(_, _, library) = &mut self.0 else {
            panic!("a public score cannot have a desktop library")
        };
        *library = Some(id);
        self
    }

    fn prepare(
        &self,
        dir: &Path,
        get: impl Fn(String, u64) -> Result<Vec<u8>, Error>,
    ) -> Result<Snapshot, Error> {
        let snapshot = self.snapshot_with(&get)?;
        self.pages_with(dir, &snapshot, get)?;
        Ok(snapshot)
    }
}

#[test]
fn accepts_desktop_and_both_languages_of_published_qr_links() {
    for ip in ["10.0.0.1", "172.16.7.4", "172.31.255.5", "192.168.1.12"] {
        let url = format!("http://{ip}:3211/scores?documentId={ID}");
        let link = Link::parse(&format!("  {url}\n")).unwrap();
        assert_eq!(link.url(), url);
        assert!(!link.is_public());
    }
    for prefix in ["", "/zh"] {
        let link = Link::parse(&format!("https://{WEBSITE}{prefix}/scores/bach-bwv-208/")).unwrap();
        assert_eq!(
            link.url(),
            format!("https://{WEBSITE}/scores/bach-bwv-208/")
        );
        assert!(link.is_public());
    }
}

#[test]
fn distinguishes_loopback_from_untrusted_hosts_and_unrelated_pages() {
    for host in ["localhost", "localhost.", "127.0.0.1", "127.1", "[::1]"] {
        let url = format!("http://{host}:3212/scores?documentId={ID}");
        assert!(matches!(Link::parse(&url), Err(Error::Loopback)));
    }
    for host in [
        "192.168.1.2.example",
        "169.254.169.254",
        "172.32.0.8",
        "192.167.1.5",
        "0.0.0.0",
        "224.0.0.1",
        "user@10.1.2.3",
        "10.1.2.3@10.1.2.4",
        "0xc0a80102",
        "192.168.01.2",
        "[::ffff:c0a8:0102]",
    ] {
        let url = format!("http://{host}:3212/scores?documentId={ID}");
        assert!(Link::parse(&url).is_err(), "{url}");
    }
    for url in [
        "https://ossia.apporz.com/scores/",
        "https://ossia.apporz.com/scores/demo/manifest.json",
        "https://ossia.apporz.com/scores/demo/geometry.json",
        "https://ossia.apporz.com/scores/demo/pages/1.svg",
        "https://ossia.apporz.com/scores/a/../demo/",
        "https://ossia.apporz.com/scores/a%2Fb/",
        "https://ossia.apporz.com/scores/demo/?lang=en",
        "https://ossia.apporz.com/scores/demo/#frag",
        "https://ossia.apporz.com:8080/scores/demo/",
        "http://ossia.apporz.com/scores/demo/",
        "https://ossia.apporz.com.example/scores/demo/",
        "file:///scores/demo/",
        "javascript:void(0)",
        "not a score",
    ] {
        assert!(Link::parse(url).is_err(), "{url}");
    }
    for path in [
        "/scores".into(),
        "/scores?documentId=123".into(),
        format!("/scores/?documentId={ID}"),
        format!("/scores?documentId={ID}&documentId={ID}"),
        format!("/scores?documentId={ID}#extra"),
        format!("/scores?documentId={ID}&extra=yes"),
    ] {
        assert!(Link::parse(&format!("{DESKTOP}{path}")).is_err(), "{path}");
    }
}

fn desktop_fixture() -> (Value, Value) {
    let key = ContentHash::of(b"render");
    let source = ContentHash::of(b"source");
    let manifest = json!({
        "sourceHash": source, "optionsHash": ContentHash::of(b"options"),
        "engineBuildId": "engine", "diagnostics": [], "formatErrors": [],
        "pages": [{"page": 1, "path": "../../untrusted.svg",
                   "sha256": ContentHash::of(SVG), "bytes": SVG.len()}]
    });
    let context = json!({
        "instanceId": "session", "seq": 1, "regions": [], "annotationRegions": [],
        "document": {
            "documentId": ID, "title": "A study", "sourcePath": "study.ly",
            "sourceHash": source, "dirty": false, "editState": "idle",
            "lastSuccessfulRender": manifest
        },
        "render": {"renderKey": key, "manifest": manifest},
    });
    let geometry = json!({
        "renderKey": key, "sourceHash": source,
        "pages": [{"page": 1, "capability": "none", "elements": [], "regions": []}],
    });
    (context, geometry)
}

fn prepare_desktop(dir: &Path, context: &Value, geometry: &Value) -> Result<Snapshot, Error> {
    let link = Link::parse(&format!("{DESKTOP}/scores?documentId={ID}")).unwrap();
    let key = ContentHash::of(b"render");
    link.prepare(dir, |url, _| {
        let path = url.strip_prefix(&format!("{DESKTOP}/api/v1/")).unwrap();
        if path == format!("documents/{ID}/context") {
            Ok(serde_json::to_vec(context).unwrap())
        } else if path == format!("documents/{ID}/settings") {
            Ok(serde_json::to_vec(&ScoreSettings::default()).unwrap())
        } else if path == format!("renders/{key}/geometry") {
            Ok(serde_json::to_vec(geometry).unwrap())
        } else {
            assert_eq!(path, format!("renders/{key}/pages/1"));
            Ok(SVG.to_vec())
        }
    })
}

#[test]
fn private_reads_use_only_the_selected_document_and_render_routes() {
    let dir = tempfile::tempdir().unwrap();
    let (context, geometry) = desktop_fixture();
    let snapshot = prepare_desktop(dir.path(), &context, &geometry).unwrap();
    assert_eq!(snapshot.title.zh, "A study");
    assert_eq!(snapshot.title.en, snapshot.title.zh);
    assert_eq!(
        snapshot.revision,
        private_revision(&snapshot.render.render_key, &ScoreSettings::default()).unwrap()
    );
    assert_eq!(fs::read(dir.path().join("1.svg")).unwrap(), SVG);
    assert_eq!(
        fs::read(dir.path().join("geometry.json")).unwrap(),
        serde_json::to_vec(&geometry).unwrap()
    );
}

#[test]
fn interrupted_pages_resume_only_if_the_fresh_manifest_matches() {
    let dir = tempfile::tempdir().unwrap();
    let (context, geometry) = desktop_fixture();
    let link = Link::parse(&format!("{DESKTOP}/scores?documentId={ID}")).unwrap();
    let page = dir.path().join("1.svg");
    fs::write(&page, SVG).unwrap();
    link.prepare(dir.path(), |url, _| {
        if url.ends_with("/context") {
            return Ok(serde_json::to_vec(&context).unwrap());
        }
        if url.ends_with("/settings") {
            return Ok(serde_json::to_vec(&ScoreSettings::default()).unwrap());
        }
        assert!(url.ends_with("/geometry"), "already verified {url}");
        Ok(serde_json::to_vec(&geometry).unwrap())
    })
    .unwrap();
    fs::write(&page, vec![0; SVG.len()]).unwrap();
    prepare_desktop(dir.path(), &context, &geometry).unwrap();
    assert_eq!(fs::read(&page).unwrap(), SVG);
}

#[test]
fn only_an_unreachable_initial_request_allows_cached_open() {
    let link = Link::parse(&format!("{DESKTOP}/scores?documentId={ID}")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (context, geometry) = desktop_fixture();
    let metadata_missing = link.prepare(dir.path(), |_, _| Err(Error::Unavailable));
    assert!(matches!(metadata_missing, Err(Error::Unavailable)));
    for fail_at in ["/settings", "/geometry", "/pages/1"] {
        let result = link.prepare(dir.path(), |url, _| {
            if url.ends_with(fail_at) {
                return Err(Error::Unavailable);
            }
            if url.ends_with("/settings") {
                return Ok(serde_json::to_vec(&ScoreSettings::default()).unwrap());
            }
            let value = if url.ends_with("/context") {
                &context
            } else {
                &geometry
            };
            Ok(serde_json::to_vec(value).unwrap())
        });
        assert!(matches!(result, Err(Error::Interrupted)));
    }
}

#[test]
fn rejects_wrong_document_stale_render_mixed_pages_and_invalid_sizes() {
    let (context, geometry) = desktop_fixture();
    for (pointer, value) in [
        ("/document/documentId", json!(DocumentId::new())),
        ("/document/title", json!("x".repeat(201))),
        ("/document/title", json!("title\nsecond line")),
        ("/document/lastSuccessfulRender", Value::Null),
        ("/document/sourceHash", json!(ContentHash::of(b"new"))),
        ("/render", Value::Null),
        ("/render/manifest/pages", json!([])),
        ("/render/manifest/pages/0/page", json!(2)),
        (
            "/render/manifest/pages/0/sha256",
            json!(ContentHash::of(b"wrong")),
        ),
        ("/render/manifest/pages/0/bytes", json!(SVG.len() + 1)),
        ("/render/manifest/pages/0/bytes", json!(MAX_PAGE + 1)),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut invalid = context.clone();
        *invalid.pointer_mut(pointer).unwrap() = value;
        if pointer.starts_with("/render/manifest/") {
            invalid["document"]["lastSuccessfulRender"] = invalid["render"]["manifest"].clone();
        }
        assert!(
            matches!(
                prepare_desktop(dir.path(), &invalid, &geometry),
                Err(Error::Corrupt)
            ),
            "{pointer}"
        );
        assert!(!dir.path().join("1.svg").exists());
    }
    for (pointer, value) in [
        ("/renderKey", json!(ContentHash::of(b"other"))),
        ("/sourceHash", json!(ContentHash::of(b"other"))),
        ("/pages/0/page", json!(2)),
        ("/pages", json!([])),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut invalid = geometry.clone();
        *invalid.pointer_mut(pointer).unwrap() = value;
        assert!(
            matches!(
                prepare_desktop(dir.path(), &context, &invalid),
                Err(Error::Corrupt)
            ),
            "{pointer}"
        );
    }
}

#[test]
fn validates_svg_before_saving() {
    for input in [
        "<svg/>",
        "<!DOCTYPE svg><svg xmlns='http://www.w3.org/2000/svg'/>",
        "<svg xmlns='http://www.w3.org/2000/svg'><g/>",
        "<svg xmlns='http://www.w3.org/2000/svg'/><svg/>",
        "<html>Not found</html>",
    ] {
        assert!(validate_svg(input.as_bytes()).is_err(), "{input}");
    }
}

#[test]
fn published_scores_pin_their_revision_on_every_resource() {
    let scores = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../website/public/scores");
    let mut total = 0;
    for entry in fs::read_dir(scores).unwrap() {
        let root = entry.unwrap().path();
        if !root.is_dir() {
            continue;
        }
        let slug = root.file_name().unwrap().to_str().unwrap();
        let manifest = fs::read(root.join("manifest.json")).unwrap();
        let publication: Publication = serde_json::from_slice(&manifest).unwrap();
        let revision = publication.snapshot.revision;
        let link = Link::parse(&format!("https://{WEBSITE}/zh/scores/{slug}/")).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let snapshot = link
            .prepare(dir.path(), |url, limit| {
                let file = url
                    .strip_prefix(&format!("https://{WEBSITE}/scores/{slug}/"))
                    .unwrap();
                if file == "manifest.json" {
                    return Ok(manifest.clone());
                }
                let file = file.strip_suffix(&format!("?v={revision}")).unwrap();
                let bytes = fs::read(root.join(file)).unwrap();
                assert!(bytes.len() as u64 <= limit);
                Ok(bytes)
            })
            .unwrap_or_else(|e| panic!("{slug}: {e:?}"));
        assert_eq!(snapshot.revision, revision);
        assert!(dir.path().join("1.svg").is_file());
        let wrong = Link::parse(&format!("https://{WEBSITE}/scores/other-{slug}/")).unwrap();
        assert!(matches!(
            wrong.prepare(dir.path(), |_, _| Ok(manifest.clone())),
            Err(Error::Corrupt)
        ));
        total += 1;
    }
    assert!(total > 0);
}

#[test]
#[ignore = "requires OSSIA_TEST_SCORE_URL for a running desktop backend"]
fn live_desktop() {
    let url = Url::parse(&std::env::var("OSSIA_TEST_SCORE_URL").unwrap()).unwrap();
    assert_eq!(url.scheme(), "http");
    assert!(matches!(url.host_str(), Some("localhost" | "127.0.0.1")));
    assert_eq!(url.path(), "/scores");
    let id = url
        .query()
        .unwrap()
        .strip_prefix("documentId=")
        .unwrap()
        .parse()
        .unwrap();
    // The desktop integration fixture runs on the same machine. Keep the
    // loopback exception entirely outside the production URL parser.
    let address = SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, url.port().unwrap());
    let mut link = Link(Target::Desktop(address, id, None));
    link.resolve(None).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let snapshot = link.snapshot().unwrap();
    link.download_pages(dir.path(), &snapshot).unwrap();
    let geometry: RenderGeometry =
        serde_json::from_slice(&fs::read(dir.path().join("geometry.json")).unwrap()).unwrap();
    assert_eq!(geometry.render_key, snapshot.render.render_key);
    assert!(!geometry.pages.is_empty());
    for page in &geometry.pages {
        let svg = fs::read(dir.path().join(format!("{}.svg", page.page))).unwrap();
        validate_svg(&svg).unwrap();
    }
    println!(
        "Verified {} pages for {}",
        geometry.pages.len(),
        snapshot.title.zh
    );
}

#[test]
fn relocating_only_changes_the_address_and_requires_a_resolved_desktop() {
    let url = format!("{DESKTOP}/scores?documentId={ID}");
    let original = Link::parse(&url).unwrap();
    assert_eq!(original.document_id().unwrap().to_string(), ID);
    let other = Link::parse(&format!(
        "http://10.0.0.1:4020/scores?documentId={}",
        DocumentId::new()
    ))
    .unwrap();
    let published = Link::parse("https://ossia.apporz.com/scores/test/").unwrap();
    assert_eq!(original.relocated_url(&other), Err(Error::Invalid));
    assert_eq!(original.relocated_url(&published), Err(Error::Invalid));
    let relocated = other.with_identity(Uuid::new_v4());
    assert_eq!(
        original.relocated_url(&relocated).unwrap(),
        format!("http://10.0.0.1:4020/scores?documentId={ID}")
    );
    assert_eq!(published.relocated_url(&relocated), Err(Error::Invalid));
    assert_eq!(
        original
            .with_identity(Uuid::new_v4())
            .relocated_url(&relocated),
        Err(Error::SourceChanged)
    );
}

#[test]
fn metadata_only_checks_detect_instrument_changes_without_fetching_pages() {
    let link = Link::parse(&format!("{DESKTOP}/scores?documentId={ID}")).unwrap();
    let (context, _) = desktop_fixture();
    let read = |settings: &ScoreSettings| {
        link.snapshot_with(|url, _| {
            if url.ends_with("/context") {
                return Ok(serde_json::to_vec(&context).unwrap());
            }
            assert!(url.ends_with("/settings"));
            Ok(serde_json::to_vec(settings).unwrap())
        })
        .unwrap()
    };
    let mut settings = ScoreSettings::default();
    let initial = read(&settings);
    settings.revision += 1;
    settings.reverb = None;
    assert_eq!(read(&settings).revision, initial.revision);
    settings
        .instruments
        .insert("left".into(), ossia_types::SampleInstrument::Guitar);
    let changed = read(&settings);
    assert_eq!(changed.render.render_key, initial.render.render_key);
    assert_ne!(changed.revision, initial.revision);
}

#[test]
fn unresolved_private_links_cannot_request_metadata_pages_or_audio() {
    let dir = tempfile::tempdir().unwrap();
    let (context, geometry) = desktop_fixture();
    let snapshot = prepare_desktop(dir.path(), &context, &geometry).unwrap();
    let link = Link::parse(&format!("{DESKTOP}/scores?documentId={ID}")).unwrap();
    assert_eq!(link.snapshot().unwrap_err(), Error::SourceChanged);
    assert_eq!(
        link.download_pages(dir.path(), &snapshot),
        Err(Error::SourceChanged)
    );
    let issues = link
        .prepare_audio(&snapshot, dir.path(), |_, _| {})
        .unwrap_err();
    assert_eq!(issues[0].reason, crate::playback::Reason::SourceChanged);
}
