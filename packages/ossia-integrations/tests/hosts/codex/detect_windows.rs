use super::*;

#[test]
fn windows_resolves_packaged_and_explicit_executables() {
    let root = tempfile::tempdir().unwrap();
    let package = root.path().join("OpenAI.Codex_26.1.0.0_x64__2p2nqsd0c76g0");
    let cli = package.join("app/resources/codex.exe");
    std::fs::create_dir_all(cli.parent().unwrap()).unwrap();
    std::fs::write(&cli, b"test").unwrap();
    let paths = msix_candidates([root.path().join("missing"), package]);
    assert_eq!(
        command::find_program_with_candidates("ossia-test-nonexistent-codex", None, paths.clone(),),
        Some(cli)
    );
    let explicit = root.path().join("custom.exe");
    std::fs::write(&explicit, b"test").unwrap();
    assert_eq!(
        command::find_program_with_candidates(
            "ossia-test-nonexistent-codex",
            Some(&explicit),
            paths,
        ),
        Some(explicit)
    );
}

#[test]
#[ignore = "requires a registered Codex MSIX package"]
fn registered_codex_msix_is_discoverable_and_usable() {
    let paths = msix_candidates(msix::package_roots());
    let cli = command::find_program_with_candidates("ossia-test-nonexistent-codex", None, paths)
        .expect("registered Codex MSIX CLI should exist");
    command::AgentEnvironment::new()
        .probe(&cli, Default::default(), &["plugin", "--help"], false)
        .expect("registered Codex MSIX CLI should be usable");
}
