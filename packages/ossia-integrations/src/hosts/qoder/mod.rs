mod config;
mod detect;

use crate::*;
use aggregation::ConfiguredClient;
use config::Plan;
use std::sync::OnceLock;

const CONFIG_FILE: &str = "settings.json";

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
            ConfiguredClient::unique_roots(
                &self.installation.get().expect("detected Qoder").clients,
            ),
            previous,
            remove,
        )
    }
}

impl AgentAdapter for Qoder {
    fn client_policy(&self) -> ClientPolicy<'_> {
        let installation = self.installation.get();
        ClientPolicy::Multiple {
            clients: installation.map_or(&[], |v| &v.clients),
            config_file: CONFIG_FILE,
        }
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
    fn config_path(&self, ctx: &AgentContext) -> PathBuf {
        ctx.detected.config_root.join(CONFIG_FILE)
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
