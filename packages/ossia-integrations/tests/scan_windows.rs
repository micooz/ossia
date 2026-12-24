use super::*;

#[test]
fn install_roots_include_the_real_user_local_app_data() {
    let home = dirs::home_dir().unwrap();

    assert!(program_files("DeepSeek Harness")
        .contains(&home.join("AppData/Local/Programs/DeepSeek Harness")));
}

#[test]
fn desktop_candidates_keep_directory_and_executable_priority() {
    let roots = installation_roots(dirs::home_dir().as_deref());
    assert_eq!(
        roots.iter().collect::<std::collections::HashSet<_>>().len(),
        roots.len()
    );
    let dir = roots[0].join("Claude");
    let paths = desktop_candidates("Claude", ["Claude.exe", "app/Claude.exe"]).collect::<Vec<_>>();
    assert_eq!(
        paths[..2],
        [dir.join("Claude.exe"), dir.join("app/Claude.exe")]
    );
    assert!(
        desktop_candidates("OpenCode", ["opencode-desktop.exe", "OpenCode.exe"])
            .any(|p| p == roots[0].join("OpenCode/OpenCode.exe"))
    );
}

#[test]
fn file_version_reads_windows_resources_without_launching_the_program() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("应用 Test.exe");
    std::fs::write(&exe, b"not a PE").unwrap();
    assert!(windows_version(&exe).is_none());
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    std::fs::copy(system.join("System32/cmd.exe"), &exe).unwrap();
    let version = windows_version(&exe).unwrap();
    assert_eq!(version.split('.').count(), 3);
    assert!(version.split('.').all(|n| n.parse::<u16>().is_ok()));
}
