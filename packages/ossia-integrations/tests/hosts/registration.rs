use super::*;
use crate::hosts::{kimi_code::KimiCode, zcode::ZCode};
use serde_json::json;
use std::fs;

pub(crate) fn fixture(root: &Path, agent: &dyn AgentAdapter) -> (Integrator, DetectedAgent) {
    let home = root.join("测试 user");
    let paths = HostPaths {
        workbuddy_home: home.clone(),
        workbuddy_apps: vec![],
        codex_home: home.join(".codex"),
        dsh_home: home.join(".dsh"),
        claude_bin: None,
        codex_bin: None,
        dsh_bin: None,
        launch_env: Default::default(),
    };
    let host =
        Integrator::with_paths(root.join("library"), root.join("Ossia App"), paths, 4567).unwrap();
    let program = home.join(agent.id());
    let detected = DetectedAgent {
        command: program.clone(),
        executable: program,
        command_args: vec![],
        version: "2.11.0".into(),
        config_root: home.join(format!(".{}", agent.id())),
        profile: "default",
        env: Default::default(),
    };
    (host, detected)
}

pub(crate) fn managed(agent: &dyn AgentAdapter, entries: Vec<ManagedEntry>) -> ManagedRecord {
    ManagedRecord {
        management_id: record::management_id(agent.id(), agent.profile()),
        agent_id: agent.id().into(),
        method: agent.method(),
        profile: "default".into(),
        template_version: TEMPLATE_VERSION,
        home: String::new(),
        executable: String::new(),
        shared_root: String::new(),
        updated_at: String::new(),
        entries,
    }
}

pub(crate) fn read(path: impl AsRef<Path>) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn private_registrations_preserve_other_services_and_handle_user_edits() {
    for agent in [&KimiCode::default() as &dyn AgentAdapter, &ZCode] {
        let temp = tempfile::tempdir().unwrap();
        let (host, detected) = fixture(temp.path(), agent);
        let ctx = AgentContext::new(&host, &detected);
        let shared = host.paths().user_home().join(".agents/mcp.json");
        fs::create_dir_all(shared.parent().unwrap()).unwrap();
        fs::write(&shared, "untouched").unwrap();
        let config = agent.config_path(&ctx);
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        let original = match agent.method() {
            InstallMethod::Mcp => json!({"mcpServers":{"other":{"command":"other"}}}),
            _ => json!({"plugins":{"dirs":["another"],"enabled":true},"theme":"dark"}),
        };
        fs::write(&config, original.to_string()).unwrap();
        let mut record = managed(agent, agent.install(&ctx, None, false).unwrap());
        let state = agent.status(&ctx, Some(&record)).unwrap();
        assert_eq!(state.state, AgentState::Installed);
        let skill = PathBuf::from(state.path.unwrap());
        let reference = skill.join("references/piano.ly");
        assert!(fs::read_to_string(skill.join("SKILL.md"))
            .unwrap()
            .contains("ossia_guide"));
        assert_eq!(fs::read_dir(skill.join("references")).unwrap().count(), 5);
        let settings = read(&config);
        let mcp = match agent.method() {
            InstallMethod::Mcp => settings["mcpServers"]["ossia"].clone(),
            _ => {
                assert!(settings.get("mcp").is_none());
                let dirs = settings["plugins"]["dirs"].as_array().unwrap();
                assert_eq!(dirs.len(), 2);
                let plugin = Path::new(dirs[1].as_str().unwrap());
                let manifest = read(plugin.join(".zcode-plugin/plugin.json"));
                assert_eq!(
                    plugin
                        .join(manifest["skills"].as_str().unwrap())
                        .join("ossia"),
                    skill
                );
                manifest["mcpServers"]["ossia"].clone()
            }
        };
        assert_eq!(mcp["command"], path_text(host.executable()));
        assert_eq!(mcp["args"], json!(host.mcp_command()));
        record.entries = agent.install(&ctx, Some(&record), false).unwrap();
        assert_eq!(read(&config), settings);
        fs::remove_file(&reference).unwrap();
        assert_eq!(
            agent.status(&ctx, Some(&record)).unwrap().state,
            AgentState::Broken
        );
        record.entries = agent.sync(&ctx, &record).unwrap().unwrap();
        let reference_bytes = fs::read(&reference).unwrap();
        fs::write(&reference, "user edit").unwrap();
        assert_eq!(
            agent.status(&ctx, Some(&record)).unwrap().state,
            AgentState::Conflict
        );
        assert!(agent.sync(&ctx, &record).unwrap().is_none());
        assert!(agent.remove(&ctx, &record).is_err());
        assert_eq!(fs::read_to_string(&reference).unwrap(), "user edit");
        fs::write(&reference, reference_bytes).unwrap();
        agent.remove(&ctx, &record).unwrap();
        assert_eq!(read(&config), original);
        assert!(!reference.exists());
        assert_eq!(fs::read_to_string(shared).unwrap(), "untouched");
    }
}

#[test]
fn invalid_config_and_disabled_plugins_do_not_trigger_writes() {
    for (agent, input) in [
        (&KimiCode::default() as &dyn AgentAdapter, "{"),
        (
            &KimiCode::default() as &dyn AgentAdapter,
            r#"{"mcpServers":[]}"#,
        ),
        (&ZCode, r#"{"plugins":{"dirs":true}}"#),
        (&ZCode, r#"{"plugins":{"enabled":false}}"#),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let (host, detected) = fixture(temp.path(), agent);
        let ctx = AgentContext::new(&host, &detected);
        let config = agent.config_path(&ctx);
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(&config, input).unwrap();
        assert!(agent.install(&ctx, None, true).is_err());
        assert_eq!(fs::read_to_string(config).unwrap(), input);
        assert!(!detected.config_root.join("cli/ossia-plugin").exists());
        assert!(!detected.config_root.join("skills").exists());
    }
}

#[test]
fn empty_config_and_removed_registration_are_respected() {
    for agent in [&KimiCode::default() as &dyn AgentAdapter, &ZCode] {
        let temp = tempfile::tempdir().unwrap();
        let (host, detected) = fixture(temp.path(), agent);
        let ctx = AgentContext::new(&host, &detected);
        let record = managed(agent, agent.install(&ctx, None, false).unwrap());
        let config = agent.config_path(&ctx);
        assert!(agent.install(&ctx, None, false).is_err());
        fs::remove_file(&config).unwrap();
        assert!(agent.sync(&ctx, &record).unwrap().is_none());
        agent.remove(&ctx, &record).unwrap();
        assert!(!config.exists());
    }
}
