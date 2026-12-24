mod config;
mod detect;

#[cfg(test)]
#[path = "../../../tests/hosts/opencode/mod.rs"]
mod tests;

use crate::agent::Client;
use crate::*;
use config::{Config, Entry, V2};
pub(crate) use detect::config_root;
use jsonc_parser::{cst::CstInputValue, json};
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};
use transaction::File;

const DESCRIPTION: &str = "Create, import, edit, and manage scores with Ossia";
const PROMPT: &str = "Load the ossia skill and follow its instructions. If no request is provided, ask what the user would like to do with Ossia.\n\n$ARGUMENTS\n";
const TOOL_NAMES: &str = "In OpenCode, resolve the tool names in this skill and the guide under the `ossia` MCP server. For example, `ossia_guide` is exposed as `ossia_ossia_guide` directly or `tools.ossia.ossia_guide` in Code Mode.";

#[derive(Default)]
pub(crate) struct OpenCode {
    clients: OnceLock<Vec<Client>>,
    config: OnceLock<PathBuf>,
}

fn server(ctx: &AgentContext, native: bool) -> CstInputValue {
    let mut command = vec![path_text(ctx.executable())];
    command.extend(ctx.mcp_command());
    let environment = CstInputValue::Object(
        ctx.integrator
            .launch_env()
            .into_iter()
            .map(|(name, value)| (name, value.into()))
            .collect(),
    );
    if native {
        json!({type: "local", command: command, environment: environment, disabled: false})
    } else {
        json!({type: "local", command: command, environment: environment, enabled: true})
    }
}

// Remember which V2 server maps Ossia created. Even an empty map blocks V1.
const WITH_SERVERS: &str = "json-entry-with-servers";

struct Installation {
    config: Config,
    server_kind: &'static str,
    skill: File,
    command: Option<File>,
}

fn managed(path: &Path, id: &str, kind: &str, sha256: Option<ContentHash>) -> ManagedEntry {
    ManagedEntry {
        ownership_id: id.into(),
        kind: kind.into(),
        path: path_text(path),
        sha256,
    }
}

impl Installation {
    fn read(
        root: &Path,
        config: Config,
        previous: Option<&ManagedRecord>,
    ) -> Result<Self, AppError> {
        let doc = &config.docs[config.server.index];
        let owns_servers = config.server.key == V2
            && (doc.servers().is_none()
                || previous.is_some_and(|record| {
                    record.entries.iter().any(|entry| {
                        entry.ownership_id == V2
                            && entry.path == path_text(&doc.file.path)
                            && entry.kind == WITH_SERVERS
                    })
                }));
        let skill = File::read(root.join("skills/ossia/SKILL.md"))?;
        let current = File::read(root.join("commands/ossia.md"))?;
        let old = File::read(root.join("command/ossia.md"))?;
        let mut sources = Vec::new();
        for file in [&current, &old] {
            if file.before.is_some() {
                sources.push(path_text(&file.path));
            }
        }
        if let Some(command) = config.command {
            sources.push(format!(
                "{} ({})",
                config.docs[command.index].file.path.display(),
                command.key
            ));
        }
        if sources.len() > 1 {
            return Err(record::storage(format!(
                "multiple /ossia commands: {}",
                sources.join(", ")
            )));
        }
        let command =
            config
                .command
                .is_none()
                .then_some(if old.before.is_some() { old } else { current });
        Ok(Self {
            config,
            server_kind: if owns_servers {
                WITH_SERVERS
            } else {
                "json-entry"
            },
            skill,
            command,
        })
    }

    fn entries(&self) -> Result<Vec<ManagedEntry>, AppError> {
        let json_entry = |entry: Entry, id: &str, kind: &str| -> Result<ManagedEntry, AppError> {
            let doc = &self.config.docs[entry.index];
            Ok(managed(&doc.file.path, id, kind, doc.hash(entry.key)?))
        };
        let file_entry = |file: &File, id: &str, kind: &str| {
            managed(
                &file.path,
                id,
                kind,
                file.after.as_deref().map(ContentHash::of),
            )
        };
        let server = self.config.server;
        let command = match self.config.command {
            Some(entry) => json_entry(entry, "command.ossia", "json-entry")?,
            None => file_entry(self.command.as_ref().unwrap(), "command.ossia", "command"),
        };
        Ok(vec![
            json_entry(server, server.key, self.server_kind)?,
            file_entry(&self.skill, "skill.ossia", "skill"),
            command,
        ])
    }

    fn inspect(&self, previous: Option<&ManagedRecord>) -> Result<AgentInspection, AppError> {
        // A different global root must not detach the original installation on sync or remove.
        if let Some(old) = previous.and_then(|record| {
            record
                .entries
                .iter()
                .find(|e| e.ownership_id == "skill.ossia")
        }) {
            if old.path != path_text(&self.skill.path) {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    format!(
                        "OpenCode configuration directory changed. Original Skill: {}",
                        old.path
                    ),
                ));
            }
        }
        let entries = self.entries()?;
        let mut conflicts = Vec::new();
        for entry in &entries {
            let Some(hash) = &entry.sha256 else { continue };
            let owned = previous
                .is_some_and(|r| r.owns(&entry.path, &entry.ownership_id, Some(&entry.kind), hash));
            if !owned {
                conflicts.push(conflict(
                    &entry.path,
                    &entry.kind,
                    format!(
                        "OpenCode {} is not managed or was modified",
                        entry.ownership_id
                    ),
                ));
            }
        }
        Ok(AgentInspection::resources(
            previous.is_some(),
            entries.iter().all(|e| e.sha256.is_some()),
            Some(path_text(&self.skill.path)),
            conflicts,
        ))
    }

    fn apply(
        mut self,
        ctx: &AgentContext,
        installing: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        let install = installing.then_some(ctx);
        let entry = self.config.server;
        let doc = &mut self.config.docs[entry.index];
        doc.edit(entry.key, install.map(|ctx| server(ctx, entry.key == V2)))?;
        if install.is_none() && self.server_kind == WITH_SERVERS {
            doc.remove_empty_servers();
        }
        self.skill.after = install
            .map(|ctx| {
                let mut skill = ctx.skill()?;
                skill.push_str(&format!("\n## OpenCode\n\n{TOOL_NAMES}\n"));
                Ok::<_, AppError>(skill.into_bytes())
            })
            .transpose()?;
        if let Some(entry) = self.config.command {
            self.config.docs[entry.index].edit(
                entry.key,
                install.map(|_| json!({description: DESCRIPTION, template: PROMPT})),
            )?;
        } else if let Some(file) = &mut self.command {
            file.after = install
                .map(|_| format!("---\ndescription: {DESCRIPTION}\n---\n\n{PROMPT}").into_bytes());
        }
        let entries = self.entries()?;
        let mut files = vec![];
        for doc in self.config.docs {
            files.push(doc.finish()?);
        }
        files.push(self.skill);
        files.extend(self.command);
        IntegrationPlan::new(files, entries).execute(ctx)
    }
}

impl OpenCode {
    fn clients(&self) -> &[Client] {
        self.clients.get().map(Vec::as_slice).unwrap_or_default()
    }

    fn load(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        removing: bool,
    ) -> Result<Installation, AppError> {
        let clients = self.clients();
        let prefer_v2 = !clients.is_empty() && clients.iter().all(|c| detect::major(c) == Some(2));
        let root = &ctx.detected.config_root;
        let config = Config::read(root, prefer_v2)?;
        self.config
            .get_or_init(|| config.docs[config.server.index].file.path.clone());
        if !removing && config.native_v2 && clients.iter().any(|c| detect::major(c) == Some(1)) {
            return Err(AppError::new(
                ErrorCode::RuntimeIncompatible,
                "OpenCode V1 cannot load V2 mcp.servers configuration",
            ));
        }
        Installation::read(root, config, previous)
    }
}

impl AgentAdapter for OpenCode {
    fn default_config_root(&self, paths: &HostPaths) -> String {
        path_text(config_root(paths))
    }
    fn id(&self) -> &str {
        "opencode"
    }
    fn name(&self) -> &str {
        "OpenCode"
    }
    fn icon(&self) -> &str {
        "opencode"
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
        if self.clients.get().is_none() {
            let _ = self.clients.set(detect::clients(paths, resolver)?);
        }
        Ok(self.clients().first().map(|client| DetectedAgent {
            executable: client.executable.clone(),
            command: client.executable.clone(),
            command_args: vec![],
            version: client.version.clone(),
            config_root: config_root(paths),
            profile: self.profile(),
            env: Default::default(),
        }))
    }

    fn client_policy(&self) -> ClientPolicy<'_> {
        ClientPolicy::Shared(self.clients())
    }

    fn config_path(&self, ctx: &AgentContext) -> PathBuf {
        self.config.get().cloned().unwrap_or_else(|| {
            let jsonc = ctx.detected.config_root.join("opencode.jsonc");
            if jsonc.exists() {
                jsonc
            } else {
                ctx.detected.config_root.join("opencode.json")
            }
        })
    }

    fn status(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
    ) -> Result<AgentInspection, AppError> {
        self.load(ctx, previous, false)?.inspect(previous)
    }

    fn install(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        let installation = self.load(ctx, previous, false)?;
        let status = installation.inspect(previous)?;
        if !overwrite && !status.conflicts.is_empty() {
            return Err(conflict_error(&status.conflicts));
        }
        installation.apply(ctx, true)
    }

    fn sync(
        &self,
        ctx: &AgentContext,
        previous: &ManagedRecord,
    ) -> Result<Option<Vec<ManagedEntry>>, AppError> {
        let installation = self.load(ctx, Some(previous), false)?;
        let status = installation.inspect(Some(previous))?;
        if !status.installed {
            if status.state != AgentState::Broken {
                return Ok(None);
            }
            // Only recreate known companion files, never a removed MCP entry
            // or an inline command the user deleted from their configuration.
            for entry in installation
                .entries()?
                .iter()
                .filter(|e| e.sha256.is_none())
            {
                let path = Path::new(&entry.path);
                if !matches!(entry.kind.as_str(), "skill" | "command")
                    || path.is_symlink()
                    || !previous.tracked_file(path, &entry.ownership_id, &entry.kind)
                {
                    return Ok(None);
                }
            }
        }
        installation.apply(ctx, true).map(Some)
    }

    fn remove(&self, ctx: &AgentContext, previous: &ManagedRecord) -> Result<(), AppError> {
        let installation = self.load(ctx, Some(previous), true)?;
        let status = installation.inspect(Some(previous))?;
        if !status.conflicts.is_empty() {
            return Err(conflict_error(&status.conflicts));
        }
        installation.apply(ctx, false).map(|_| ())
    }

    fn remove_legacy(&self, _: &AgentContext, _: &LegacyRecord) -> Result<(), AppError> {
        Ok(())
    }
}
