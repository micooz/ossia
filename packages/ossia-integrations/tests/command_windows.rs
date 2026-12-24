use super::*;

#[test]
fn windows_command_scripts_run_through_the_command_interpreter() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("Probe Agent");
    std::fs::create_dir_all(&directory).unwrap();
    let script = directory.join("probe.cmd");
    std::fs::write(&script, "@echo off\r\necho %~1\r\n").unwrap();

    let output = run(&script, &["value with spaces".into()], &BTreeMap::new()).unwrap();

    assert_eq!(output.trim(), "value with spaces");
}

#[test]
fn windows_path_candidates_prefer_native_executables() {
    let root = tempfile::tempdir().unwrap();

    assert_eq!(
        candidates(root.path(), "probe")
            .into_iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
        ["probe.exe", "probe.com", "probe.cmd", "probe.bat"]
    );
}

#[test]
fn windows_path_search_skips_extensionless_shims() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("Agent Bin");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("probe"), "#!/bin/sh\n").unwrap();
    std::fs::write(directory.join("probe.cmd"), "@echo off\r\n").unwrap();

    assert_eq!(
        programs_on_path("probe", directory.as_os_str()),
        vec![directory.join("probe.cmd")]
    );
}

#[test]
fn known_directories_find_command_shims_but_explicit_paths_stay_exact() {
    let root = tempfile::tempdir().unwrap();
    let base = root.path().join("Test CLI");
    let script = base.with_extension("cmd");
    std::fs::write(&script, "@echo off\r\necho 1.2.3\r\n").unwrap();
    let detect = |explicit: Option<&Path>| {
        AgentEnvironment::new()
            .detect(
                "ossia-test-no-path-cli",
                explicit,
                [base.clone()],
                BTreeMap::new(),
                &["plugin", "--help"],
            )
            .unwrap()
    };
    assert!(detect(Some(&base)).is_none());
    let (found, _, version) = detect(None).unwrap();
    assert_eq!(found, script);
    assert_eq!(version.trim(), "1.2.3");
}
