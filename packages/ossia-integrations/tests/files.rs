use super::*;

#[test]
fn deletion_checks_all_files_before_removing_any_and_skips_unhashed_entries() {
    let dir = tempfile::tempdir().unwrap();
    let entries = ["first", "second", "external", "missing"].map(|name| {
        let path = dir.path().join(name);
        if name != "missing" {
            fs::write(&path, name).unwrap();
        }
        let mut entry = file_entry(&path, name.as_bytes(), "file");
        if name == "external" {
            entry.sha256 = None;
        }
        entry
    });
    fs::write(&entries[1].path, "edited").unwrap();
    assert_eq!(
        delete_entries(&entries).unwrap_err().code,
        ErrorCode::Conflict
    );
    assert!(Path::new(&entries[0].path).exists());
    fs::write(&entries[1].path, "second").unwrap();
    delete_entries(&entries).unwrap();
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert!(Path::new(&entries[2].path).exists());
}

#[test]
fn ownership_preserves_host_specific_kind_matching() {
    let entry = file_entry(Path::new("config"), b"value", "json-entry");
    let record = ManagedRecord {
        agent_id: "test".into(),
        profile: "default".into(),
        management_id: "id".into(),
        method: InstallMethod::Mcp,
        template_version: TEMPLATE_VERSION,
        home: String::new(),
        executable: String::new(),
        shared_root: String::new(),
        updated_at: String::new(),
        entries: vec![entry],
    };
    let hash = ContentHash::of(b"value");
    assert!(record.owns("config", "config", None, &hash));
    assert!(record.owns("config", "config", Some("json-entry"), &hash));
    assert!(!record.owns("config", "config", Some("json-entry-with-servers"), &hash));
    assert!(!record.owns("config", "other", None, &hash));
    assert!(!record.owns("other", "config", None, &hash));
    assert!(!record.owns("config", "config", None, &ContentHash::of(b"edited")));
}
