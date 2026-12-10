use super::*;

#[test]
fn windows_resolves_packaged_and_explicit_executables() {
    let root = tempfile::tempdir().unwrap();
    let cli = root.path().join("codex.cmd");
    std::fs::write(&cli, b"@echo 1.0\r\n").unwrap();
    let paths = vec![root.path().join("missing"), cli.clone()];
    let resolver = command::AgentEnvironment::new();
    assert_eq!(
        resolver
            .detect(
                "ossia-test-nonexistent-codex",
                None,
                paths.clone(),
                Default::default(),
                &[]
            )
            .unwrap()
            .unwrap()
            .0,
        cli
    );
    let explicit = root.path().join("custom.cmd");
    std::fs::write(&explicit, b"@echo 1.0\r\n").unwrap();
    assert_eq!(
        resolver
            .detect(
                "ossia-test-nonexistent-codex",
                Some(&explicit),
                paths,
                Default::default(),
                &[]
            )
            .unwrap()
            .unwrap()
            .0,
        explicit
    );
}

#[test]
#[ignore = "requires a registered Codex MSIX package"]
fn registered_codex_msix_is_discoverable_and_usable() {
    let paths = msix_candidates(msix::package_roots());
    command::AgentEnvironment::new()
        .detect(
            "ossia-test-nonexistent-codex",
            None,
            paths,
            Default::default(),
            &["plugin", "--help"],
        )
        .expect("registered Codex MSIX CLI should be usable")
        .expect("registered Codex MSIX CLI should exist");
}
