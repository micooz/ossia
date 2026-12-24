use super::*;

#[cfg(windows)]
#[path = "scan_windows.rs"]
mod windows;

#[test]
fn windows_known_paths_preserve_packaged_binaries_before_new_candidates() {
    let paths = windows_candidates(
        [
            PathBuf::from("user/bin/agent"),
            PathBuf::from("package/agent.exe"),
            PathBuf::from("package/agent.cmd"),
        ],
        "agent",
        None,
    );
    assert_eq!(
        paths,
        [
            "package/agent.exe",
            "package/agent.cmd",
            "user/bin/agent.exe",
            "user/bin/agent.com",
            "user/bin/agent.cmd",
            "user/bin/agent.bat",
            "package/agent.com",
            "package/agent.bat",
        ]
        .map(PathBuf::from)
    );
}

#[test]
fn npm_shims_are_last_and_must_use_an_absolute_directory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let paths = windows_candidates([root.join("pi")], "pi", Some(root.clone()));
    assert_eq!(paths[0], root.join("pi.exe"));
    assert_eq!(paths[6], root.join("npm/pi.cmd"));
    assert!(windows_candidates([], "pi", Some("relative".into())).is_empty());
}

#[cfg(target_os = "macos")]
#[test]
fn detects_user_installed_bundles_without_launching_them() {
    let temp = tempfile::tempdir().unwrap();
    for (id, bundle) in [
        ("com.kimi.code.desktop", "Kimi Code"),
        ("dev.zcode.app", "ZCode"),
    ] {
        let root = temp
            .path()
            .join(format!("Applications/{bundle}.app/Contents"));
        std::fs::create_dir_all(root.join("MacOS")).unwrap();
        std::fs::write(root.join("MacOS/client"), "").unwrap();
        let mut info = plist::Dictionary::new();
        info.insert("CFBundleIdentifier".into(), id.into());
        info.insert("CFBundleExecutable".into(), "client".into());
        info.insert("CFBundleShortVersionString".into(), "2.3.4".into());
        plist::Value::Dictionary(info)
            .to_file_xml(root.join("Info.plist"))
            .unwrap();
        let client = mac_bundle(&root, id, bundle).unwrap();
        assert_eq!(client.executable, root.join("MacOS/client"));
        assert_eq!(client.version, "2.3.4");
        assert!(mac_bundle(&root, "other", bundle).is_none());
    }
}

#[test]
fn cli_version_handles_both_formats() {
    assert_eq!(cli_version("1.19.6\n"), "1.19.6");
    assert_eq!(cli_version("opencode v2.6.3\n"), "2.6.3");
    assert_eq!(cli_version("unknown"), "");
}
