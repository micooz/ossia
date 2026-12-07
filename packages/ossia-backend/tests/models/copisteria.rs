use super::*;
use std::fs::{self, File};

#[test]
fn installation_requires_all_pinned_files_at_exact_sizes() {
    if !supported() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let dir = model_dir(home.path());
    fs::create_dir_all(&dir).unwrap();
    assert!(!installed(home.path()));
    for (name, size, _) in FILES {
        File::create(dir.join(name)).unwrap().set_len(size).unwrap();
    }
    assert!(installed(home.path()));
    File::create(dir.join(FILES[0].0))
        .unwrap()
        .set_len(FILES[0].1 - 1)
        .unwrap();
    assert!(!installed(home.path()));
}

#[test]
fn verification_detects_corruption_even_when_size_is_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("model");
    fs::write(&file, b"abc").unwrap();
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    verify_file(&file, 3, hash, &|| Ok(())).unwrap();
    fs::write(&file, b"abd").unwrap();
    assert_eq!(
        verify_file(&file, 3, hash, &|| Ok(())).unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
}
