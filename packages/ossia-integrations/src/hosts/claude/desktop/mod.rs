use crate::{hosts::mcp, transaction::File, *};
use serde_json::{json, Value};
use std::path::PathBuf;

pub(crate) struct ClaudeDesktop;

#[cfg(test)]
#[path = "../../../../tests/hosts/claude/desktop/mod.rs"]
mod tests;

fn config(ctx: &AgentContext) -> PathBuf {
    ctx.detected.config_root.join("claude_desktop_config.json")
}
fn parse(file: &File) -> Result<Value, AppError> {
    let value = parse_json_or_empty(file.before.as_deref().unwrap_or_default())
        .map_err(|e| record::storage(format!("invalid Claude Desktop configuration: {e}")))?;
    if !value.is_object() || value.get("mcpServers").is_some_and(|v| !v.is_object()) {
        return Err(record::storage(
            "invalid Claude Desktop mcpServers configuration",
        ));
    }
    Ok(value)
}
fn server(value: &Value) -> Option<&Value> {
    value.get("mcpServers").and_then(|v| v.get("ossia"))
}
// Desktop records historically identify the server by the first entry's digest.
fn owned(value: &Value, record: Option<&ManagedRecord>) -> bool {
    record
        .and_then(|r| r.entries.first())
        .and_then(|e| e.sha256.as_ref())
        .is_some_and(|hash| *hash == mcp::digest(value))
}
fn plan(
    mut file: File,
    value: &Value,
    entries: Vec<ManagedEntry>,
) -> Result<IntegrationPlan, AppError> {
    file.after = Some(serde_json::to_vec_pretty(value).map_err(record::storage)?);
    Ok(IntegrationPlan::new([file], entries))
}

#[cfg(target_os = "macos")]
fn app_version(executable: &Path) -> Option<String> {
    let info = plist::Value::from_file(executable.parent()?.parent()?.join("Info.plist")).ok()?;
    info.as_dictionary()?
        .get("CFBundleShortVersionString")?
        .as_string()
        .filter(|version| !version.is_empty())
        .map(str::to_string)
}

impl AgentAdapter for ClaudeDesktop {
    fn id(&self) -> &str {
        super::GROUP.id
    }
    fn name(&self) -> &str {
        "Claude"
    }
    fn icon(&self) -> &str {
        "claude"
    }
    fn method(&self) -> InstallMethod {
        InstallMethod::Mcp
    }
    fn profile(&self) -> &'static str {
        "desktop"
    }
    fn visible_profile(&self) -> Option<&'static str> {
        Some("desktop")
    }
    fn reload_hint(&self) -> AgentNotice {
        AgentNotice::ClaudeDesktopRestart
    }
    fn detect(&self, paths: &HostPaths) -> Option<DetectedAgent> {
        let home = paths.user_home();
        #[cfg(target_os = "macos")]
        let candidates = vec![
            PathBuf::from("/Applications/Claude.app/Contents/MacOS/Claude"),
            home.join("Applications/Claude.app/Contents/MacOS/Claude"),
        ];
        #[cfg(windows)]
        let candidates = scan::desktop_candidates("Claude", ["Claude.exe", "app/Claude.exe"]);
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let candidates = vec![
            PathBuf::from("/usr/bin/claude-desktop"),
            PathBuf::from("/opt/Claude/claude-desktop"),
            home.join(".local/bin/claude-desktop"),
        ];
        let executable = candidates.into_iter().find(|p| p.is_file())?;
        #[cfg(target_os = "macos")]
        let version = app_version(&executable).unwrap_or_default();
        #[cfg(windows)]
        let version = scan::windows_version(&executable).unwrap_or_default();
        #[cfg(not(any(windows, target_os = "macos")))]
        let version = String::new();
        #[cfg(target_os = "macos")]
        let root = home.join("Library/Application Support/Claude");
        #[cfg(windows)]
        let root = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData/Roaming"))
            .join("Claude");
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let root = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("Claude");
        Some(DetectedAgent {
            command: executable.clone(),
            executable,
            command_args: vec![],
            version,
            config_root: root,
            profile: "desktop",
            env: Default::default(),
        })
    }
    fn config_path(&self, ctx: &AgentContext) -> PathBuf {
        config(ctx)
    }
    fn status(
        &self,
        ctx: &AgentContext,
        record: Option<&ManagedRecord>,
    ) -> Result<AgentInspection, AppError> {
        let value = parse(&File::read(config(ctx))?)?;
        let entry = server(&value);
        let conflict_found = entry.is_some_and(|v| !owned(v, record));
        let conflicts = if conflict_found {
            vec![conflict(
                "mcpServers.ossia",
                "user-config",
                "Claude Desktop MCP entry is not managed or was modified",
            )]
        } else {
            Vec::new()
        };
        Ok(AgentInspection::resources(
            record.is_some(),
            entry.is_some(),
            None,
            conflicts,
        ))
    }
    fn install(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        let file = File::read(config(ctx))?;
        let mut value = parse(&file)?;
        if !overwrite && server(&value).is_some_and(|v| !owned(v, previous)) {
            return Err(AppError::new(
                ErrorCode::Conflict,
                "Claude Desktop MCP entry is not managed or was modified",
            ));
        }
        let entry = mcp::server(ctx);
        let root = value.as_object_mut().expect("validated object");
        let servers = root
            .entry("mcpServers")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .expect("validated object");
        servers.insert("ossia".into(), entry.clone());
        let entries = vec![ManagedEntry {
            ownership_id: "mcpServers.ossia".into(),
            path: path_text(config(ctx)),
            kind: "json-entry".into(),
            sha256: Some(mcp::digest(&entry)),
        }];
        plan(file, &value, entries)?.execute(ctx)
    }
    fn remove(&self, ctx: &AgentContext, record: &ManagedRecord) -> Result<(), AppError> {
        let file = File::read(config(ctx))?;
        let mut value = parse(&file)?;
        if let Some(entry) = server(&value) {
            if !owned(entry, Some(record)) {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "Claude Desktop MCP entry was modified",
                ));
            }
            value
                .get_mut("mcpServers")
                .and_then(Value::as_object_mut)
                .expect("validated object")
                .remove("ossia");
            plan(file, &value, Vec::new())?.execute(ctx)?;
        }
        Ok(())
    }
    fn remove_legacy(&self, _ctx: &AgentContext, _record: &LegacyRecord) -> Result<(), AppError> {
        Ok(())
    }
}
