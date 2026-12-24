use super::*;

#[test]
fn requires_qoder_mcp_commands() {
    for command in ["qoder", "qodercli"] {
        assert!(is_cli_help(&format!(
            "Usage: {command} mcp [options]\n  add\n  list"
        )));
    }
    assert!(!is_cli_help("Qoder IDE --add-mcp --list-extensions"));
    assert!(!is_cli_help("Usage: other mcp add list"));
    assert!(!is_cli_help("Usage: qoder mcp list"));
}

#[cfg(target_os = "macos")]
#[test]
fn only_desktop_bundle_is_detected() {
    use std::fs;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let find = || mac_desktop([root.to_path_buf()]);
    assert!(find().is_none());
    let contents = root.join("Qoder.app/Contents");
    fs::create_dir_all(contents.join("MacOS")).unwrap();
    fs::write(contents.join("MacOS/Qoder"), "").unwrap();
    let write = |id: &str| {
        let mut info = plist::Dictionary::new();
        info.insert("CFBundleIdentifier".into(), id.into());
        info.insert("CFBundleShortVersionString".into(), "0.6.12".into());
        plist::to_file_xml(contents.join("Info.plist"), &info).unwrap();
    };
    write("com.example.ide");
    assert!(find().is_none());
    write("com.qoder.app");
    let client = find().unwrap();
    assert_eq!(client.name, "Qoder Desktop");
    assert_eq!(client.version, "0.6.12");
}

#[test]
fn windows_desktop_requires_packaged_resources_and_excludes_ide() {
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let exe = root.path().join("Qoder.exe");
    let resources = root.path().join("resources");
    fs::create_dir_all(resources.join("app")).unwrap();
    fs::write(&exe, []).unwrap();
    assert!(!is_windows_desktop(&exe));
    fs::write(resources.join("app.asar"), []).unwrap();
    assert!(is_windows_desktop(&exe));
    fs::write(resources.join("app/product.json"), "{}").unwrap();
    assert!(!is_windows_desktop(&exe));
}
