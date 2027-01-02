use super::*;
use crate::library::tests::{PRIVATE, PUBLIC, save};
use crate::marks::tests::marks;
use ossia_types::ScoreMarks;
use serde_json::json;

fn edit(
    store: &Library,
    key: &ContentHash,
    previous: ScoreMarks,
    marks: ScoreMarks,
) -> serde_json::Value {
    let edit = serde_json::from_value(json!({"previous":previous,"marks":marks})).unwrap();
    json!(store.save_marks(key.clone(), edit).unwrap())
}

#[test]
fn durable_edit_restart_same_layout_reimport_and_public_isolation() {
    for (url, syncable) in [(PRIVATE, true), (PUBLIC, false)] {
        let dir = tempfile::tempdir().unwrap();
        let store = Library::new(dir.path().into());
        let opened = save(&store, url, b"page");
        let key = opened.entry.mark_key.unwrap();
        let first = marks("offline", 0.3);
        let view = edit(&store, &key, ScoreMarks::default(), first.clone());
        assert_eq!(view["pending"], syncable);
        let store = Library::new(store.root);
        let restored = store.open_saved(opened.entry.id).unwrap().marks.unwrap();
        assert_eq!(json!(restored)["marks"], json!(first));
        assert_eq!(json!(restored)["syncable"], syncable);
        if !syncable {
            assert_eq!(
                store.sync_marks(key.clone()).unwrap_err(),
                Error::VersionChanged
            );
        }
        let same = save(&store, url, b"page");
        assert_eq!(json!(same.marks.unwrap())["marks"], json!(first));
        assert_eq!(store.list().unwrap().len(), 1);
        let other = save(&store, url, b"new layout");
        assert_eq!(
            json!(other.marks.unwrap())["marks"],
            json!(ScoreMarks::default())
        );
        let old = store
            .list()
            .unwrap()
            .into_iter()
            .find(|e| e.archived)
            .unwrap();
        let retained = store.open_saved(old.id).unwrap().marks.unwrap();
        assert_eq!(json!(retained)["marks"], json!(first));
        assert_eq!(json!(retained)["syncable"], false);
        let returned = save(&store, url, b"page");
        assert_eq!(json!(returned.marks.unwrap())["marks"], json!(first));
        assert_eq!(store.list().unwrap().len(), 1);
    }
}

#[test]
fn unreadable_journal_is_never_overwritten_or_discarded() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let opened = save(&store, PRIVATE, b"page");
    let key = opened.entry.mark_key.unwrap();
    fs::write(store.root.join(format!("marks-{key}.json")), b"broken").unwrap();
    assert!(store.open_saved(opened.entry.id).unwrap().marks.is_none());
    assert_eq!(store.marks.has_content(&key), Err(Error::Corrupt));
    assert!(
        store
            .save_marks(
                key.clone(),
                serde_json::from_value(
                    json!({"previous":ScoreMarks::default(),"marks":marks("new",0.2)})
                )
                .unwrap()
            )
            .is_err()
    );
    assert_eq!(
        fs::read(store.root.join(format!("marks-{key}.json"))).unwrap(),
        b"broken"
    );
}

#[test]
fn delayed_edit_rebases_and_conflicts_survive_restart_and_resolution() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let opened = save(&store, PRIVATE, b"page");
    let key = opened.entry.mark_key.unwrap();
    let initial = marks("initial", 0.1);
    let local = marks("local", 0.2);
    let remote = marks("remote", 0.3);
    edit(&store, &key, ScoreMarks::default(), remote.clone());
    let view = edit(&store, &key, initial, local.clone());
    assert_eq!(view["conflicts"].as_array().unwrap().len(), 2);
    assert_eq!(view["marks"], json!(remote));
    let store = Library::new(store.root);
    let mut result = json!(store.open_saved(opened.entry.id).unwrap().marks.unwrap());
    assert_eq!(result["conflicts"].as_array().unwrap().len(), 2);
    for conflict in view["conflicts"].as_array().unwrap() {
        let resolution = serde_json::from_value(json!({
            "previous":result["marks"], "marks":result["marks"],
            "resolution":{"id":conflict["id"],"local":true}
        }))
        .unwrap();
        result = json!(store.save_marks(key.clone(), resolution).unwrap());
    }
    assert_eq!(result["marks"], json!(local));
    assert_eq!(result["pending"], true);
    assert_eq!(result["conflicts"], json!([]));
}

#[test]
#[ignore = "requires an isolated LAN score and a version change between the two phases"]
fn live_archive_race() {
    let root = std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_MOBILE_DIR").unwrap());
    let url = std::env::var("OSSIA_TEST_SCORE_URL").unwrap();
    for (name, page) in [("first", 8), ("second", 1)] {
        let store = Library::new(root.join(name));
        if std::env::var("OSSIA_RACE").unwrap() == "seed" {
            let open = store.open_link(&url).unwrap();
            assert_eq!(
                store.prepare(open.edition, |_, _| {}).unwrap().state,
                State::Playable
            );
            let key = open.entry.mark_key.unwrap();
            let mut ink = marks("temp", 0.25);
            ink.annotations.clear();
            ink.strokes[0].page = page;
            store
                .save_marks(key.clone(), MarkEdit::addition(ink))
                .unwrap();
            let synced = store.sync_marks(key).unwrap();
            assert_eq!(
                json!(synced)["marks"]["strokes"].as_array().unwrap().len(),
                if page == 8 { 1 } else { 2 }
            );
        } else {
            let old = store
                .open_saved(store.list().unwrap()[0].id.clone())
                .unwrap();
            if name == "first" {
                assert!(store.refresh(old.entry.id).unwrap().updated);
            } else {
                store.open_link(&url).unwrap();
            }
            let store = Library::new(store.root);
            let archive = store
                .list()
                .unwrap()
                .into_iter()
                .find(|e| e.archived)
                .unwrap();
            let restored = store.open_saved(archive.id).unwrap();
            let ink = store
                .marks
                .load(restored.entry.mark_key.as_ref().unwrap())
                .unwrap()
                .transferable();
            let mut pages = ink.strokes.iter().map(|s| s.page).collect::<Vec<_>>();
            pages.sort();
            eprintln!("{name} archived pages {pages:?}");
            assert_eq!(pages, vec![1, 8]);
        }
    }
}
