use crate::{agent::Client, *};

#[cfg(test)]
#[path = "../tests/aggregation.rs"]
mod tests;

/// Keep the detected client paired with its root even when paths coincide.
pub(crate) struct ConfiguredClient {
    pub client: Client,
    pub root: PathBuf,
}

impl ConfiguredClient {
    /// Preserve detection order in management entries while writing each root once.
    pub fn unique_roots(clients: &[Self]) -> impl Iterator<Item = &Path> {
        let mut seen = std::collections::HashSet::new();
        clients
            .iter()
            .map(|c| c.root.as_path())
            .filter(move |root| seen.insert(*root))
    }
}

/// Each variant ties ownership to the corresponding failure and sync semantics.
/// The policy is also queried before detection, when client slices are empty.
pub(crate) enum ClientPolicy<'a> {
    Single,
    /// One installation inherited by all clients without extra writes.
    Shared(&'a [Client]),
    /// One transaction and record spanning all detected configuration roots.
    Multiple {
        clients: &'a [ConfiguredClient],
        config_file: &'static str,
    },
    /// Each profile commits independently. An enabled group retries missing ones.
    Independent,
}

impl ClientPolicy<'_> {
    pub fn independent(&self) -> bool {
        matches!(self, Self::Independent)
    }

    pub fn auto_connect(&self) -> bool {
        matches!(self, Self::Multiple { .. } | Self::Independent)
    }

    pub fn present(&self, agent: &mut AgentIntegration, problem: Option<&str>) {
        agent.hosts = match self {
            Self::Single | Self::Independent => return,
            Self::Shared(clients) => clients
                .iter()
                .map(|client| client.detail(agent, agent.config_path.clone(), agent.error.clone()))
                .collect(),
            Self::Multiple {
                clients,
                config_file,
            } => {
                // Sync failures are recoverable. A top-level error would offer
                // to forget the existing ownership record.
                if problem.is_some() && agent.state == AgentState::Installed {
                    agent.state = AgentState::Broken;
                    agent.enabled = false;
                }
                let error = match agent.state {
                    AgentState::Broken => agent.error.as_deref().or(problem),
                    _ => agent.error.as_deref(),
                };
                clients
                    .iter()
                    .map(|host| {
                        host.client.detail(
                            agent,
                            path_text(host.root.join(config_file)),
                            error.map(str::to_owned),
                        )
                    })
                    .collect()
            }
        };
        if !agent.hosts.is_empty() {
            agent.name = display_name(&agent.name, &agent.hosts).into();
            agent.reload_hint = None;
        }
    }
}

impl Client {
    fn detail(
        &self,
        agent: &AgentIntegration,
        config_path: String,
        error: Option<String>,
    ) -> AgentHost {
        AgentHost {
            name: self.name.into(),
            error,
            method: agent.method,
            state: agent.state,
            version: (!self.version.is_empty()).then(|| self.version.clone()),
            config_path,
            reload_hint: Some(AgentNotice::RestartSession {
                agent: self.name.into(),
            }),
            conflicts: agent.conflicts.clone(),
        }
    }
}

impl registry::ProfileGroup {
    pub fn aggregate(
        &self,
        profiles: &[AgentIntegration],
        store: &record::ManagedStore,
    ) -> Option<AgentIntegration> {
        let mut combined = profiles.first()?.clone();
        combined.profile = None;
        let errors: Vec<_> = profiles
            .iter()
            .filter_map(|host| host.error.as_deref())
            .collect();
        combined.error = (errors.len() == profiles.len()).then(|| errors.join("; "));
        combined.hosts = profiles
            .iter()
            .map(|host| AgentHost {
                name: (self.client_name)(host.profile.as_deref().unwrap_or_default()).into(),
                error: host.error.clone().or_else(|| {
                    store
                        .group_problems
                        .get(&record::management_id(
                            self.id,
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
        combined.name = display_name(&combined.name, &combined.hosts).into();
        combined.managed = profiles.iter().any(|host| host.managed)
            || intent::DesiredState::group(self.id, &store.enabled_groups)
                == intent::DesiredState::Enabled;
        combined.installed = profiles.iter().any(|host| host.installed || host.managed);
        combined.enabled = profiles.iter().all(|host| host.enabled && host.installed)
            && combined.hosts.iter().all(|host| host.error.is_none());
        combined.conflicts = profiles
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
}

fn display_name<'a>(name: &'a str, hosts: &'a [AgentHost]) -> &'a str {
    let mut available = hosts
        .iter()
        .filter(|host| host.state != AgentState::Unavailable);
    match (available.next(), available.next()) {
        (Some(host), None) => &host.name,
        (None, _) if hosts.len() == 1 => &hosts[0].name,
        _ => name,
    }
}
