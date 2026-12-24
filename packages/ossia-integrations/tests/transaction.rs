use super::*;

#[test]
fn failed_final_write_restores_existing_and_removes_created_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("config"), "original").unwrap();
    let files = ["config", "skill", "command"].map(|name| {
        let mut file = File::read(root.join(name)).unwrap();
        file.after = Some(b"new".to_vec());
        file
    });
    fs::create_dir(root.join("command")).unwrap();
    assert!(FileTransaction::default().apply(files).is_err());
    assert_eq!(fs::read_to_string(root.join("config")).unwrap(), "original");
    assert!(!root.join("skill").exists());
    assert!(root.join("command").is_dir());
}

#[test]
fn store_failure_restores_all_successful_profiles_but_preserves_concurrent_edits() {
    let dir = tempfile::tempdir().unwrap();
    let mut pending = FileTransaction::default();
    for name in ["a", "b", "c"] {
        let path = dir.path().join(name);
        fs::write(&path, "before").unwrap();
        let mut file = File::read(path).unwrap();
        file.after = if name == "a" {
            None
        } else {
            Some(b"after".to_vec())
        };
        let tx = FileTransaction::default();
        tx.apply([file]).unwrap();
        pending.append(tx);
    }
    fs::write(dir.path().join("b"), "user edit").unwrap();
    let error = pending
        .finish(Err(record::storage("store write failed")))
        .unwrap_err();
    assert!(error.message.contains("rollback failed"));
    for (name, expected) in [("a", "before"), ("b", "user edit"), ("c", "before")] {
        assert_eq!(fs::read_to_string(dir.path().join(name)).unwrap(), expected);
    }
}

#[cfg(unix)]
#[test]
fn a_link_substituted_after_inspection_is_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config");
    let target = dir.path().join("original");
    fs::write(&path, "before").unwrap();
    let mut file = File::read(path.clone()).unwrap();
    file.after = Some(b"after".to_vec());
    fs::rename(&path, &target).unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();
    assert!(FileTransaction::default().apply([file]).is_err());
    assert!(path.is_symlink());
    assert_eq!(fs::read_to_string(&target).unwrap(), "before");
}

#[cfg(unix)]
#[test]
fn existing_links_are_replaced_as_before_and_restored_on_record_failure() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config");
    let target = dir.path().join("original");
    fs::write(&target, "before").unwrap();
    std::os::unix::fs::symlink("original", &path).unwrap();
    let mut file = File::read(path.clone()).unwrap();
    file.after = Some(b"after".to_vec());
    let tx = FileTransaction::default();
    tx.apply([file]).unwrap();
    assert!(!path.is_symlink());
    assert_eq!(fs::read_to_string(&path).unwrap(), "after");
    assert_eq!(fs::read_to_string(&target).unwrap(), "before");
    assert!(tx.finish(Err(record::storage("store failure"))).is_err());
    assert_eq!(fs::read_link(&path).unwrap(), PathBuf::from("original"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "before");
}
