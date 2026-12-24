use super::*;

#[test]
fn schema_two_round_trip_preserves_profile_keys_group_state_and_entry_ownership() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(integration_root(dir.path())).unwrap();
    let mut stored = serde_json::json!({
        "schemaVersion":2,
        "connectionOrder":["qoder","claude"],
        "enabledGroups":["claude"],
        "groupProblems":{"ossia:claude:code":"offline","ossia:qoder:default":"conflict"},
        "records":{}
    });
    for (agent, profile, method) in [
        ("claude", "desktop", "mcp"),
        ("claude", "code", "plugin"),
        ("qoder", "default", "mcp"),
    ] {
        let key = format!("ossia:{agent}:{profile}");
        stored["records"][&key] = serde_json::json!({
            "managementId":key,"agentId":agent,"profile":profile,"method":method,
            "home":"/data","executable":"/bin/ossia","sharedRoot":"/shared",
            "templateVersion":2,"updatedAt":"unix:1","entries":[{
                "ownershipId":"mcpServers.ossia","path":"/example/settings.json",
                "kind":"json-entry","sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
            }]
        });
    }
    let path = store_path(dir.path());
    fs::write(&path, stored.to_string()).unwrap();
    let loaded = load(dir.path()).unwrap();
    assert!(loaded.legacy.is_empty());
    write(dir.path(), &loaded.store).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(path).unwrap()).unwrap(),
        stored
    );
}
