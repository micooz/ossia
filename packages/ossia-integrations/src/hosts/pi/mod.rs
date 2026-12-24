use super::mcp::McpFiles;
use crate::*;
use std::path::PathBuf;

pub(crate) struct Pi;

#[cfg(test)]
#[path = "../../../tests/hosts/pi/mod.rs"]
mod tests;

fn config_root(paths: &HostPaths) -> PathBuf {
    absolute_env("PI_CODING_AGENT_DIR").unwrap_or_else(|| paths.user_home().join(".pi/agent"))
}
fn config(ctx: &AgentContext) -> PathBuf {
    ctx.detected.config_root.join("mcp.json")
}
fn supported(ctx: &AgentContext) -> Result<bool, AppError> {
    command::run(
        &ctx.detected.command,
        &command::arguments(&["mcp", "--help"]),
        &ctx.detected.env,
    )
    .map(|out| out.contains("mcp.json") && out.contains("mcp add"))
}
fn fail_unsupported(ctx: &AgentContext) -> Result<(), AppError> {
    if supported(ctx)? {
        Ok(())
    } else {
        Err(AppError::new(
            ErrorCode::RuntimeIncompatible,
            "Pi does not support the required built-in MCP configuration",
        ))
    }
}

impl AgentAdapter for Pi {
    fn default_config_root(&self, paths: &HostPaths) -> String {
        path_text(config_root(paths))
    }
    fn id(&self) -> &str {
        "pi"
    }
    fn name(&self) -> &str {
        "Pi"
    }
    fn icon(&self) -> &str {
        "pi"
    }
    fn method(&self) -> InstallMethod {
        InstallMethod::Mcp
    }
    fn profile(&self) -> &'static str {
        "default"
    }
    fn reload_hint(&self) -> AgentNotice {
        AgentNotice::PiReload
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
        let root = config_root(paths);
        let env = command::host_env("PI_CODING_AGENT_DIR", &root);
        let Some((executable, env, version)) =
            resolver.detect("pi", None, scan::common_bin("pi"), env, &["mcp", "--help"])?
        else {
            return Ok(None);
        };
        let version = version
            .lines()
            .find(|line| !line.trim().is_empty())
            .and_then(|line| line.split_whitespace().last())
            .unwrap_or_default()
            .to_string();
        Ok(Some(DetectedAgent {
            command: executable.clone(),
            executable,
            command_args: vec![],
            version,
            config_root: root,
            profile: "default",
            env,
        }))
    }
    fn config_path(&self, ctx: &AgentContext) -> PathBuf {
        config(ctx)
    }
    fn status(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
    ) -> Result<AgentInspection, AppError> {
        if !supported(ctx)? {
            return Ok(AgentInspection {
                state: AgentState::UpdateRequired,
                installed: false,
                enabled: false,
                managed: previous.is_some(),
                path: None,
                message: Some(AgentNotice::PiMcpUnsupported),
                conflicts: vec![],
            });
        }
        Ok(McpFiles::load(ctx, self.name(), config(ctx), previous)?.status(previous.is_some()))
    }
    fn install(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        fail_unsupported(ctx)?;
        McpFiles::load(ctx, self.name(), config(ctx), previous)?.install(ctx, overwrite)
    }
    fn sync(
        &self,
        ctx: &AgentContext,
        previous: &ManagedRecord,
    ) -> Result<Option<Vec<ManagedEntry>>, AppError> {
        let status = self.status(ctx, Some(previous))?;
        if status.state != AgentState::Installed {
            return Ok(None);
        }
        self.install(ctx, Some(previous), false).map(Some)
    }
    fn remove(&self, ctx: &AgentContext, previous: &ManagedRecord) -> Result<(), AppError> {
        McpFiles::load(ctx, self.name(), config(ctx), Some(previous))?.remove(ctx)
    }
    fn remove_legacy(&self, _: &AgentContext, _: &LegacyRecord) -> Result<(), AppError> {
        Ok(())
    }
}
