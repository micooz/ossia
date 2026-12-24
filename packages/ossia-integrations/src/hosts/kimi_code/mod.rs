mod detect;
use super::{
    mcp::server,
    registration::{self, Entry, Registration},
};
use crate::{agent::Client, *};

#[derive(Default)]
pub(crate) struct KimiCode {
    clients: std::sync::OnceLock<Vec<Client>>,
}

impl KimiCode {
    fn inspect(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
    ) -> Result<Registration, AppError> {
        let (config, mut settings) = registration::read_config(ctx, self.config_path(ctx))?;
        let skill = ctx.detected.config_root.join("skills/ossia");
        let plans = ctx.integrator.skill_files(&skill)?;
        let current = match settings.get_mut("mcpServers") {
            Some(servers) => servers
                .as_object_mut()
                .ok_or_else(|| record::storage("Invalid Kimi Code mcpServers"))?
                .remove("ossia"),
            None => None,
        };
        let removed = settings.clone();
        let desired = server(ctx);
        settings["mcpServers"]["ossia"] = desired.clone();
        Registration::inspect(
            ctx,
            previous,
            skill,
            plans,
            config,
            Entry {
                id: "mcpServers.ossia",
                current,
                desired,
                installed: settings,
                removed,
            },
        )
    }
}

impl AgentAdapter for KimiCode {
    fn id(&self) -> &str {
        "kimi-code"
    }
    fn name(&self) -> &str {
        "Kimi Code"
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
    fn default_config_root(&self, paths: &HostPaths) -> String {
        path_text(detect::root(paths))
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
        if self.clients.get().is_none() {
            let _ = self.clients.set(detect::clients(paths, resolver)?);
        }
        Ok(self
            .clients
            .get()
            .and_then(|clients| clients.first())
            .map(|host| DetectedAgent {
                executable: host.executable.clone(),
                command: host.executable.clone(),
                command_args: vec![],
                version: host.version.clone(),
                config_root: detect::root(paths),
                profile: self.profile(),
                env: Default::default(),
            }))
    }
    fn client_policy(&self) -> ClientPolicy<'_> {
        ClientPolicy::Shared(self.clients.get().map(Vec::as_slice).unwrap_or_default())
    }
    fn config_path(&self, ctx: &AgentContext) -> PathBuf {
        ctx.detected.config_root.join("mcp.json")
    }
    fn status(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
    ) -> Result<AgentInspection, AppError> {
        Ok(self.inspect(ctx, previous)?.inspection)
    }
    fn install(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        let registration = self.inspect(ctx, previous)?;
        registration.install(ctx, overwrite)
    }
    fn sync(
        &self,
        ctx: &AgentContext,
        previous: &ManagedRecord,
    ) -> Result<Option<Vec<ManagedEntry>>, AppError> {
        let registration = self.inspect(ctx, Some(previous))?;
        registration.sync(ctx)
    }
    fn remove(&self, ctx: &AgentContext, previous: &ManagedRecord) -> Result<(), AppError> {
        self.inspect(ctx, Some(previous))?.remove(ctx)
    }
    fn remove_legacy(&self, _: &AgentContext, _: &LegacyRecord) -> Result<(), AppError> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../tests/hosts/kimi_code/mod.rs"]
mod tests;
