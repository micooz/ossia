use super::*;

#[test]
fn cli_version_handles_both_formats() {
    assert_eq!(version("1.19.6\n"), "1.19.6");
    assert_eq!(version("opencode v2.6.3\n"), "2.6.3");
    assert_eq!(version("unknown"), "");
}

#[cfg(target_os = "macos")]
#[test]
fn desktop_bundle_uses_its_declared_executable_without_launching_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Applications/OpenCode.app/Contents");
    std::fs::create_dir_all(root.join("MacOS")).unwrap();
    let info = std::collections::BTreeMap::from([
        ("CFBundleExecutable", "opencode-desktop"),
        ("CFBundleShortVersionString", "2.6.3"),
    ]);
    plist::to_file_xml(root.join("Info.plist"), &info).unwrap();
    std::fs::write(root.join("MacOS/opencode-desktop"), "").unwrap();
    let client = mac_bundle(&dir.path().join("Applications")).unwrap();
    assert_eq!(client.name, "OpenCode Desktop");
    assert_eq!(major(&client), Some(2));
}

#[test]
fn root_precedence_matches_opencode() {
    let home = Path::new("home");
    assert_eq!(
        resolve_root(home, None, None),
        home.join(".config/opencode")
    );
    assert_eq!(
        resolve_root(home, None, Some("xdg".into())),
        Path::new("xdg/opencode")
    );
    assert_eq!(
        resolve_root(home, Some("custom".into()), Some("xdg".into())),
        Path::new("custom")
    );
}
