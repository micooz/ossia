use super::*;
use ossia_types::{ArtifactRef, RenderManifest, RenderPage};

pub(super) const PUBLIC: &str = "https://ossia.apporz.com/scores/test/";
pub(super) const PRIVATE: &str =
    "http://192.168.1.9:3212/scores?documentId=f3d1c4e2-ead6-4ef3-a465-742ee5947700";

pub(super) fn snapshot(data: &[u8]) -> Snapshot {
    let hash = ContentHash::of(data);
    Snapshot {
        head: None,
        draft: false,
        title: Title {
            zh: "同名".into(),
            en: "Same title".into(),
        },
        revision: hash.clone(),
        render: RenderReference {
            render_key: hash.clone(),
            manifest: RenderManifest {
                source_hash: hash.clone(),
                engine_build_id: "test".into(),
                options_hash: hash.clone(),
                pages: vec![RenderPage {
                    page: 1,
                    artifact: ArtifactRef {
                        path: "../arbitrary".into(),
                        bytes: data.len() as u64,
                        sha256: hash,
                    },
                }],
                pdf: None,
                midi: None,
                diagnostics: vec![],
                format_errors: vec![],
            },
        },
    }
}

const LIBRARY: Uuid = Uuid::from_u128(1);

pub(super) fn save(store: &Library, url: &str, data: &[u8]) -> Opened {
    let mut link = Link::parse(url).unwrap();
    if !link.is_public() {
        link = link.with_identity(LIBRARY);
    }
    store.save_fixture(&link, data)
}

fn offline(store: &Library, url: &str) -> Result<Opened, Error> {
    store.cached_link(&Link::parse(url).unwrap())
}

fn resource_path(open: &Opened, name: &str) -> String {
    format!("/{}/{name}", open.edition)
}

#[test]
fn restart_lists_without_network_and_only_exposes_active_page_and_geometry() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().join("library"));
    assert!(store.list().unwrap().is_empty());
    assert_eq!(
        store.open_link("file:///etc/passwd").unwrap_err(),
        Error::Unsupported
    );
    assert!(!store.root.exists());
    let first = save(&store, PRIVATE, b"page");
    let page = resource_path(&first, "1.svg");
    let store = Library::new(store.root);
    assert!(store.resource(&page).is_none());
    let entry = store.list().unwrap().pop().unwrap();
    let opened = store.open_saved(entry.id).unwrap();
    assert!(!opened.cached);
    assert_eq!(store.resource(&page).unwrap().1, b"page");
    assert_eq!(
        store
            .resource(&resource_path(&first, "geometry.json"))
            .unwrap()
            .1,
        b"{}"
    );
    for name in [
        "0.svg",
        "2.svg",
        "01.svg",
        "render.json",
        "../index.json",
        "../arbitrary",
        "%2e%2e/1.svg",
        "/1.svg",
    ] {
        assert!(
            store.resource(&resource_path(&first, name)).is_none(),
            "{name}"
        );
    }
    save(&store, PUBLIC, b"other");
    assert!(store.resource(&page).is_none());
}

#[test]
fn same_name_and_document_id_in_different_libraries_never_merge_or_guess() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let second = PRIVATE.replace("1.9:", "1.10:");
    let first = save(&store, PRIVATE, b"one");
    assert_eq!(offline(&store, &second).unwrap_err(), Error::Unavailable);
    let other = store.save_fixture(
        &Link::parse(&second)
            .unwrap()
            .with_identity(Uuid::from_u128(2)),
        b"one",
    );
    assert_ne!(first.entry.id, other.entry.id);
    let single = offline(&store, PRIVATE).unwrap();
    assert!(single.cached);
    assert_eq!(single.entry.id, first.entry.id);
    save(&store, PRIVATE, b"two");
    store.save_fixture(
        &Link::parse(PRIVATE)
            .unwrap()
            .with_identity(Uuid::from_u128(3)),
        b"two",
    );
    assert_eq!(store.list().unwrap().len(), 3);
    assert_eq!(offline(&store, PRIVATE).unwrap_err(), Error::Ambiguous);
    assert_eq!(offline(&store, &second).unwrap().entry.id, other.entry.id);
    assert!(store.open_saved(first.entry.id).is_ok());
}

#[test]
fn public_language_aliases_update_one_record_and_failed_downloads_never_publish() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let first = save(&store, PUBLIC, b"old");
    let latest = save(&store, &PUBLIC.replace("/scores/", "/zh/scores/"), b"new");
    assert_eq!(first.entry.id, latest.entry.id);
    let stage = store.root.join(format!(".partial-{}", latest.entry.id));
    fs::create_dir_all(&stage).unwrap();
    fs::write(stage.join("1.svg"), b"partial").unwrap();
    let store = Library::new(store.root);
    assert_eq!(store.list().unwrap().len(), 1);
    let opened = offline(&store, PUBLIC).unwrap();
    assert_eq!(
        store.resource(&resource_path(&opened, "1.svg")).unwrap().1,
        b"new"
    );
    // A resumable download survives, but cannot be opened through the index
    // or the resource protocol. A successful retry consumes the staging dir.
    let partial = store
        .root
        .join(format!(".partial-{}", ContentHash::of(PUBLIC.as_bytes())));
    assert_eq!(fs::read(partial.join("1.svg")).unwrap(), b"partial");
    save(&store, PUBLIC, b"complete");
    assert!(!partial.exists());
    assert_eq!(fs::read_dir(&store.root).unwrap().count(), 2);
}

#[test]
fn damaged_files_are_never_offered_as_a_working_copy() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    for name in ["1.svg", "geometry.json", "render.json"] {
        let opened = save(&store, PUBLIC, b"score");
        let path = store
            .root
            .join(store.records().unwrap()[0].folder.to_string())
            .join(name);
        fs::write(&path, b"damaged").unwrap();
        assert_eq!(
            store.open_saved(opened.entry.id).unwrap_err(),
            Error::Corrupt
        );
        fs::remove_file(path).unwrap();
        assert_eq!(offline(&store, PUBLIC).unwrap_err(), Error::Corrupt);
    }
    fs::write(store.root.join("index.json"), b"truncated").unwrap();
    assert_eq!(store.list().unwrap_err(), Error::Corrupt);
    assert_eq!(offline(&store, PUBLIC).unwrap_err(), Error::Corrupt);
}

pub(super) fn audio_fixture(store: &Library) -> Audio {
    let dir = store.root.join("audio");
    fs::create_dir_all(&dir).unwrap();
    let file = |bytes: &[u8]| {
        let hash = ContentHash::of(bytes);
        fs::write(dir.join(hash.as_str()), bytes).unwrap();
        hash
    };
    serde_json::from_value(serde_json::json!({
        "playback": file(b"timeline"), "catalog": file(b"catalog"),
        "samples": [{"instrument": "piano", "hash": file(b"sample")}]
    }))
    .unwrap()
}

#[test]
fn verified_audio_survives_restart_and_preflight_detects_damage() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let first = save(&store, PRIVATE, b"page");
    assert_eq!(first.entry.offline.state, State::Preparing);
    let recording = resource_path(&first, &format!("audio/{}.mp3", ContentHash::of(b"sample")));
    assert!(store.resource(&recording).is_none());
    store
        .finish(first.edition, Ok(audio_fixture(&store)))
        .unwrap();
    let store = Library::new(store.root);
    let reopened = store.open_saved(first.entry.id.clone()).unwrap();
    assert_eq!(reopened.entry.offline.state, State::Playable);
    assert_eq!(store.resource(&recording).unwrap().1, b"sample");
    let sample = store
        .root
        .join("audio")
        .join(ContentHash::of(b"sample").as_str());
    fs::write(&sample, b"broken").unwrap();
    assert!(store.resource(&recording).is_none());
    let checked = store.verify().unwrap().pop().unwrap();
    assert_eq!(checked.offline.state, State::Readable);
    assert_eq!(checked.offline.issues[0].reason, Reason::Damaged);
    let corrupt = store.open_saved(first.entry.id.clone()).unwrap();
    assert_eq!(corrupt.entry.offline.state, State::Readable);
    assert!(
        store
            .resource(&resource_path(&first, "playback.json"))
            .is_none()
    );
    assert!(store.resource(&resource_path(&first, "1.svg")).is_some());
    fs::write(sample, b"sample").unwrap();
    assert_eq!(store.verify().unwrap()[0].offline.state, State::Playable);
    fs::remove_file(store.root.join(first.edition.to_string()).join("1.svg")).unwrap();
    assert_eq!(store.verify().unwrap()[0].offline.state, State::Damaged);
    assert_eq!(store.list().unwrap()[0].offline.state, State::Damaged);
}

#[test]
fn completing_one_download_never_changes_the_active_score_or_a_newer_edition() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let first = save(&store, PRIVATE, b"page");
    let second = save(&store, PUBLIC, b"page");
    store
        .finish(first.edition, Ok(audio_fixture(&store)))
        .unwrap();
    for open in [&first, &second] {
        assert!(
            store
                .resource(&resource_path(open, "playback.json"))
                .is_none()
        );
    }
    let next = save(&store, PUBLIC, b"page");
    assert_ne!(next.edition, second.edition);
    // Reimporting identical pages must still expire the old resource URLs.
    assert!(store.resource(&resource_path(&second, "1.svg")).is_none());
    assert!(store.resource(&resource_path(&next, "1.svg")).is_some());
    assert_eq!(
        store
            .finish(second.edition, Ok(audio_fixture(&store)))
            .unwrap_err(),
        Error::Interrupted
    );
    assert_eq!(store.list().unwrap()[0].offline.state, State::Preparing);
    let result = store
        .finish(
            next.edition,
            Err(vec![Issue {
                instrument: None,
                reason: Reason::Interrupted,
            }]),
        )
        .unwrap();
    assert_eq!(result.state, State::Readable);
    assert_eq!(
        store.list().unwrap()[0].offline.issues[0].reason,
        Reason::Interrupted
    );
}

#[test]
fn previous_reader_indexes_are_readable_and_never_claim_playback() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let saved = save(&store, PUBLIC, b"old");
    let path = store.root.join("index.json");
    let mut legacy: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let record = legacy[0].as_object_mut().unwrap();
    record.remove("revision");
    record.remove("audio");
    record["entry"].as_object_mut().unwrap().remove("offline");
    fs::write(path, serde_json::to_vec(&legacy).unwrap()).unwrap();
    let store = Library::new(store.root);
    assert_eq!(store.list().unwrap()[0].offline.state, State::Readable);
    let opened = store.open_saved(saved.entry.id).unwrap();
    assert_eq!(opened.entry.offline.state, State::Readable);
    assert!(
        store
            .resource(&resource_path(&opened, "playback.json"))
            .is_none()
    );
    assert!(store.resource(&resource_path(&opened, "1.svg")).is_some());
}

#[test]
#[ignore = "requires a reachable, playable Ossia score and a fresh temporary directory"]
fn live_playable() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_MOBILE_DIR").unwrap());
    fs::create_dir(&root).unwrap();
    let store = Library::new(root);
    let url = std::env::var("OSSIA_TEST_SCORE_URL").unwrap();
    let opened = store.open_link(&url).unwrap();
    let status = store
        .prepare(opened.edition, |done, total| {
            if done == total {
                eprintln!("Verified {done} samples");
            }
        })
        .unwrap();
    assert_eq!(status.state, State::Playable, "{status:?}");
    let restarted = Library::new(store.root);
    assert_eq!(
        restarted.verify().unwrap()[0].offline.state,
        State::Playable
    );
    let checked = restarted.open_saved(opened.entry.id).unwrap();
    assert!(
        restarted
            .resource(&resource_path(&checked, "playback.json"))
            .is_some()
    );
    assert!(
        restarted
            .resource(&resource_path(&checked, "audio/manifest.json"))
            .is_some()
    );
}

#[cfg(unix)]
#[path = "library/lan.rs"]
mod lan;
