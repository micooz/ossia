use super::*;
use serde_json::json;

pub(crate) fn marks(text: &str, x: f64) -> ScoreMarks {
    serde_json::from_value(json!({
        "annotations":[{"id":"one","text":text,"targets":[{"kind":"measure","locator":{"staffIndex":0,"measureStart":1,"measureEnd":1,"voice":null}}]}],
        "strokes":[{"page":1,"width":0.004,"points":[{"x":x,"y":0.2}]}]
    })).unwrap()
}

pub(crate) fn snapshot(marks: ScoreMarks, receipt: Option<Uuid>) -> MarkSnapshot {
    MarkSnapshot {
        render_key: ContentHash::of(b"page"),
        head_version_id: None,
        revision: ContentHash::of(b"remote"),
        receipt,
        marks,
    }
}

#[test]
fn receipt_after_crash_prevents_resurrection_and_preserves_later_local_edits() {
    let dir = tempfile::tempdir().unwrap();
    let store = MarkStore::new(dir.path().into());
    let key = ContentHash::of(b"page");
    let sent = marks("sent", 0.1);
    let mut file = store.load(&key).unwrap();
    file.local = sent.clone();
    let operation = Uuid::new_v4();
    file.flight = Some(MarkWrite {
        expected: ContentHash::of(b"expected"),
        operation,
        marks: sent.clone(),
    });
    store.save(&key, &mut file).unwrap();
    let mut next = sent.clone();
    next.strokes.extend(marks("unused", 0.5).strokes);
    file.edit(MarkEdit {
        previous: sent,
        marks: next,
        resolution: None,
    })
    .unwrap();
    store.save(&key, &mut file).unwrap();
    let store = MarkStore::new(store.root);
    let mut recovered = store.load(&key).unwrap();
    recovered.receive(snapshot(ScoreMarks::default(), Some(operation)));
    assert!(recovered.local.annotations.is_empty());
    assert_eq!(recovered.local.strokes, marks("unused", 0.5).strokes);
    assert!(recovered.pending());
    assert!(recovered.conflicts.is_empty());
}

#[test]
fn only_confirmed_rejection_releases_the_operation_for_correction() {
    let dir = tempfile::tempdir().unwrap();
    let store = MarkStore::new(dir.path().into());
    let key = &ContentHash::of(b"page");
    let mut file = store.load(key).unwrap();
    file.local = marks("corrected", 0.3);
    let operation = Uuid::new_v4();
    file.flight = Some(MarkWrite {
        expected: ContentHash::of(b"expected"),
        operation,
        marks: marks("original", 0.2),
    });
    store.save(key, &mut file).unwrap();
    for error in [
        Error::Unavailable,
        Error::Corrupt,
        Error::Interrupted,
        Error::SourceChanged,
        Error::Rejected,
    ] {
        let mut journal = store.load(key).unwrap();
        journal.failed(&store, key, error).unwrap();
        assert!(journal.pending());
        let saved = store.load(key).unwrap();
        assert_eq!(saved.local, file.local);
        assert_eq!(
            saved.flight.map(|w| w.operation),
            (error != Error::Rejected).then_some(operation)
        );
    }
}

impl MarkEdit {
    pub(crate) fn addition(marks: ScoreMarks) -> Self {
        Self {
            previous: ScoreMarks::default(),
            marks,
            resolution: None,
        }
    }
}

#[test]
fn a_synced_conflict_blocks_removal_and_only_unrelated_marks_transfer() {
    let dir = tempfile::tempdir().unwrap();
    let store = MarkStore::new(dir.path().into());
    let key = ContentHash::of(b"conflict");
    let mut file = store.load(&key).unwrap();
    file.base = marks("base", 0.1);
    file.local = marks("local", 0.2);
    let mut remote = marks("desktop", 0.3);
    let mut other = remote.annotations[0].clone();
    other.id = "two".into();
    remote.annotations.push(other.clone());
    file.receive(snapshot(remote, None));
    assert!(!file.pending());
    assert!(file.blocks_removal(true));
    assert_eq!(file.conflicts.len(), 2);
    assert_eq!(
        file.transferable(),
        ScoreMarks {
            annotations: vec![other],
            strokes: vec![]
        }
    );
}
