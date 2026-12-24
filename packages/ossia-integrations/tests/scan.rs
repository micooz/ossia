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
