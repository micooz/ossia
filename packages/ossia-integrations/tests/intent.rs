use super::*;

#[test]
fn independent_profiles_follow_the_switch_even_when_ownership_disagrees() {
    let mut store = ManagedStore::default();
    let policy = ClientPolicy::Independent;
    for (enabled, owned, action) in [
        (false, false, SyncAction::Skip),
        (true, false, SyncAction::Connect),
        (true, true, SyncAction::Refresh),
        (false, true, SyncAction::Skip),
    ] {
        store.set_group_intent("group", enabled);
        let desired = DesiredState::resolve(&policy, "group", &store.enabled_groups, owned);
        assert_eq!(desired.sync_action(owned), action);
    }
}

#[test]
fn other_policies_infer_intent_from_ownership_only() {
    let groups = ["agent".to_string()];
    for policy in [
        ClientPolicy::Single,
        ClientPolicy::Shared(&[]),
        ClientPolicy::Multiple {
            clients: &[],
            config_file: "settings.json",
        },
    ] {
        assert_eq!(
            DesiredState::resolve(&policy, "agent", &groups, false),
            DesiredState::Disabled
        );
        assert_eq!(
            DesiredState::resolve(&policy, "agent", &[], true),
            DesiredState::Enabled
        );
    }
}
