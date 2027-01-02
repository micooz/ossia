use super::*;
use crate::library::tests::{audio_fixture, snapshot};

const URL: &str = "http://10.0.1.20:3212/scores?documentId=bc4675c6-ab4b-43ed-ab1e-2a4f3987c918";

impl Library {
    fn fixture(&self, link: &Link, data: &[u8]) -> Record {
        let dir = self.partial(&score_id(link).unwrap());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("geometry.json"), b"{}").unwrap();
        fs::write(dir.join("1.svg"), data).unwrap();
        self.staged_record(link, &snapshot(data)).unwrap()
    }

    pub(in crate::library) fn save_fixture(&self, link: &Link, data: &[u8]) -> Opened {
        let mut record = self.fixture(link, data);
        self.publish(link, &mut record, None).unwrap();
        self.open_saved(record.entry.id).unwrap()
    }
}

#[test]
fn rescan_moves_only_verified_members_of_the_same_library() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let library = Uuid::new_v4();
    let link = Link::parse(URL).unwrap().with_identity(library);
    let first = store.save_fixture(&link, b"one");
    let second_url = URL.replace("c918", "c919");
    let second = store.save_fixture(
        &Link::parse(&second_url).unwrap().with_identity(library),
        b"two",
    );
    let other = store.save_fixture(
        &Link::parse(URL).unwrap().with_identity(Uuid::new_v4()),
        b"one",
    );
    assert_ne!(first.entry.id, other.entry.id);
    assert_eq!(
        store.cached_link(&Link::parse(URL).unwrap()).unwrap_err(),
        Error::Ambiguous
    );
    assert_eq!(store.cached_link(&link).unwrap().entry.id, first.entry.id);
    let relocate = |url: &str| url.replace("10.0.1.20:3212", "192.168.2.20:5531");
    let moved = Link::parse(&relocate(URL)).unwrap().with_identity(library);
    let again = store.save_fixture(&moved, b"recompiled");
    assert_eq!(first.entry.id, again.entry.id);
    assert!(again.entry.saved_at > first.entry.saved_at);
    let store = Library::new(store.root);
    assert_eq!(store.list().unwrap().len(), 3);
    assert_eq!(
        store.lookup(&first.entry.id).unwrap().entry.url,
        relocate(URL)
    );
    assert_eq!(
        store.lookup(&second.entry.id).unwrap().entry.url,
        relocate(&second_url)
    );
    assert_eq!(store.lookup(&other.entry.id).unwrap().entry.url, URL);
}

#[test]
fn old_private_index_is_readable_but_cannot_authorize_a_request() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let link = Link::parse(URL).unwrap().with_identity(Uuid::new_v4());
    let old = store.save_fixture(&link, b"page");
    let mut records = store.records().unwrap();
    records[0].library_id = None;
    let legacy = ContentHash::of(format!("{URL}:{}", old.render.render_key).as_bytes());
    records[0].entry.id = legacy.clone();
    store.persist(&records).unwrap();
    let store = Library::new(store.root);
    assert_eq!(
        store.open_saved(legacy.clone()).unwrap().edition,
        old.edition
    );
    assert_eq!(store.reopen(legacy.clone()).unwrap_err(), Error::Unverified);
    assert_eq!(
        store.refresh(legacy.clone()).unwrap_err(),
        Error::Unverified
    );
    assert_eq!(
        store.prepare(old.edition, |_, _| {}).unwrap_err(),
        Error::Unverified
    );
    let verified = store.save_fixture(&link, b"page");
    assert_ne!(verified.entry.id, legacy);
    assert_eq!(store.list().unwrap().len(), 2);
    assert_eq!(store.open_saved(legacy).unwrap().edition, old.edition);
}

#[test]
fn background_publication_keeps_the_reader_pinned_until_the_next_open() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let link = Link::parse(URL).unwrap().with_identity(Uuid::new_v4());
    let old = store.save_fixture(&link, b"page one");
    store
        .finish(old.edition, Ok(audio_fixture(&store)))
        .unwrap();
    let prefix = format!("/{}/", old.edition);
    let mut next = store.fixture(&link, b"changed");
    let old_dir = store.root.join(old.edition.to_string());
    assert_eq!(
        store.open_saved(old.entry.id.clone()).unwrap().edition,
        old.edition
    );
    next.save_audio(&store.partial(&next.entry.id), &audio_fixture(&store))
        .unwrap();
    store.publish(&link, &mut next, None).unwrap();
    assert!(old_dir.exists());
    assert_eq!(
        store.resource(&(prefix.clone() + "1.svg")).unwrap().1,
        b"page one"
    );
    assert_eq!(
        store
            .resource(&(prefix.clone() + "playback.json"))
            .unwrap()
            .1,
        b"timeline"
    );
    assert_eq!(
        store
            .resource(&(prefix.clone() + "geometry.json"))
            .unwrap()
            .1,
        b"{}"
    );
    let current = store.open_saved(old.entry.id).unwrap();
    assert_eq!(current.edition, next.folder);
    assert_eq!(current.entry.offline.state, State::Playable);
    assert!(store.resource(&(prefix + "1.svg")).is_none());
    assert!(!old_dir.exists());
}

#[test]
#[ignore = "requires a previously saved live_playable library and its source"]
fn live_refresh() {
    let root = PathBuf::from(std::env::var_os("OSSIA_TEST_MOBILE_DIR").unwrap());
    let store = Library::new(root);
    let before = store
        .open_saved(store.list().unwrap()[0].id.clone())
        .unwrap();
    let prefix = format!("/{}/", before.edition);
    let page = store.resource(&(prefix.clone() + "1.svg")).unwrap().1;
    let result = store.refresh(before.entry.id.clone());
    let expected = std::env::var("OSSIA_TEST_REFRESH").unwrap();
    match expected.as_str() {
        "changed" | "unchanged" => {
            let refresh = result.unwrap();
            assert_eq!(refresh.updated, expected == "changed");
            assert_eq!(refresh.entry.id, before.entry.id);
            assert_eq!(refresh.entry.offline.state, State::Playable);
        }
        "offline" => assert_eq!(result.unwrap_err(), Error::Unavailable),
        "other" => assert_eq!(result.unwrap_err(), Error::SourceChanged),
        "incomplete" => assert_eq!(result.unwrap_err(), Error::Incomplete),
        _ => panic!("unknown refresh outcome"),
    }
    assert_eq!(store.resource(&(prefix.clone() + "1.svg")).unwrap().1, page);
    assert!(store.resource(&(prefix + "playback.json")).is_some());
    let current = store.open_saved(before.entry.id).unwrap();
    assert_eq!(current.edition != before.edition, expected == "changed");
    assert_eq!(current.entry.offline.state, State::Playable);
    assert_eq!(store.list().unwrap().len(), 1);
}

#[test]
fn first_edit_on_a_retired_reader_keeps_its_layout_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let link = Link::parse(URL).unwrap().with_identity(Uuid::new_v4());
    let first = store.save_fixture(&link, b"original");
    let mut next = store.fixture(&link, b"replacement");
    store.publish(&link, &mut next, None).unwrap();
    let edit = serde_json::from_value(serde_json::json!({
        "previous":{"annotations":[],"strokes":[]},
        "marks":{"annotations":[],"strokes":[{"page":1,"width":0.01,"points":[{"x":0.2,"y":0.5}]}]}
    }))
    .unwrap();
    store
        .save_marks(first.entry.mark_key.unwrap(), edit)
        .unwrap();
    drop(store);
    let restarted = Library::new(dir.path().into());
    let entries = restarted.list().unwrap();
    assert_eq!(entries.len(), 2);
    assert!(!entries[0].archived);
    assert!(entries[1].archived);
    assert_eq!(
        restarted.open_saved(entries[0].id.clone()).unwrap().edition,
        next.folder
    );
    assert_eq!(
        restarted.open_saved(entries[1].id.clone()).unwrap().edition,
        first.edition
    );
    assert_eq!(
        restarted.refresh(entries[1].id.clone()).unwrap_err(),
        Error::VersionChanged
    );
}

#[test]
fn changed_head_preserves_original_and_seeds_new_journal_only_once() {
    use crate::marks::tests::marks;
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let link = Link::parse(URL).unwrap().with_identity(Uuid::new_v4());
    let first = store.save_fixture(&link, b"page");
    let original = marks("hold", 0.2);
    store
        .save_marks(
            first.entry.mark_key.unwrap(),
            MarkEdit::addition(original.clone()),
        )
        .unwrap();
    let mut data = snapshot(b"page");
    data.head = Some(ossia_types::VersionId::new());
    for _ in 0..2 {
        store.fixture(&link, b"page");
        let mut next = store.staged_record(&link, &data).unwrap();
        store.publish(&link, &mut next, None).unwrap();
        let reopened = Library::new(store.root.clone());
        let list = reopened.list().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].copied_marks, 2);
        assert!(list[0].marks_pending);
        assert_eq!(
            reopened.marks.load(next.key()).unwrap().transferable(),
            original
        );
        assert_eq!(
            reopened
                .marks
                .load(list[1].mark_key.as_ref().unwrap())
                .unwrap()
                .transferable(),
            original
        );
    }
}

#[test]
fn reflow_uses_verified_targets_and_never_transplants_old_rectangles_or_ink() {
    use crate::marks::tests::marks;
    use serde_json::json;
    for (same_source, missing, expected) in [(true, false, 1), (true, true, 0), (false, false, 0)] {
        let dir = tempfile::tempdir().unwrap();
        let store = Library::new(dir.path().into());
        let link = Link::parse(URL).unwrap().with_identity(Uuid::new_v4());
        let mut original = marks("legato", 0.4);
        let bounds = json!({"x0":1,"x1":2,"y0":1,"y1":2});
        original.annotations[0]
            .boxes
            .push(serde_json::from_value(json!({"page":1,"bounds":bounds})).unwrap());
        let mut group = original.annotations[0].clone();
        group.id = "group".into();
        group.targets.push(ossia_types::SelectionTarget::Element {
            element_id: "missing".into(),
        });
        original.annotations.push(group);
        let publish = |page: &[u8], source: &[u8], omit: bool| {
            let mut data = snapshot(page);
            data.render.manifest.source_hash = ContentHash::of(source);
            let staged = store.fixture(&link, page);
            let mut regions = vec![
                json!({"locator":json!(original.annotations[0].targets[0])["locator"],"systemIndex":0,"bounds":bounds}),
            ];
            if omit {
                regions.clear();
            }
            let geometry = json!({"renderKey":data.render.render_key,"sourceHash":data.render.manifest.source_hash,
                "pages":[{"page":1,"capability":"measure","regions":regions,"elements":[]}]});
            fs::write(
                store.partial(&staged.entry.id).join("geometry.json"),
                geometry.to_string(),
            )
            .unwrap();
            let mut next = store.staged_record(&link, &data).unwrap();
            store.publish(&link, &mut next, None).unwrap();
            next
        };
        let old = publish(b"old", b"a", false);
        store
            .save_marks(old.key().clone(), MarkEdit::addition(original.clone()))
            .unwrap();
        let new = publish(b"new", if same_source { b"a" } else { b"b" }, missing);
        let copied = store.marks.load(new.key()).unwrap().transferable();
        assert_eq!(copied.annotations.len(), expected);
        assert!(copied.annotations.iter().all(|n| n.boxes.is_empty()));
        assert!(copied.strokes.is_empty());
        assert_eq!(
            store.marks.load(old.key()).unwrap().transferable(),
            original
        );
    }
}

#[test]
fn disk_full_at_index_commit_rolls_back_seed_and_preserves_playable_original() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let link = Link::parse(URL).unwrap().with_identity(Uuid::new_v4());
    let first = store.save_fixture(&link, b"page");
    store
        .finish(first.edition, Ok(audio_fixture(&store)))
        .unwrap();
    let original = crate::marks::tests::marks("hold", 0.2);
    let key = first.entry.mark_key.unwrap();
    store
        .save_marks(key.clone(), MarkEdit::addition(original.clone()))
        .unwrap();
    let mut data = snapshot(b"page");
    data.head = Some(ossia_types::VersionId::new());
    store.fixture(&link, b"page");
    let mut next = store.staged_record(&link, &data).unwrap();
    let result = store.publish_with(&link, &mut next, None, |records| {
        assert!(store.marks.exists(records[0].key()));
        Err(io::Error::from(io::ErrorKind::StorageFull).into())
    });
    assert_eq!(result, Err(Error::NoSpace));
    let restarted = Library::new(store.root.clone());
    assert!(!restarted.marks.exists(next.key()));
    assert!(!restarted.root.join(next.folder.to_string()).exists());
    let list = restarted.verify().unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].marks_pending);
    assert_eq!(list[0].offline.state, State::Playable);
    assert_eq!(restarted.marks.load(&key).unwrap().transferable(), original);
    assert_eq!(
        restarted.open_saved(first.entry.id).unwrap().edition,
        first.edition
    );
}

#[test]
fn archive_merges_the_last_remote_edit_with_a_concurrent_local_edit_before_migration() {
    use crate::marks::tests::{marks, snapshot as remote};
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let link = Link::parse(URL).unwrap().with_identity(Uuid::new_v4());
    let first = store.save_fixture(&link, b"page");
    let key = first.entry.mark_key.unwrap();
    let base = marks("first", 0.1);
    store
        .marks
        .load(&key)
        .unwrap()
        .reconcile(&store.marks, &key, remote(base.clone(), None), false)
        .unwrap();
    let mut latest = base.clone();
    latest.strokes.extend(marks("", 0.2).strokes);
    latest.annotations[0].text = "remote".into();
    let mut local = base.clone();
    local.strokes.extend(marks("", 0.3).strokes);
    let edit = serde_json::from_value(serde_json::json!({"previous":base,"marks":local})).unwrap();
    store.save_marks(key.clone(), edit).unwrap();
    let mut next = store.fixture(&link, b"different layout");
    let mut wrong = remote(latest.clone(), None);
    wrong.head_version_id = Some(ossia_types::VersionId::new());
    assert_eq!(
        store.publish(&link, &mut next, Some(wrong)),
        Err(Error::VersionChanged)
    );
    assert_eq!(store.marks.load(&key).unwrap().transferable(), local);
    store
        .publish(&link, &mut next, Some(remote(latest.clone(), None)))
        .unwrap();
    let reopened = Library::new(store.root);
    let entries = reopened.list().unwrap();
    assert!(entries[1].archived && entries[1].protected);
    latest.strokes.extend(marks("", 0.3).strokes);
    assert_eq!(reopened.marks.load(&key).unwrap().transferable(), latest);
    assert!(
        reopened
            .marks
            .load(next.key())
            .unwrap()
            .transferable()
            .strokes
            .is_empty()
    );
}
