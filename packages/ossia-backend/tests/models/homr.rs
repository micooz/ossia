use super::*;

#[test]
fn selects_old_compatible_release_until_target_is_complete() {
    let models = &[Model {
        archive: "x.zip",
        archive_size: 1,
        archive_sha256: "x",
        file: "model.onnx",
        size: 3,
        sha256: "x",
    }];
    let releases = [
        Release {
            revision: "old",
            version: "old",
            models,
        },
        Release {
            revision: "new",
            version: "new",
            models,
        },
    ];
    let home = tempfile::tempdir().unwrap();
    let old = release_path(home.path(), &releases[0]);
    let new = release_path(home.path(), &releases[1]);
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("model.onnx"), b"old").unwrap();
    assert_eq!(
        installed_from(home.path(), &releases).unwrap().revision,
        "old"
    );
    std::fs::create_dir_all(&new).unwrap();
    std::fs::write(new.join("model.onnx"), b"x").unwrap();
    assert_eq!(
        installed_from(home.path(), &releases).unwrap().revision,
        "old"
    );
    std::fs::write(new.join("model.onnx"), b"new").unwrap();
    assert_eq!(
        installed_from(home.path(), &releases).unwrap().revision,
        "new"
    );
}

#[test]
fn verification_detects_corruption_and_cancellation() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("model.onnx");
    std::fs::write(&file, b"abc").unwrap();
    let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    verify_file(&file, 3, hash, &|| Ok(())).unwrap();
    assert!(verify_file(&file, 2, hash, &|| Ok(())).is_err());
    assert!(verify_file(&file, 3, "wrong", &|| Ok(())).is_err());
    assert_eq!(
        verify_file(&file, 3, hash, &|| Err(io::Error::other("cancelled")))
            .unwrap_err()
            .to_string(),
        "cancelled"
    );
}

#[test]
fn incomplete_runtime_is_not_installed() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!installed(dir.path()));
}
