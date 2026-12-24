use super::mcp::McpFiles;
use crate::agent::Client as Host;
use crate::*;
use std::path::PathBuf;

const DESKTOP_NAME: &str = "Antigravity Desktop";
const CLI_NAME: &str = "Antigravity CLI";

#[derive(Default)]
pub(crate) struct Antigravity {
    clients: std::sync::OnceLock<Vec<Host>>,
}

#[cfg(test)]
#[path = "../../../tests/hosts/antigravity/mod.rs"]
mod tests;

fn config(ctx: &AgentContext) -> PathBuf {
    ctx.detected.config_root.join("mcp_config.json")
}
impl AgentAdapter for Antigravity {
    fn id(&self) -> &str {
        "antigravity"
    }
    fn name(&self) -> &str {
        "Antigravity"
    }
    fn icon(&self) -> &str {
        "antigravity"
    }
    fn method(&self) -> InstallMethod {
        InstallMethod::Mcp
    }
    fn profile(&self) -> &'static str {
        "default"
    }
    fn reload_hint(&self) -> AgentNotice {
        AgentNotice::RestartSession {
            agent: "Antigravity".into(),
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
        Ok(detected(
            paths,
            self.clients.get_or_init(|| hosts(paths, resolver)),
        ))
    }
    fn client_policy(&self) -> ClientPolicy<'_> {
        ClientPolicy::Shared(self.clients.get().map(Vec::as_slice).unwrap_or_default())
    }

    fn config_path(&self, ctx: &AgentContext) -> PathBuf {
        config(ctx)
    }
    fn status(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
    ) -> Result<AgentInspection, AppError> {
        Ok(McpFiles::load(ctx, self.name(), config(ctx), previous)?.status(previous.is_some()))
    }
    fn install(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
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

fn detected(paths: &HostPaths, hosts: &[Host]) -> Option<DetectedAgent> {
    let host = hosts.first()?;
    Some(DetectedAgent {
        command: host.executable.clone(),
        executable: host.executable.clone(),
        command_args: vec![],
        version: host.version.clone(),
        config_root: paths.user_home().join(".gemini/config"),
        profile: "default",
        env: Default::default(),
    })
}

fn hosts(paths: &HostPaths, resolver: &command::AgentEnvironment) -> Vec<Host> {
    let mut found = Vec::new();
    let home = paths.user_home();
    #[cfg(target_os = "macos")]
    let apps = vec![
        PathBuf::from("/Applications/Antigravity.app/Contents/MacOS/Antigravity"),
        home.join("Applications/Antigravity.app/Contents/MacOS/Antigravity"),
    ];
    #[cfg(windows)]
    let apps = scan::program_files("Antigravity")
        .into_iter()
        .map(|p| p.join("Antigravity.exe"))
        .collect::<Vec<_>>();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let apps = vec![
        PathBuf::from("/opt/Antigravity/Antigravity"),
        home.join(".local/opt/Antigravity/Antigravity"),
        home.join("Applications/Antigravity/Antigravity"),
    ];
    if let Some(executable) = apps
        .into_iter()
        .find(|p| p.is_file() && app_is_standalone(p))
    {
        #[cfg(target_os = "macos")]
        let version = executable
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| plist::Value::from_file(p.join("Info.plist")).ok())
            .and_then(|v| {
                v.as_dictionary()?
                    .get("CFBundleShortVersionString")?
                    .as_string()
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        #[cfg(not(target_os = "macos"))]
        let version = String::new();
        found.push(Host {
            name: DESKTOP_NAME,
            executable,
            version,
        });
    }
    if let Ok(Some((executable, _, version))) = resolver.detect(
        "agy",
        None,
        scan::common_bin("agy")
            .into_iter()
            .chain([home.join(".gemini/antigravity-cli/bin/agy")]),
        Default::default(),
        &[],
    ) {
        found.push(Host {
            name: CLI_NAME,
            executable,
            version: version
                .lines()
                .find(|line| !line.trim().is_empty())
                .and_then(|line| line.split_whitespace().last())
                .unwrap_or_default()
                .to_string(),
        });
    }
    found
}

#[cfg(target_os = "macos")]
fn app_is_standalone(executable: &std::path::Path) -> bool {
    executable
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| plist::Value::from_file(p.join("Info.plist")).ok())
        .and_then(|v| {
            v.as_dictionary()?
                .get("CFBundleIdentifier")?
                .as_string()
                .map(str::to_owned)
        })
        .is_some_and(|id| id == "com.google.antigravity")
}
#[cfg(not(target_os = "macos"))]
fn app_is_standalone(_: &std::path::Path) -> bool {
    true
}
