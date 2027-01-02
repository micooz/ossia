use super::*;
use crate::library::tests::{PRIVATE, save};

#[test]
fn desktop_removal_skips_the_reader_and_keeps_independent_drawings() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    for (index, data) in [b"first", b"other", b"today"].into_iter().enumerate() {
        save(&store, PRIVATE, data);
        let mut records = store.records().unwrap();
        assert_eq!(records.len(), index + 1);
        records[0].entry.version_id = Some(ossia_types::VersionId::new());
        store.persist(&records).unwrap();
    }
    let records = store.records().unwrap();
    let (current, old, pinned) = (&records[0], &records[1], &records[2]);
    assert_eq!(current.entry.imported_at, pinned.entry.imported_at);
    assert!(pinned.syncable() && old.syncable());
    store.open_saved(pinned.entry.id.clone()).unwrap();
    let mut drawing = crate::marks::tests::marks("test", 0.3);
    drawing.annotations.clear();
    store
        .save_marks(old.key().clone(), MarkEdit::addition(drawing.clone()))
        .unwrap();
    store.prune(current, &HashSet::new()).unwrap();
    assert_eq!(store.list().unwrap().len(), 3);
    assert!(store.lookup(&old.entry.id).unwrap().entry.retained);
    assert!(store.lookup(&pinned.entry.id).unwrap().syncable());
    store.close(pinned.folder).unwrap();
    store.prune(current, &HashSet::new()).unwrap();
    assert_eq!(store.list().unwrap().len(), 2);
    assert!(!store.root.join(pinned.folder.to_string()).exists());
    assert_eq!(store.marks.load(old.key()).unwrap().visible(), &drawing);
    assert_eq!(
        store.prune(pinned, &HashSet::new()),
        Err(Error::VersionChanged)
    );
}

#[test]
fn https_desktop_links_resolve_to_the_same_pairing_target() {
    let secure = PRIVATE.replace("http://", "https://");
    assert_eq!(Link::parse(&secure).unwrap().url(), PRIVATE);
}
