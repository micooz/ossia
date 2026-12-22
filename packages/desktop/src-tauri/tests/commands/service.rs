use super::open_directory;

#[test]
fn rejects_missing_directory_and_regular_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("missing");
    assert!(tauri::async_runtime::block_on(open_directory(path.clone())).is_err());
    std::fs::write(&path, []).unwrap();
    assert!(tauri::async_runtime::block_on(open_directory(path)).is_err());
}

#[test]
#[ignore = "opens a File Explorer window on the Windows desktop"]
fn opens_existing_directory() {
    let directory = std::env::current_dir().unwrap();
    tauri::async_runtime::block_on(open_directory(directory)).unwrap();
}
