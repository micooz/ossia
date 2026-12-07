use super::*;

static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn cleanup_waits_for_users_and_is_scoped_to_one_model() {
    let _test = TEST_LOCK.lock().unwrap();
    let home = tempfile::tempdir().unwrap();
    let user = shared(home.path(), "beat-this").unwrap();
    assert!(try_exclusive(home.path(), "beat-this").unwrap().is_none());
    assert!(try_exclusive(home.path(), "copisteria").unwrap().is_some());
    drop(user);
    assert!(try_exclusive(home.path(), "beat-this").unwrap().is_some());
}

#[test]
fn cleanup_preserves_old_files_while_in_use_or_target_is_corrupt() {
    let _test = TEST_LOCK.lock().unwrap();
    let home = tempfile::tempdir().unwrap();
    let old = home.path().join("old");
    let new = home.path().join("new");
    fs::create_dir_all(&old).unwrap();
    fs::create_dir_all(&new).unwrap();
    fs::write(old.join("model"), b"old").unwrap();
    fs::write(new.join("model"), b"bad").unwrap();
    let files = [(
        "model",
        3,
        "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437",
    )];
    let obsolete = [Obsolete::Directory(old.clone())];
    let user = shared(home.path(), "test-model").unwrap();
    assert!(!cleanup(home.path(), "test-model", &new, &files, &obsolete).unwrap());
    assert!(old.exists());
    drop(user);
    assert!(cleanup(home.path(), "test-model", &new, &files, &obsolete).is_err());
    assert!(old.exists());
    fs::write(new.join("model"), b"new").unwrap();
    assert!(cleanup(home.path(), "test-model", &new, &files, &obsolete).unwrap());
    assert!(!old.exists());
    assert_eq!(fs::read(new.join("model")).unwrap(), b"new");
}

#[test]
fn cleanup_only_removes_the_selected_variant() {
    let _test = TEST_LOCK.lock().unwrap();
    let home = tempfile::tempdir().unwrap();
    let old = home.path().join("old");
    let new = home.path().join("new");
    fs::create_dir_all(&old).unwrap();
    fs::create_dir_all(&new).unwrap();
    fs::write(old.join("x2"), b"old").unwrap();
    fs::write(old.join("x4"), b"old").unwrap();
    fs::write(new.join("x2"), b"new").unwrap();
    let files = [(
        "x2",
        3,
        "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437",
    )];
    let obsolete = [Obsolete::File(old.join("x2"))];
    assert!(cleanup(home.path(), "test-x2", &new, &files, &obsolete).unwrap());
    assert!(!old.join("x2").exists());
    assert!(old.join("x4").exists());
}

#[test]
fn mutation_waits_for_a_backend_without_lease_support() {
    let _test = TEST_LOCK.lock().unwrap();
    let home = tempfile::tempdir().unwrap();
    let library = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(home.path().join("library.lock"))
        .unwrap();
    FileExt::lock_exclusive(&library).unwrap();
    assert!(try_mutation(home.path(), "test-model").unwrap().is_none());
    let incompatible = shared(home.path(), "backend-capable-old-build").unwrap();
    assert!(try_mutation(home.path(), "test-model").unwrap().is_none());
    drop(incompatible);
    let marker = shared(home.path(), &capability_name()).unwrap();
    assert!(try_mutation(home.path(), "test-model").unwrap().is_some());
    drop(marker);
    assert!(try_mutation(home.path(), "test-model").unwrap().is_none());
    drop(library);
    assert!(try_mutation(home.path(), "test-model").unwrap().is_some());
}

#[test]
fn cleanup_waits_for_a_concurrent_model_publication() {
    let _test = TEST_LOCK.lock().unwrap();
    let home = tempfile::tempdir().unwrap();
    let old = home.path().join("old");
    let new = home.path().join("new");
    fs::create_dir_all(&old).unwrap();
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("model"), b"new").unwrap();
    let obsolete = [Obsolete::Directory(old.clone())];
    let files = [(
        "model",
        3,
        "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437",
    )];
    let publisher = try_exclusive(home.path(), "install-test-model")
        .unwrap()
        .unwrap();
    assert!(!cleanup(home.path(), "test-model", &new, &files, &obsolete).unwrap());
    assert!(old.exists());
    drop(publisher);
    assert!(cleanup(home.path(), "test-model", &new, &files, &obsolete).unwrap());
    assert!(!old.exists());
}

#[test]
fn cross_process_user_keeps_its_model_until_finished() {
    let _test = TEST_LOCK.lock().unwrap();
    const CHILD: &str = "OSSIA_TEST_MODEL_LEASE_HOME";
    if let Some(path) = std::env::var_os(CHILD) {
        let home = PathBuf::from(path);
        let _lease = shared(&home, "cross-process").unwrap();
        fs::write(home.join("ready"), b"").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while !home.join("release").exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(home.join("release").exists());
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "models::model_lease::tests::cross_process_user_keeps_its_model_until_finished",
        ])
        .env(CHILD, home.path())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !home.path().join("ready").exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(home.path().join("ready").exists());
    assert!(try_mutation(home.path(), "cross-process")
        .unwrap()
        .is_none());
    fs::write(home.path().join("release"), b"").unwrap();
    assert!(child.wait().unwrap().success());
    assert!(try_mutation(home.path(), "cross-process")
        .unwrap()
        .is_some());
}
