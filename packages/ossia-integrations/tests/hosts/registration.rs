use super::*;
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
