use super::*;

#[test]
fn library_identity_persists_on_reopen_and_distinguishes_data_directories() {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("first");
    let id = Library::open(&home).unwrap().library_id().to_owned();
    assert_eq!(Library::open(&home).unwrap().library_id(), id);
    let other = Library::open(&root.path().join("second")).unwrap();
    assert_ne!(other.library_id(), id);
}

#[test]
fn library_identity_must_be_a_single_uuid() {
    for sql in [
        "DELETE FROM library_meta",
        "UPDATE library_meta SET library_id = 'invalid'",
        "INSERT INTO library_meta VALUES ('f3d1c4e2-ead6-4ef3-a465-742ee5947700')",
    ] {
        let root = tempfile::tempdir().unwrap();
        let library = Library::open(root.path()).unwrap();
        library.db().unwrap().execute(sql, []).unwrap();
        drop(library);
        let error = Library::open(root.path()).err().unwrap();
        assert_eq!(error.code, ErrorCode::StorageError);
    }
}
