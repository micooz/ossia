use super::*;

#[test]
fn display_name_reflects_detected_hosts() {
    let host = |name: &str, state| AgentHost {
        name: name.into(),
        state,
        error: None,
        method: InstallMethod::Mcp,
        version: None,
        config_path: String::new(),
        reload_hint: None,
        conflicts: Vec::new(),
    };
    let desktop = host("Claude Desktop", AgentState::Installed);
    let code = host("Claude Code", AgentState::Available);
    assert_eq!(
        display_name("Claude", std::slice::from_ref(&desktop)),
        "Claude Desktop"
    );
    assert_eq!(
        display_name("Claude", std::slice::from_ref(&code)),
        "Claude Code"
    );
    assert_eq!(
        display_name("Claude", &[desktop.clone(), code.clone()]),
        "Claude"
    );
    let unavailable = host("Claude Desktop", AgentState::Unavailable);
    assert_eq!(
        display_name("Claude", &[unavailable.clone(), code]),
        "Claude Code"
    );
    assert_eq!(display_name("Claude", &[unavailable]), "Claude Desktop");
}

#[test]
fn registration_selects_the_same_policy_before_clients_are_detected() {
    let adapters = registry::adapters(&HostPaths::detected());
    for id in ["opencode", "antigravity", "qoder", "claude", "pi"] {
        let matching = registry::matching(&adapters, id);
        assert_eq!(matching.len(), if id == "claude" { 2 } else { 1 });
        for adapter in matching {
            let policy = adapter.client_policy();
            assert_eq!(policy.independent(), id == "claude");
            assert_eq!(policy.auto_connect(), matches!(id, "qoder" | "claude"));
            assert!(matches!(
                (id, policy),
                ("opencode" | "antigravity", ClientPolicy::Shared(_))
                    | ("qoder", ClientPolicy::Multiple { .. })
                    | ("claude", ClientPolicy::Independent)
                    | ("pi", ClientPolicy::Single)
            ));
        }
    }
}

#[test]
fn roots_are_deduplicated_in_detection_order_without_losing_client_details() {
    let clients = ["b", "a", "b"].map(|root| ConfiguredClient {
        root: root.into(),
        client: Client {
            name: "Client",
            executable: "bin".into(),
            version: String::new(),
        },
    });
    assert_eq!(
        ConfiguredClient::unique_roots(&clients).collect::<Vec<_>>(),
        [Path::new("b"), Path::new("a")]
    );
}
