use super::*;
use crate::marks::tests::{marks, snapshot};

#[test]
fn retry_keeps_the_original_upload_until_the_receipt_releases_newer_edits() {
    let dir = tempfile::tempdir().unwrap();
    let store = MarkStore::new(dir.path().into());
    let key = ContentHash::of(b"layout");
    let mut journal = store.load(&key).unwrap();
    let initial = marks("first", 0.2);
    journal.local = initial.clone();
    let remote = snapshot(ScoreMarks::default(), None);
    let first = journal
        .reconcile(&store, &key, remote.clone(), true)
        .unwrap()
        .unwrap();

    let mut reopened = store.load(&key).unwrap();
    let newer = marks("second", 0.2);
    reopened
        .edit(MarkEdit {
            previous: initial.clone(),
            marks: newer.clone(),
            resolution: None,
        })
        .unwrap();
    store.save(&key, &mut reopened).unwrap();
    let retry = reopened
        .reconcile(&store, &key, remote, true)
        .unwrap()
        .unwrap();
    assert_eq!(retry.operation, first.operation);
    assert_eq!(retry.marks, initial);

    let receipt = snapshot(initial, Some(first.operation));
    assert!(
        reopened
            .reconcile(&store, &key, receipt.clone(), false)
            .unwrap()
            .is_none()
    );
    let mut later = store.load(&key).unwrap();
    let next = later
        .reconcile(&store, &key, receipt, true)
        .unwrap()
        .unwrap();
    assert_ne!(next.operation, first.operation);
    assert_eq!(next.marks, newer);
}
