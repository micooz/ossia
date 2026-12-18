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
    assert!(commit(files.into()).is_err());
    assert_eq!(fs::read_to_string(root.join("config")).unwrap(), "original");
    assert!(!root.join("skill").exists());
    assert!(root.join("command").is_dir());
}
