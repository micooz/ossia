use super::*;
use std::fs::{self, File};

#[test]
fn selects_newest_complete_compatible_release() {
    const OLD_FILES: &[(&str, u64, &str)] = &[("old.onnx", 3, "old")];
    const NEW_FILES: &[(&str, u64, &str)] = &[("new.onnx", 4, "new")];
    let releases = [
        Release {
            repository: "test",
            revision: "old",
            files: OLD_FILES,
        },
        Release {
            repository: "test",
            revision: "new",
            files: NEW_FILES,
        },
    ];
    let home = tempfile::tempdir().unwrap();
    let old = release_dir(home.path(), &releases[0]);
    let new = release_dir(home.path(), &releases[1]);
    fs::create_dir_all(&old).unwrap();
    fs::create_dir_all(&new).unwrap();
    fs::write(old.join("old.onnx"), b"old").unwrap();
    fs::write(new.join("new.onnx"), b"bad").unwrap();
    assert_eq!(
        installed_from(home.path(), &releases).unwrap().revision,
        "old"
    );
    fs::write(new.join("new.onnx"), b"good").unwrap();
    assert_eq!(
        installed_from(home.path(), &releases).unwrap().revision,
        "new"
    );
}

#[test]
fn installed_requires_both_files_at_the_pinned_revision_with_expected_sizes() {
    let home = tempfile::tempdir().unwrap();
    let dir = model_dir(home.path());
    assert!(dir.starts_with(home.path().join("models/audio/beat-this")));
    assert_eq!(dir.file_name().unwrap(), REVISION);
    assert!(!installed(home.path()));
    fs::create_dir_all(&dir).unwrap();
    for (name, size, _) in FILES {
        let file = File::create(dir.join(name)).unwrap();
        file.set_len(size).unwrap();
        if name == FILES[0].0 {
            assert!(!installed(home.path()));
        }
    }
    assert_eq!(installed(home.path()), crate::audio_models::supported());
    File::create(dir.join(FILES[1].0))
        .unwrap()
        .set_len(1)
        .unwrap();
    assert!(!installed(home.path()));
}
