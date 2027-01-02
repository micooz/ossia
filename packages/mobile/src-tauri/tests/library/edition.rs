use super::*;
use crate::library::tests::{PRIVATE, PUBLIC, save};

#[test]
fn preview_checks_revision_and_does_not_change_the_open_edition() {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::new(dir.path().into());
    let first = save(&library, PRIVATE, b"first");
    let other = save(&library, PUBLIC, b"other");
    let id = &first.entry.id;
    let time = first.entry.saved_at;
    assert_eq!(library.first_page(id, time).unwrap(), "first");
    assert_eq!(library.first_page(id, time + 1), Err(Error::VersionChanged));
    assert_eq!(
        library
            .resource(&format!("/{}/1.svg", other.edition))
            .unwrap()
            .1,
        b"other"
    );
    assert!(
        library
            .resource(&format!("/{}/1.svg", first.edition))
            .is_none()
    );
    library.close(other.edition).unwrap();
    assert_eq!(library.first_page(id, time).unwrap(), "first");
    assert!(!library.reader.is_open().unwrap());
}

#[test]
fn preview_rejects_tampered_or_missing_page_and_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::new(dir.path().into());
    let first = save(&library, PRIVATE, b"first");
    let folder = dir.path().join(first.edition.to_string());
    let preview = || library.first_page(&first.entry.id, first.entry.saved_at);
    fs::write(folder.join("1.svg"), b"other").unwrap();
    assert_eq!(preview(), Err(Error::Corrupt));
    fs::remove_file(folder.join("1.svg")).unwrap();
    assert_eq!(preview(), Err(Error::Corrupt));
    fs::write(folder.join("1.svg"), b"first").unwrap();
    fs::write(folder.join("render.json"), b"{}").unwrap();
    assert_eq!(preview(), Err(Error::Corrupt));
}
