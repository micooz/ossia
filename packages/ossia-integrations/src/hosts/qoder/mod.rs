mod config;
mod detect;

use crate::*;
use config::Plan;
use std::sync::OnceLock;

#[cfg(test)]
#[path = "../../../tests/hosts/qoder/mod.rs"]
mod tests;

#[derive(Default)]
pub(crate) struct Qoder {
    installation: OnceLock<detect::Installation>,
}

impl Qoder {
    fn plan(&self, previous: Option<&ManagedRecord>, remove: bool) -> Result<Plan, AppError> {
        Plan::load(
            &self.installation.get().expect("detected Qoder").roots,
            previous,
            remove,
        )
    }
}

impl AgentAdapter for Qoder {
    fn includes_future_hosts(&self) -> bool {
        true
    }
    fn id(&self) -> &str {
        "qoder"
    }
    fn name(&self) -> &str {
        "Qoder"
    }
    fn icon(&self) -> &str {
        self.id()
    }
    fn method(&self) -> InstallMethod {
        InstallMethod::Mcp
    }
    fn profile(&self) -> &'static str {
        "default"
    }
    fn reload_hint(&self) -> AgentNotice {
        AgentNotice::RestartSession {
            agent: self.name().into(),
        }
    }
    fn detect(&self, paths: &HostPaths) -> Option<DetectedAgent> {
        self.detect_with_env(paths, &command::AgentEnvironment::new())
            .ok()
            .flatten()
    }
    fn detect_with_env(
        &self,
        paths: &HostPaths,
        resolver: &command::AgentEnvironment,
    ) -> Result<Option<DetectedAgent>, AppError> {
        if self.installation.get().is_none() {
            let installation = detect::scan(paths.user_home(), resolver)?;
            let _ = self.installation.set(installation);
        }
        Ok(self.installation.get().unwrap().detected())
    }
    fn present(&self, agent: &mut AgentIntegration, problem: Option<&str>) {
        let Some(installation) = self.installation.get() else {
            return;
        };
        // A failed sync is recoverable. Top-level errors offer to forget ownership.
        if problem.is_some() && agent.state == AgentState::Installed {
            agent.state = AgentState::Broken;
            agent.enabled = false;
        }
        let error = agent.error.as_deref().or_else(|| {
            if agent.state == AgentState::Broken {
                problem
            } else {
                None
            }
        });
        if let [client] = installation.clients.as_slice() {
            agent.name = client.name.into();
        }
        agent.hosts = installation
            .clients
            .iter()
            .zip(&installation.roots)
            .map(|(host, root)| {
                host.detail(
                    agent,
                    path_text(root.join("settings.json")),
                    error.map(str::to_owned),
                )
            })
            .collect();
        if !agent.hosts.is_empty() {
            agent.reload_hint = None;
        }
    }
    fn config_path(&self, ctx: &AgentContext) -> PathBuf {
        ctx.detected.config_root.join("settings.json")
    }
    fn status(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
    ) -> Result<AgentInspection, AppError> {
        let plan = self.plan(previous, false)?;
        let installed = previous.is_some() && plan.complete && plan.conflicts.is_empty();
        let state = if !plan.conflicts.is_empty() {
            AgentState::Conflict
        } else if installed {
            AgentState::Installed
        } else if previous.is_some() {
            AgentState::Broken
        } else {
            AgentState::Available
        };
        Ok(AgentInspection {
            state,
            installed,
            enabled: installed,
            managed: previous.is_some(),
            path: Some(path_text(
                ctx.detected.config_root.join("skills/ossia/SKILL.md"),
            )),
            message: None,
            conflicts: plan.conflicts,
        })
    }
    fn install(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        self.plan(previous, false)?
            .apply(ctx, previous, false, overwrite)
    }
    fn sync(
        &self,
        ctx: &AgentContext,
        previous: &ManagedRecord,
    ) -> Result<Option<Vec<ManagedEntry>>, AppError> {
        self.install(ctx, Some(previous), false).map(Some)
    }
    fn remove(&self, ctx: &AgentContext, previous: &ManagedRecord) -> Result<(), AppError> {
        self.plan(Some(previous), true)?
            .apply(ctx, Some(previous), true, false)
            .map(|_| ())
    }
    fn remove_legacy(&self, _: &AgentContext, _: &LegacyRecord) -> Result<(), AppError> {
        Ok(())
    }
}
