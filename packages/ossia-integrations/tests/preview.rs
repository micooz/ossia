#![cfg(unix)]

use crate::{HostPaths, Integrator};
use ossia_types::{AgentState, AgentsChange};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

fn fixture(root: &Path) -> Integrator {
    let host = root.join("host");
    fs::write(
        &host,
        r#"#!/bin/sh
case "$*" in
  --version) echo 'codex 1.0' ;;
  'plugin --help') echo 'plugin' ;;
  'plugin list '*|'plugin marketplace list '*|'mcp list '*) echo '{"installed":[],"marketplaces":[],"servers":[]}' ;;
  *) exit 1 ;;
esac
"#,
    ).unwrap();
    fs::set_permissions(&host, fs::Permissions::from_mode(0o700)).unwrap();
    let paths = HostPaths {
        codex_home: root.join("codex"),
        codex_bin: Some(host),
        dsh_home: root.join("dsh"),
        dsh_bin: Some(root.join("missing")),
        workbuddy_home: root.join("user"),
        workbuddy_apps: vec![],
        claude_bin: None,
        launch_env: Default::default(),
    };
    Integrator::with_paths(root.join("library"), root.join("ossia"), paths, 3212)
        .unwrap()
        .with_shared_root(root.join("shared"))
        .unwrap()
}

#[test]
fn preview_checks_unowned_plugin_files_without_writing() {
    let root = tempfile::tempdir().unwrap();
    let integrator = fixture(root.path());
    let result = integrator.preview_install("codex").unwrap();
    assert_eq!(result.affected_hosts, ["Codex"]);
    assert_eq!(result.current.state, AgentState::Available);
    assert!(!result.requires_confirmation);
    assert!(!integrator.home().exists());
    assert!(!integrator.shared_root().exists());
    assert!(!integrator.paths().codex_home.exists());

    let target = integrator
        .shared_root()
        .join("codex/marketplace/plugins/ossia/mcp.json");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "user data").unwrap();
    let preview = integrator.preview_install("codex").unwrap();
    assert!(preview.requires_confirmation);
    assert_eq!(preview.current.state, AgentState::Conflict);
    assert_eq!(
        preview.current.conflicts[0].target,
        target.to_str().unwrap()
    );
    assert!(!integrator.home().exists());
    let installed = integrator
        .set_agents(AgentsChange {
            agent_ids: vec!["codex".into()],
            enabled: true,
            overwrite: false,
        })
        .unwrap();
    assert_eq!(installed.problems.len(), 1);
    assert_eq!(fs::read_to_string(target).unwrap(), "user data");
}

#[test]
fn preview_reports_other_hosts_legacy_cleanup_without_migrating() {
    let root = tempfile::tempdir().unwrap();
    let integrator = fixture(root.path());
    let store = integrator.home().join("integrations/managed.json");
    fs::create_dir_all(store.parent().unwrap()).unwrap();
    let bytes = br#"{"schemaVersion":1,"records":{"old":{"host":"dsh","profile":"desktop","entries":[{"ownershipId":"x","path":"original","kind":"file","sha256":null}]}}}"#;
    fs::write(&store, bytes).unwrap();
    let preview = integrator.preview_install("codex").unwrap();
    assert!(preview.requires_confirmation);
    assert_eq!(preview.legacy_cleanup.len(), 1);
    assert_eq!(preview.legacy_cleanup[0].agent, "dsh");
    assert_eq!(preview.legacy_cleanup[0].paths, ["original"]);
    assert_eq!(fs::read(&store).unwrap(), bytes);
    assert!(!store.with_file_name(".lock").exists());
    assert!(!integrator.shared_root().exists());
}
