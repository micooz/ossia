use super::*;

#[test]
fn only_document_and_score_events_trigger_reconciliation() {
    let root = Path::new("documents");
    let id: DocumentId = "00000000-0000-4000-8000-000000000001".parse().unwrap();
    let dir = root.join(id.to_string());
    assert_eq!(watched_document(root, &dir), Some(id));
    assert_eq!(watched_document(root, &dir.join("score.ly")), Some(id));
    for path in [
        "original/input.wav",
        "original/score.ly",
        "save.tmp",
        "score.ly/sub",
    ] {
        assert_eq!(watched_document(root, &dir.join(path)), None);
    }
}

#[test]
fn polling_ignores_originals_and_detects_same_timestamp_edits_and_recreation() {
    let root = tempfile::tempdir().unwrap();
    let id = DocumentId::new();
    let dir = root.path().join(id.to_string());
    fs::create_dir_all(dir.join("original")).unwrap();
    let source = dir.join("score.ly");
    fs::write(&source, b"abc").unwrap();
    let modified = source.metadata().unwrap().modified().unwrap();
    let scan = || scan_sources(root.path()).unwrap();
    let initial = scan();
    assert_eq!(initial[&id], Ok(ContentHash::of(b"abc")));
    fs::write(dir.join("original/input.wav"), b"audio").unwrap();
    assert_eq!(scan(), initial);
    fs::write(&source, b"def").unwrap();
    fs::File::options()
        .write(true)
        .open(&source)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let edited = scan();
    assert_ne!(edited, initial);
    fs::remove_file(&source).unwrap();
    assert_eq!(scan()[&id], Err(io::ErrorKind::NotFound));
    fs::write(&source, b"def").unwrap();
    assert_eq!(scan(), edited);
}
