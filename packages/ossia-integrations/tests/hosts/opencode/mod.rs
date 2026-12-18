use super::*;
use serde_json::Value;
use std::fs;

fn fixture(root: &Path, versions: &[&str]) -> (Integrator, DetectedAgent, OpenCode) {
    let paths = HostPaths {
        codex_home: root.join("codex"),
        dsh_home: root.join("dsh"),
        workbuddy_home: root.to_owned(),
        workbuddy_apps: vec![],
        claude_bin: None,
        codex_bin: None,
        dsh_bin: None,
        launch_env: [("OSSIA_ENGINE_ROOT".into(), "C:\\Lily Pond\\中文".into())].into(),
    };
    let integrator = Integrator::with_paths(
        root.join("中文 library"),
        root.join("ossia app"),
        paths,
        4321,
    )
    .unwrap();
    let adapter = OpenCode {
        clients: OnceLock::from(
            versions
                .iter()
                .enumerate()
                .map(|(i, v)| Client {
                    name: if i == 0 {
                        "OpenCode CLI"
                    } else {
                        "OpenCode Desktop"
                    },
                    executable: root.join("opencode"),
                    version: v.to_string(),
                })
                .collect::<Vec<_>>(),
        ),
        ..Default::default()
    };
    let detected = DetectedAgent {
        executable: root.join("opencode"),
        command: root.join("opencode"),
        command_args: vec![],
        version: versions[0].into(),
        profile: "default",
        config_root: root.to_owned(),
        env: Default::default(),
    };
    (integrator, detected, adapter)
}

fn managed_record(entries: Vec<ManagedEntry>) -> ManagedRecord {
    ManagedRecord {
        management_id: "ossia:opencode:default".into(),
        agent_id: "opencode".into(),
        method: InstallMethod::Mcp,
        profile: "default".into(),
        template_version: TEMPLATE_VERSION,
        home: String::new(),
        executable: String::new(),
        shared_root: String::new(),
        updated_at: String::new(),
        entries,
    }
}

#[test]
fn lifecycle_tracks_all_three_resources_for_each_client_combination() {
    for (versions, native) in [
        (vec!["1.19.6"], false),
        (vec!["2.6.3"], true),
        (vec!["2.5", "2.6"], true),
        (vec!["2.6", "1.4"], false),
        (vec![""], false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (mut integrator, detected, adapter) = fixture(root, &versions);
        let ctx = AgentContext {
            integrator: &integrator,
            detected: &detected,
        };
        assert_eq!(
            adapter.status(&ctx, None).unwrap().state,
            AgentState::Available
        );
        let mut record = managed_record(adapter.install(&ctx, None, false).unwrap());
        assert_eq!(record.entries.len(), 3);
        assert!(adapter.status(&ctx, Some(&record)).unwrap().installed);
        let config = root.join("opencode.json");
        let skill = root.join("skills/ossia/SKILL.md");
        let command = root.join("commands/ossia.md");
        let value: Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
        let entry = if native {
            &value["mcp"]["servers"]["ossia"]
        } else {
            &value["mcp"]["ossia"]
        };
        assert_eq!(entry["type"], "local");
        assert_eq!(entry[if native { "disabled" } else { "enabled" }], !native);
        assert_eq!(
            entry["command"],
            serde_json::json!([
                path_text(ctx.executable()),
                "mcp",
                "--home",
                path_text(integrator.home()),
                "--port",
                "4321"
            ])
        );
        assert_eq!(
            entry["environment"]["OSSIA_ENGINE_ROOT"],
            "C:\\Lily Pond\\中文"
        );
        let prompt = fs::read_to_string(&command).unwrap();
        assert!(prompt.contains("ossia skill") && prompt.contains("$ARGUMENTS"));
        let text = fs::read_to_string(&skill).unwrap();
        assert!(text.contains("ossia_ossia_guide") && text.contains("tools.ossia.ossia_guide"));
        assert!(text.contains("中文 library"));
        let before = fs::read(&config).unwrap();
        record.entries = adapter.install(&ctx, Some(&record), false).unwrap();
        assert_eq!(fs::read(&config).unwrap(), before);
        integrator.port = 5421;
        let ctx = AgentContext {
            integrator: &integrator,
            detected: &detected,
        };
        record.entries = adapter.sync(&ctx, &record).unwrap().unwrap();
        assert!(fs::read_to_string(&config).unwrap().contains("5421"));
        for path in [&skill, &command, &config] {
            fs::remove_file(path).unwrap();
            assert_eq!(
                adapter.status(&ctx, Some(&record)).unwrap().state,
                AgentState::Broken
            );
            assert!(adapter.sync(&ctx, &record).unwrap().is_none());
            record.entries = adapter.install(&ctx, Some(&record), false).unwrap();
        }
        adapter.remove(&ctx, &record).unwrap();
        assert!(!skill.exists() && !command.exists());
        assert!(!fs::read_to_string(&config).unwrap().contains("ossia"));
        adapter.remove(&ctx, &record).unwrap();
    }
}

#[test]
fn modified_resources_block_sync_and_remove_and_explicit_overwrite_reuses_location() {
    for target in [
        "commands/ossia.md",
        "command/ossia.md",
        "skills/ossia/SKILL.md",
        "opencode.json",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let (integrator, detected, adapter) = fixture(root, &["2.0"]);
        let ctx = AgentContext {
            integrator: &integrator,
            detected: &detected,
        };
        let file = root.join(target);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let foreign = r#"{"mcp":{"ossia":{"type":"remote","url":"mine"}}}"#;
        fs::write(&file, foreign).unwrap();
        assert_eq!(
            adapter.status(&ctx, None).unwrap().state,
            AgentState::Conflict
        );
        assert!(adapter.install(&ctx, None, false).is_err());
        let record = managed_record(adapter.install(&ctx, None, true).unwrap());
        assert_ne!(fs::read_to_string(&file).unwrap(), foreign);
        if target == "command/ossia.md" {
            assert!(!root.join("commands/ossia.md").exists());
        }
        fs::write(&file, foreign).unwrap();
        assert_eq!(
            adapter.status(&ctx, Some(&record)).unwrap().state,
            AgentState::Conflict
        );
        assert!(adapter.sync(&ctx, &record).unwrap().is_none());
        assert!(adapter.remove(&ctx, &record).is_err());
        assert!(adapter.install(&ctx, Some(&record), false).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), foreign);
    }
}

#[test]
fn json_commands_share_a_document_or_use_a_separate_file() {
    for key in ["command", "commands"] {
        for separate in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            let (integrator, detected, adapter) = fixture(root, &["2.6"]);
            let ctx = AgentContext {
                integrator: &integrator,
                detected: &detected,
            };
            let config = root.join("opencode.json");
            let server = if separate {
                root.join("opencode.jsonc")
            } else {
                config.clone()
            };
            let commands = serde_json::json!({
                key: {
                    "ossia": { "template": "my command" },
                    "other": { "template": "keep" }
                }
            });
            fs::write(&config, commands.to_string()).unwrap();
            if separate {
                fs::write(&server, "// keep this\n{}").unwrap();
            }
            assert!(adapter.install(&ctx, None, false).is_err());
            let record = managed_record(adapter.install(&ctx, None, true).unwrap());
            assert!(adapter.status(&ctx, Some(&record)).unwrap().installed);
            assert!(fs::read_to_string(&server).unwrap().contains("servers"));
            assert!(fs::read_to_string(&config).unwrap().contains("$ARGUMENTS"));
            assert!(!root.join("commands/ossia.md").exists());
            adapter.remove(&ctx, &record).unwrap();
            assert!(fs::read_to_string(&config).unwrap().contains("keep"));
            assert!(!fs::read_to_string(&config).unwrap().contains("ossia"));
        }
    }
}

#[test]
fn incompatible_clients_and_duplicate_commands_do_not_modify_configuration() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (integrator, detected, adapter) = fixture(root, &["2.6", "1.2"]);
    let ctx = AgentContext {
        integrator: &integrator,
        detected: &detected,
    };
    let config = root.join("opencode.json");
    fs::write(&config, r#"{"mcp":{"servers":{}}}"#).unwrap();
    assert!(adapter
        .install(&ctx, None, true)
        .unwrap_err()
        .message
        .contains("V1"));
    fs::write(&config, r#"{"command":{"ossia":{"template":"first"}}}"#).unwrap();
    fs::create_dir(root.join("commands")).unwrap();
    fs::write(root.join("commands/ossia.md"), "second").unwrap();
    assert!(adapter
        .install(&ctx, None, true)
        .unwrap_err()
        .message
        .contains("multiple"));
    assert!(!root.join("skills").exists());
    assert_eq!(
        fs::read_to_string(root.join("commands/ossia.md")).unwrap(),
        "second"
    );
}

#[test]
fn changing_config_root_does_not_orphan_original_resources() {
    let dir = tempfile::tempdir().unwrap();
    let (integrator, mut detected, adapter) = fixture(dir.path(), &["1.19"]);
    let ctx = AgentContext {
        integrator: &integrator,
        detected: &detected,
    };
    let record = managed_record(adapter.install(&ctx, None, false).unwrap());
    detected.config_root = dir.path().join("other");
    let ctx = AgentContext {
        integrator: &integrator,
        detected: &detected,
    };
    assert!(adapter.sync(&ctx, &record).is_err());
    assert!(adapter.remove(&ctx, &record).is_err());
    assert!(!detected.config_root.exists());
    assert!(dir.path().join("commands/ossia.md").is_file());
}

#[test]
fn v2_removal_does_not_leave_a_v1_incompatible_server_map() {
    for original in [
        r#"{"mcp":{}}"#,
        r#"{"mcp":{"servers":{}}}"#,
        r#"{"mcp":{"servers":{"other":{"type":"local","command":["other"]}}}}"#,
    ] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = root.join("opencode.json");
        fs::write(&path, original).unwrap();
        let (integrator, detected, adapter) = fixture(root, &["2.6"]);
        let ctx = AgentContext {
            integrator: &integrator,
            detected: &detected,
        };
        let mut record = managed_record(adapter.install(&ctx, None, false).unwrap());
        record.entries = adapter.sync(&ctx, &record).unwrap().unwrap();
        adapter.remove(&ctx, &record).unwrap();
        let value: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(value, serde_json::from_str::<Value>(original).unwrap());
    }
}

#[cfg(unix)]
#[test]
fn installing_and_removing_through_a_config_symlink_preserves_the_link() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let path = root.join("opencode.jsonc");
    let target = root.join("shared.jsonc");
    fs::write(&target, "// keep\n{}").unwrap();
    std::os::unix::fs::symlink("shared.jsonc", &path).unwrap();
    let (integrator, detected, adapter) = fixture(root, &["2.6"]);
    let ctx = AgentContext {
        integrator: &integrator,
        detected: &detected,
    };
    let record = managed_record(adapter.install(&ctx, None, false).unwrap());
    assert!(path.is_symlink());
    assert!(fs::read_to_string(&target).unwrap().contains("ossia"));
    adapter.remove(&ctx, &record).unwrap();
    assert!(path.is_symlink());
    let after = fs::read_to_string(target).unwrap();
    assert!(after.contains("// keep") && !after.contains("ossia"));
}
