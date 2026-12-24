use super::*;
use crate::hosts::registration::tests::{fixture, managed, read};
use serde_json::json;
use std::fs;
#[test]
fn disabled_zcode_plugin_stays_disabled_and_can_be_removed() {
    let temp = tempfile::tempdir().unwrap();
    let agent = ZCode;
    let (host, detected) = fixture(temp.path(), &agent);
    let ctx = AgentContext::new(&host, &detected);
    let record = managed(&agent, agent.install(&ctx, None, false).unwrap());
    let config = agent.config_path(&ctx);
    let mut value = read(&config);
    value["plugins"]["enabledPlugins"]["ossia@inline"] = json!(false);
    fs::write(&config, value.to_string()).unwrap();
    assert_eq!(
        agent.status(&ctx, Some(&record)).unwrap().state,
        AgentState::Disabled
    );
    assert!(agent.sync(&ctx, &record).unwrap().is_none());
    agent.remove(&ctx, &record).unwrap();
    assert_eq!(
        read(&config)["plugins"]["enabledPlugins"]["ossia@inline"],
        false
    );
}
