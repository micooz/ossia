use super::*;
use crate::hosts::registration::tests::{fixture, read};
use serde_json::json;
use std::fs;
#[cfg(unix)]
#[test]
fn shared_skill_redirect_and_shared_home_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let agent = KimiCode::default();
    let (host, mut detected) = fixture(temp.path(), &agent);
    let shared = host.paths().user_home().join(".agents");
    fs::create_dir_all(&detected.config_root).unwrap();
    std::os::unix::fs::symlink(&shared, detected.config_root.join("skills")).unwrap();
    assert!(agent
        .install(&AgentContext::new(&host, &detected), None, true)
        .is_err());
    detected.config_root = shared.clone();
    assert!(agent
        .install(&AgentContext::new(&host, &detected), None, true)
        .is_err());
    assert!(!shared.exists());
}

#[test]
fn independent_kimi_root_does_not_adopt_an_existing_mcp_server() {
    let temp = tempfile::tempdir().unwrap();
    let agent = KimiCode::default();
    let (host, mut detected) = fixture(temp.path(), &agent);
    detected.config_root = temp.path().join("custom Kimi");
    let ctx = AgentContext::new(&host, &detected);
    let config = agent.config_path(&ctx);
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let value = json!({"mcpServers":{"ossia":{"command":"custom"}}});
    fs::write(&config, value.to_string()).unwrap();
    assert_eq!(
        agent.status(&ctx, None).unwrap().state,
        AgentState::Conflict
    );
    assert!(agent.install(&ctx, None, false).is_err());
    assert_eq!(read(config), value);
}
