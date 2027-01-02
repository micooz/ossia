use super::*;
use crate::library::tests::{PRIVATE, PUBLIC, audio_fixture, save};
use crate::marks::tests::marks;

fn target(opened: &Opened) -> Option<(ContentHash, u64)> {
    Some((opened.entry.id.clone(), opened.entry.saved_at))
}

#[test]
fn removal_rechecks_reader_jobs_and_revision_and_preserves_shared_samples() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let old = save(&store, PRIVATE, b"old");
    let a = save(&store, PRIVATE, b"a");
    let b = save(&store, PUBLIC, b"b");
    for item in [&a, &b] {
        store
            .finish(item.edition, Ok(audio_fixture(&store)))
            .unwrap();
    }
    store.close(a.edition).unwrap();
    assert_eq!(store.clean(target(&b)), Err(Error::Busy));
    store.close(b.edition).unwrap();
    for lock in [&store.imports, &store.downloads] {
        let _guard = lock.lock().unwrap();
        assert_eq!(store.clean(None), Err(Error::Busy));
    }
    assert_eq!(store.clean(target(&old)), Err(Error::VersionChanged));
    let sample = store
        .root
        .join("audio")
        .join(ContentHash::of(b"sample").as_str());
    let partial = store.partial(&a.entry.id);
    fs::create_dir(&partial).unwrap();
    fs::write(partial.join("1.svg"), b"partial").unwrap();
    assert_eq!(store.clean(None).unwrap(), 7);
    assert!(!partial.exists());
    assert!(store.clean(target(&a)).unwrap() > 0);
    assert!(!store.root.join(a.edition.to_string()).exists());
    assert!(sample.exists());
    assert_eq!(store.verify().unwrap()[0].offline.state, State::Playable);
    store.clean(target(&b)).unwrap();
    assert!(!sample.exists());
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn cleanup_cannot_discard_pending_local_archived_or_unreadable_journals() {
    for url in [PRIVATE, PUBLIC] {
        let dir = tempfile::tempdir().unwrap();
        let store = Library::new(dir.path().into());
        let a = save(&store, url, b"first");
        let key = a.entry.mark_key.clone().unwrap();
        store
            .save_marks(key.clone(), MarkEdit::addition(marks("retain", 0.1)))
            .unwrap();
        store.close(a.edition).unwrap();
        assert_eq!(store.clean(target(&a)), Err(Error::Protected));
        let b = save(&store, url, b"next");
        store.close(b.edition).unwrap();
        let archive = store
            .list()
            .unwrap()
            .into_iter()
            .find(|r| r.archived)
            .unwrap();
        assert!(archive.protected);
        assert_eq!(
            store.clean(Some((archive.id.clone(), archive.saved_at))),
            Err(Error::Protected)
        );
        store.clean(target(&b)).unwrap();
        assert!(store.root.join(a.edition.to_string()).exists());
        fs::write(store.marks.mark_path(&key), b"broken").unwrap();
        assert_eq!(
            store.clean(Some((archive.id, archive.saved_at))),
            Err(Error::Corrupt)
        );
        assert_eq!(store.list().unwrap().len(), 1);
    }
}

#[test]
fn full_disk_and_quota_are_distinct_from_other_io_failures() {
    for kind in [io::ErrorKind::StorageFull, io::ErrorKind::QuotaExceeded] {
        assert_eq!(Error::from(io::Error::from(kind)), Error::NoSpace);
    }
    assert_eq!(
        Error::from(io::Error::from(io::ErrorKind::PermissionDenied)),
        Error::Storage
    );
}

#[test]
fn removing_one_score_leaves_other_unfinished_downloads_for_explicit_cleanup() {
    let dir = tempfile::tempdir().unwrap();
    let store = Library::new(dir.path().into());
    let opened = save(&store, PRIVATE, b"page");
    store
        .finish(opened.edition, Ok(audio_fixture(&store)))
        .unwrap();
    store.close(opened.edition).unwrap();
    let other = ContentHash::of(b"other");
    let partial = store.partial(&other);
    let sample = store.root.join("audio").join(other.as_str());
    fs::create_dir(&partial).unwrap();
    fs::write(&sample, b"other").unwrap();
    store.clean(target(&opened)).unwrap();
    assert!(partial.exists() && sample.exists());
    assert_eq!(store.clean(None).unwrap(), 5);
    assert!(!partial.exists() && !sample.exists());
}
