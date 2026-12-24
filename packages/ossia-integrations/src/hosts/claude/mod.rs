mod code;
mod desktop;

use crate::*;

#[cfg(test)]
#[path = "../../../tests/hosts/claude/mod.rs"]
mod tests;

pub(crate) const GROUP: registry::ProfileGroup = registry::ProfileGroup {
    id: "claude",
    profiles: || vec![Box::new(desktop::ClaudeDesktop), Box::new(code::ClaudeCode)],
    aggregate,
};

fn aggregate(
    claude: &[AgentIntegration],
    store: &record::ManagedStore,
) -> Option<AgentIntegration> {
    let mut combined = claude.first()?.clone();
    combined.profile = None;
    let errors: Vec<_> = claude
        .iter()
        .filter_map(|host| host.error.as_deref())
        .collect();
    combined.error = (errors.len() == claude.len()).then(|| errors.join("; "));
    combined.hosts = claude
        .iter()
        .map(|host| AgentHost {
            name: if host.profile.as_deref() == Some("desktop") {
                "Claude Desktop"
            } else {
                "Claude Code"
            }
            .into(),
            error: host.error.clone().or_else(|| {
                store
                    .group_problems
                    .get(&record::management_id(
                        GROUP.id,
                        host.profile.as_deref().unwrap_or_default(),
                    ))
                    .cloned()
            }),
            method: host.method,
            state: host.state,
            version: host.version.clone(),
            config_path: host.config_path.clone(),
            reload_hint: host.reload_hint.clone(),
            conflicts: host.conflicts.clone(),
        })
        .collect();
    combined.name = claude_name(&combined.hosts).into();
    combined.managed = claude.iter().any(|host| host.managed)
        || store.enabled_groups.iter().any(|id| id == GROUP.id);
    combined.installed = claude.iter().any(|host| host.installed || host.managed);
    combined.enabled = claude.iter().all(|host| host.enabled && host.installed)
        && combined.hosts.iter().all(|host| host.error.is_none());
    combined.conflicts = claude
        .iter()
        .flat_map(|host| host.conflicts.clone())
        .collect();
    combined.state = if combined.error.is_some() {
        AgentState::Unavailable
    } else if !combined.conflicts.is_empty() {
        AgentState::Conflict
    } else if combined.enabled {
        AgentState::Installed
    } else if combined.managed || !errors.is_empty() {
        AgentState::Broken
    } else {
        AgentState::Available
    };
    combined.reload_hint = None;
    Some(combined)
}

fn claude_name(hosts: &[AgentHost]) -> &str {
    let mut available = hosts
        .iter()
        .filter(|host| host.state != AgentState::Unavailable);
    match (available.next(), available.next()) {
        (Some(host), None) => &host.name,
        (None, _) if hosts.len() == 1 => &hosts[0].name,
        _ => "Claude",
    }
}
