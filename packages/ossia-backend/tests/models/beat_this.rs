use super::*;
use std::fs::{self, File};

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
