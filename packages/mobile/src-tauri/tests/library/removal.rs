use super::*;
use crate::library::tests::{PRIVATE, PUBLIC, audio_fixture, save};

#[test]
fn batch_confirmation_is_stale_after_a_new_mark_and_deletes_whole_groups() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let a = save(&store, PRIVATE, b"before");
    let key = a.entry.mark_key.unwrap();
    store
        .save_marks(
            key.clone(),
            MarkEdit::addition(crate::marks::tests::marks("note", 0.2)),
        )
        .unwrap();
    let b = save(&store, PRIVATE, b"after");
    let c = save(&store, PUBLIC, b"public");
    let ids = vec![b.entry.id.clone(), c.entry.id];
    let plan = store.removal_plan(&ids).unwrap();
    assert_eq!(plan.at_risk, 1);
    assert_eq!(store.remove_scores(&ids, &plan.token), Err(Error::Busy));
    store.close(c.edition).unwrap();
    store
        .save_marks(
            b.entry.mark_key.unwrap(),
            MarkEdit::addition(crate::marks::tests::marks("next", 0.6)),
        )
        .unwrap();
    assert_eq!(
        store.remove_scores(&ids, &plan.token),
        Err(Error::VersionChanged)
    );
    assert_eq!(store.list().unwrap().len(), 3);
    let confirmed = store.removal_plan(&ids).unwrap();
    assert_eq!(confirmed.at_risk, 1);
    store.remove_scores(&ids, &confirmed.token).unwrap();
    assert!(store.list().unwrap().is_empty());
    assert!(!store.marks.exists(&key));
    for edition in [a.edition, b.edition, c.edition] {
        assert!(!store.root.join(edition.to_string()).exists());
    }
    assert!(store.sync_score(b.entry.id, |_, _| {}).is_err());
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn batch_preserves_shared_samples_then_frees_only_unused_content() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let a = save(&store, PRIVATE, b"work");
    let b = save(&store, PUBLIC, b"public");
    for e in [&a, &b] {
        store.finish(e.edition, Ok(audio_fixture(&store))).unwrap();
    }
    store.close(b.edition).unwrap();
    let sample = store
        .root
        .join("audio")
        .join(ContentHash::of(b"sample").as_str());
    let before = store.storage_bytes().unwrap();
    let ids = vec![a.entry.id];
    store
        .remove_scores(&ids, &store.removal_plan(&ids).unwrap().token)
        .unwrap();
    assert!(sample.exists());
    assert!(store.storage_bytes().unwrap() < before);
    let ids = vec![b.entry.id];
    store
        .remove_scores(&ids, &store.removal_plan(&ids).unwrap().token)
        .unwrap();
    assert!(!sample.exists());
}
