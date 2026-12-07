use super::*;

#[test]
fn old_release_is_used_until_all_target_files_are_present() {
    let old_files = &[("old.onnx", 3, "old")];
    let new_files = &[("new.onnx", 3, "new"), ("metadata.json", 2, "new")];
    let releases = [
        Release {
            repository: "test",
            revision: "old",
            adapter_version: "1",
            files: old_files,
        },
        Release {
            repository: "test",
            revision: "new",
            adapter_version: "2",
            files: new_files,
        },
    ];
    let home = tempfile::tempdir().unwrap();
    let old = release_dir(home.path(), &releases[0]);
    let new = release_dir(home.path(), &releases[1]);
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&new).unwrap();
    std::fs::write(old.join("old.onnx"), b"old").unwrap();
    std::fs::write(new.join("new.onnx"), b"new").unwrap();
    assert_eq!(
        installed_from(home.path(), &releases).unwrap().revision,
        "old"
    );
    std::fs::write(new.join("metadata.json"), b"{}").unwrap();
    assert_eq!(
        installed_from(home.path(), &releases).unwrap().revision,
        "new"
    );
}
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
