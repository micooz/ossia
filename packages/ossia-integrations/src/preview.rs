use crate::{
    command, record, registry, AgentAdapter, AgentContext, AgentInspection, Integrator,
    ManagedRecord, PluginPlan,
};
use ossia_types::{AgentIntegration, AgentState, AppError, ErrorCode};
use serde::Serialize;

/// Read-only description of a native install, including changes outside the target.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPreview {
    /// Target ID accepted by the install command.
    pub agent: String,
    /// Clients reached by this installation, including clients sharing a config.
    pub affected_hosts: Vec<String>,
    /// Current host state, configuration paths and conflicts.
    pub current: AgentIntegration,
    /// All legacy registrations that installation would attempt to remove.
    pub legacy_cleanup: Vec<LegacyCleanup>,
    /// Installing a group also opts in clients detected on subsequent syncs.
    pub includes_future_hosts: bool,
    /// The caller must review effects or conflicts before continuing.
    pub requires_confirmation: bool,
}

/// A previous integration handled by the ownership migration.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyCleanup {
    /// Host identifier from the previous ownership record.
    pub agent: String,
    /// Client profile used to resolve the previous adapter.
    pub profile: String,
    /// File paths recorded by the previous installation.
    pub paths: Vec<String>,
}

/// Status checks cover existing registrations. Also check files a first
/// installation would create, including unowned files at the destination.
pub(super) fn inspect(
    adapter: &dyn AgentAdapter,
    ctx: &AgentContext,
    record: Option<&ManagedRecord>,
) -> Result<AgentInspection, AppError> {
    let mut status = adapter.status(ctx, record)?;
    for conflict in PluginPlan::inspect(adapter.plugin_files(ctx)?, record, false).conflicts {
        if !status.conflicts.iter().any(|c| c.target == conflict.target) {
            status.conflicts.push(conflict);
        }
    }
    if !status.conflicts.is_empty() {
        status.state = AgentState::Conflict;
    }
    Ok(status)
}

impl Integrator {
    /// Inspect the same adapters and legacy records as set_agents without taking
    /// file locks, publishing a launcher or invoking any install/remove actions.
    pub fn preview_install(&self, id: &str) -> Result<InstallPreview, AppError> {
        let adapters = registry::adapters(&self.paths);
        let matching = registry::matching(&adapters, id);
        if matching.is_empty() {
            return Err(AppError::new(ErrorCode::InvalidRequest, "unknown Agent"));
        }
        let loaded = record::load(&self.home)?;
        let current = self
            .inspect_agents(&command::AgentEnvironment::new(), &loaded, &matching, true)
            .pop()
            .ok_or_else(|| {
                AppError::new(ErrorCode::InvalidRequest, format!("{id} is unavailable"))
            })?;
        let mut affected_hosts: Vec<_> = current.hosts.iter().map(|h| h.name.clone()).collect();
        if affected_hosts.is_empty() {
            affected_hosts.push(current.name.clone());
        }
        let legacy_cleanup: Vec<_> = registry::legacy_targets(&adapters, &loaded.legacy)
            .map(|(_, item)| LegacyCleanup {
                agent: item.agent_id.clone(),
                profile: item.profile.clone(),
                paths: item
                    .entries
                    .iter()
                    .map(|entry| entry.path.clone())
                    .collect(),
            })
            .collect();
        let includes_future_hosts = matching.iter().any(|a| a.client_policy().auto_connect());
        let requires_confirmation = includes_future_hosts
            || affected_hosts.len() > 1
            || !legacy_cleanup.is_empty()
            || !current.conflicts.is_empty()
            || current.error.is_some()
            || current.hosts.iter().any(|h| h.error.is_some())
            || !matches!(current.state, AgentState::Available | AgentState::Installed);
        Ok(InstallPreview {
            agent: id.into(),
            affected_hosts,
            current,
            legacy_cleanup,
            includes_future_hosts,
            requires_confirmation,
        })
    }
}

#[cfg(test)]
#[path = "../tests/preview.rs"]
mod tests;
