use super::*;
use crate::library::tests::{PRIVATE, save};

#[test]
fn legacy_archive_follows_verified_journal_parent_even_after_address_change() {
    for detached in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let store = Library::new(dir.path().into());
        let prior = save(&store, PRIVATE, b"before");
        let old_key = prior.entry.mark_key.unwrap();
        store
            .save_marks(
                old_key.clone(),
                MarkEdit::addition(crate::marks::tests::marks("note", 0.2)),
            )
            .unwrap();
        let current = save(&store, PRIVATE, b"after");
        let mut records = store.records().unwrap();
        records[1].entry.url = PRIVATE.replace("192.168.1.9", "192.168.1.20");
        for r in &mut records {
            r.entry.imported_at = 0;
            r.entry.modified_at = 0;
            r.entry.score_id = None;
            r.entry.library_id = None;
        }
        if detached {
            records[1].entry.mark_key = Some(ContentHash::of(b"unrelated"))
        }
        store.persist(&records).unwrap();
        let migrated = store.list().unwrap();
        assert_eq!(migrated[0].modified_at, current.entry.saved_at);
        assert!(migrated[1].retained);
        if detached {
            assert_ne!(migrated[0].score_id, migrated[1].score_id);
            assert!(migrated[1].library_id.is_none());
        } else {
            assert_eq!(migrated[0].score_id, migrated[1].score_id);
            assert_eq!(migrated[0].library_id, migrated[1].library_id);
            assert_eq!(migrated[0].imported_at, prior.entry.saved_at);
            assert!(store.marks.exists(&old_key));
        }
        assert!(!store.records().unwrap()[1].syncable());
    }
}
