mod detect;
use super::{
    mcp::server,
    registration::{self, Entry, Registration},
};
use crate::*;
use serde_json::json;

pub(crate) struct ZCode;

impl ZCode {
    fn inspect(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
    ) -> Result<Registration, AppError> {
        let (config, mut settings) = registration::read_config(ctx, self.config_path(ctx))?;
        let plugin = ctx.detected.config_root.join("cli/ossia-plugin");
        let skill = plugin.join("skills/ossia");
        let mut plans = ctx.integrator.skill_files(&skill)?;
        let mut mcp = server(ctx);
        mcp["type"] = json!("stdio");
        plans.push(json_file(
            plugin.join(".zcode-plugin/plugin.json"),
            json!({
                "name": "ossia",
                "version": env!("CARGO_PKG_VERSION"),
                "description": "Ossia",
                "skills": "./skills",
                "mcpServers": { "ossia": mcp }
            }),
            "plugin",
        ));

        let invalid = || record::storage("Invalid ZCode plugins configuration");
        if settings.get("plugins").is_some_and(|v| !v.is_object()) {
            return Err(invalid());
        }
        let disabled = settings["plugins"]["enabled"] == false
            || settings["plugins"]["enabledPlugins"]["ossia@inline"] == false;
        let plugin_path = path_text(&plugin);
        let dirs = &mut settings["plugins"]["dirs"];
        if dirs.is_null() {
            *dirs = json!([]);
        }
        let dirs = dirs.as_array_mut().ok_or_else(invalid)?;
        let mut found = None;
        for (i, dir) in dirs.iter().enumerate() {
            if Path::new(dir.as_str().ok_or_else(invalid)?) == Path::new(&plugin_path)
                && found.replace(i).is_some()
            {
                return Err(invalid());
            }
        }
        let current = found.map(|i| dirs.remove(i));
        let removed = settings.clone();
        let desired = json!(plugin_path);
        settings["plugins"]["dirs"]
            .as_array_mut()
            .unwrap()
            .push(desired.clone());
        let mut registration = Registration::inspect(
            ctx,
            previous,
            skill,
            plans,
            config,
            Entry {
                id: "plugins.dirs.ossia",
                current,
                desired,
                installed: settings,
                removed,
            },
        )?;
        if disabled {
            registration.inspection.state = AgentState::Disabled;
            registration.inspection.enabled = false;
        }
        Ok(registration)
    }
}

impl AgentAdapter for ZCode {
    fn id(&self) -> &str {
        "zcode"
    }
    fn name(&self) -> &str {
        "ZCode"
    }
    fn icon(&self) -> &str {
        self.id()
    }
    fn method(&self) -> InstallMethod {
        InstallMethod::Plugin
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
        Ok(detect::client(paths, resolver)?.map(|host| DetectedAgent {
            executable: host.executable.clone(),
            command: host.executable,
            command_args: vec![],
            version: host.version,
            config_root: detect::root(paths),
            profile: self.profile(),
            env: Default::default(),
        }))
    }
    fn config_path(&self, ctx: &AgentContext) -> PathBuf {
        ctx.detected.config_root.join("cli/config.json")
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
        if registration.inspection.state == AgentState::Disabled {
            return Err(AppError::new(
                ErrorCode::Conflict,
                "Enable plugins and ossia@inline in ZCode first",
            ));
        }
        registration.install(ctx, overwrite)
    }
    fn sync(
        &self,
        ctx: &AgentContext,
        previous: &ManagedRecord,
    ) -> Result<Option<Vec<ManagedEntry>>, AppError> {
        let registration = self.inspect(ctx, Some(previous))?;
        if registration.inspection.state == AgentState::Disabled {
            return Ok(None);
        }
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
#[path = "../../../tests/hosts/zcode/mod.rs"]
mod tests;
