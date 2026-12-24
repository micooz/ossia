use super::*;
use crate::agent::Client;
use serde_json::{json, Value};
use std::fs;

fn adapter(roots: &[&Path]) -> Qoder {
    let installation = detect::Installation {
        clients: roots
            .iter()
            .enumerate()
            .map(|(i, root)| ConfiguredClient {
                root: root.to_path_buf(),
                client: Client {
                    name: if i == 0 { "Qoder Desktop" } else { "Qoder CLI" },
                    executable: root.join("Qoder"),
                    version: "1.0".into(),
                },
            })
            .collect(),
    };
    Qoder {
        installation: OnceLock::from(installation),
    }
}

fn fixture(root: &Path) -> Integrator {
    let paths = HostPaths {
        workbuddy_home: root.into(),
        ..HostPaths::detected()
    };
    Integrator::with_paths(root.join("library"), root.join("Ossia App"), paths, 3250).unwrap()
}

fn managed(entries: Vec<ManagedEntry>) -> ManagedRecord {
    ManagedRecord {
        management_id: record::management_id("qoder", "default"),
        agent_id: "qoder".into(),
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
fn shared_settings_preserve_other_services_and_protect_user_changes() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let q = adapter(&[root, root]);
    let host = fixture(root);
    let detected = q.detect(host.paths()).unwrap();
    let ctx = AgentContext::new(&host, &detected);
    let settings = root.join("settings.json");
    let skill = root.join("skills/ossia/SKILL.md");
    let original = json!({"theme":"dark","mcpServers":{"other":{"command":"test"}}});
    fs::write(&settings, original.to_string()).unwrap();
    let record = managed(q.install(&ctx, None, false).unwrap());
    ctx.files.finish(Ok(())).unwrap();
    assert_eq!(record.entries.len(), 2);
    assert_eq!(
        q.status(&ctx, Some(&record)).unwrap().state,
        AgentState::Installed
    );
    assert!(fs::read_to_string(&skill).unwrap().contains("ossia_guide"));
    assert!(q.install(&ctx, None, false).is_err());
    let installed = fs::read(&settings).unwrap();
    fs::write(&skill, "edited").unwrap();
    assert!(q.sync(&ctx, &record).is_err());
    assert!(q.remove(&ctx, &record).is_err());
    assert_eq!(fs::read(&settings).unwrap(), installed);
    let updated = managed(q.install(&ctx, Some(&record), true).unwrap());
    ctx.files.finish(Ok(())).unwrap();
    q.remove(&ctx, &updated).unwrap();
    ctx.files.finish(Ok(())).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(settings).unwrap()).unwrap(),
        original
    );
    assert!(!skill.exists());
}

#[test]
fn new_root_sync_is_atomic_and_remains_removable_when_client_disappears() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let host = fixture(root);
    let first = adapter(&[root]);
    let detected = first.detect(host.paths()).unwrap();
    let ctx = AgentContext::new(&host, &detected);
    let record = managed(first.install(&ctx, None, false).unwrap());
    ctx.files.finish(Ok(())).unwrap();
    let original = fs::read(root.join("settings.json")).unwrap();
    let custom = root.join("custom cli");
    fs::create_dir(&custom).unwrap();
    let settings = custom.join("settings.json");
    let skill = custom.join("skills/ossia/SKILL.md");
    let both = adapter(&[root, &custom]);
    for invalid in [
        "{",
        "[]",
        r#"{"mcpServers":false}"#,
        r#"{"mcpServers":{"ossia":{}}}"#,
    ] {
        fs::write(&settings, invalid).unwrap();
        assert!(both.sync(&ctx, &record).is_err());
        assert_eq!(fs::read_to_string(&settings).unwrap(), invalid);
        assert_eq!(fs::read(root.join("settings.json")).unwrap(), original);
        assert!(!skill.exists());
    }
    fs::write(&settings, "{}").unwrap();
    both.sync(&ctx, &record).unwrap();
    assert!(ctx
        .files
        .finish(Err(record::storage("store failed")))
        .is_err());
    assert_eq!(fs::read_to_string(&settings).unwrap(), "{}");
    assert!(!skill.exists());
    let next = managed(both.sync(&ctx, &record).unwrap().unwrap());
    ctx.files.finish(Ok(())).unwrap();
    assert_eq!(next.entries.len(), 4);
    assert!(skill.is_file());
    first.remove(&ctx, &next).unwrap();
    ctx.files.finish(Ok(())).unwrap();
    assert!(!skill.exists());
    assert!(!fs::read_to_string(settings).unwrap().contains("ossia"));
}

#[test]
fn concurrent_edit_aborts_the_plan_and_rolls_back_earlier_writes() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let q = adapter(&[root]);
    let host = fixture(root);
    let detected = q.detect(host.paths()).unwrap();
    let ctx = AgentContext::new(&host, &detected);
    let plan = q.plan(None, false).unwrap();
    let skill = root.join("skills/ossia/SKILL.md");
    fs::create_dir_all(skill.parent().unwrap()).unwrap();
    fs::write(&skill, "user").unwrap();
    let result = plan.apply(&ctx, None, false, false);
    assert!(result.is_err());
    assert!(!root.join("settings.json").exists());
    assert_eq!(fs::read_to_string(skill).unwrap(), "user");
}

#[test]
fn discovery_preserves_independent_paths_and_reports_sync_errors_without_forgetting() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let desktop = home.join("desktop");
    let cli = home.join("custom cli");
    let q = adapter(&[&desktop, &cli]);
    let host = fixture(home);
    let detected = q.detect(host.paths()).unwrap();
    let ctx = AgentContext::new(&host, &detected);
    let current = managed(q.install(&ctx, None, false).unwrap());
    let mut store = record::ManagedStore::default();
    store.records.insert(current.management_id.clone(), current);
    store
        .group_problems
        .insert("ossia:qoder:default".into(), "sync failed".into());
    ctx.files
        .finish(record::write(host.home(), &store))
        .unwrap();
    let loaded = record::load(host.home()).unwrap();
    assert!(loaded.store.enabled_groups.is_empty());
    assert!(q.client_policy().auto_connect());
    let agents = host.inspect_agents(&command::AgentEnvironment::new(), &loaded, &[&q], false);
    assert_eq!(agents.len(), 1);
    let agent = &agents[0];
    assert_eq!(agent.name, "Qoder");
    assert!(agent.managed && !agent.enabled && agent.error.is_none());
    assert_eq!(agent.sync_error.as_deref(), Some("sync failed"));
    assert!(!agent.pending_removal);
    assert_eq!(agent.hosts.len(), 2);
    for (client, root) in agent.hosts.iter().zip([desktop, cli]) {
        assert_eq!(client.config_path, path_text(root.join("settings.json")));
        assert_eq!(client.state, AgentState::Broken);
        assert_eq!(client.error.as_deref(), Some("sync failed"));
    }
}

#[test]
fn shared_root_keeps_two_clients_and_one_set_of_managed_entries() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let q = adapter(&[root, root]);
    let host = fixture(root);
    let detected = q.detect(host.paths()).unwrap();
    let ctx = AgentContext::new(&host, &detected);
    let entries = q.install(&ctx, None, false).unwrap();
    assert_eq!(entries.len(), 2);
    let mut store = record::ManagedStore::default();
    let current = managed(entries);
    store.records.insert(current.management_id.clone(), current);
    ctx.files
        .finish(record::write(host.home(), &store))
        .unwrap();
    let loaded = record::load(host.home()).unwrap();
    let agents = host.inspect_agents(&command::AgentEnvironment::new(), &loaded, &[&q], false);
    assert_eq!(agents.len(), 1);
    let agent = &agents[0];
    assert!(agent.enabled && agent.managed);
    assert_eq!(agent.hosts.len(), 2);
    assert_eq!(agent.hosts[0].config_path, agent.hosts[1].config_path);
    assert_eq!(agent.hosts[0].name, "Qoder Desktop");
    assert_eq!(agent.hosts[1].name, "Qoder CLI");
}
