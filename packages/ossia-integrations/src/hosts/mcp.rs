//! Shared mcpServers.ossia configuration and optional user-level Skill.
use crate::{transaction::File, *};
use serde_json::{json, Value};

pub(super) struct McpFiles {
    config: File,
    skill: File,
    settings: Value,
    conflicts: Vec<AgentConflict>,
}

pub(super) fn server(ctx: &AgentContext) -> Value {
    json!({
        "command": path_text(ctx.executable()),
        "args": ctx.mcp_command(),
        "env": ctx.integrator.launch_env()
    })
}

pub(super) fn digest(value: &Value) -> ContentHash {
    ContentHash::of(value.to_string().as_bytes())
}

impl McpFiles {
    pub fn load(
        ctx: &AgentContext,
        name: &str,
        path: PathBuf,
        previous: Option<&ManagedRecord>,
    ) -> Result<Self, AppError> {
        let config = File::read(path)?;
        let settings = parse_json_or_empty(config.before.as_deref().unwrap_or_default())
            .map_err(|e| record::storage(format!("invalid {name} MCP configuration: {e}")))?;
        if !settings.is_object() || settings.get("mcpServers").is_some_and(|v| !v.is_object()) {
            return Err(record::storage(format!(
                "invalid {name} mcpServers configuration"
            )));
        }
        let skill = File::read(ctx.detected.config_root.join("skills/ossia/SKILL.md"))?;
        let owned = |id: &str, hash: ContentHash, path: &Path| {
            previous.is_some_and(|r| r.owns(&path_text(path), id, None, &hash))
        };
        let mut conflicts = Vec::new();
        if settings["mcpServers"]
            .get("ossia")
            .is_some_and(|v| !owned("mcpServers.ossia", digest(v), &config.path))
        {
            conflicts.push(conflict(
                "mcpServers.ossia",
                "json-entry",
                format!("{name} MCP entry is not managed or was modified"),
            ));
        }
        if skill
            .before
            .as_deref()
            .is_some_and(|bytes| !owned("skill.ossia", ContentHash::of(bytes), &skill.path))
        {
            conflicts.push(conflict(
                path_text(&skill.path),
                "file",
                format!("{name} Ossia skill is not managed or was modified"),
            ));
        }
        Ok(Self {
            config,
            skill,
            settings,
            conflicts,
        })
    }

    pub fn status(self, managed: bool) -> AgentInspection {
        AgentInspection::resources(
            managed,
            self.settings["mcpServers"].get("ossia").is_some() && self.skill.before.is_some(),
            Some(path_text(self.skill.path)),
            self.conflicts,
        )
    }

    pub fn sync(
        self,
        ctx: &AgentContext,
        previous: &ManagedRecord,
    ) -> Result<Option<Vec<ManagedEntry>>, AppError> {
        // A missing server may be a deliberate disconnect. Repair only its Skill.
        if !self.conflicts.is_empty()
            || self.settings["mcpServers"].get("ossia").is_none()
            || (self.skill.before.is_none()
                && (self.skill.link.is_some()
                    || !previous.tracked_file(&self.skill.path, "skill.ossia", "skill")))
        {
            return Ok(None);
        }
        self.install(ctx, false).map(Some)
    }

    pub fn install(
        mut self,
        ctx: &AgentContext,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        if !overwrite && !self.conflicts.is_empty() {
            return Err(conflict_error(&self.conflicts));
        }
        let entry = server(ctx);
        let skill = ctx.skill()?.into_bytes();
        let entries = vec![
            ManagedEntry {
                ownership_id: "mcpServers.ossia".into(),
                path: path_text(&self.config.path),
                kind: "json-entry".into(),
                sha256: Some(digest(&entry)),
            },
            ManagedEntry {
                ownership_id: "skill.ossia".into(),
                path: path_text(&self.skill.path),
                kind: "skill".into(),
                sha256: Some(ContentHash::of(&skill)),
            },
        ];
        self.settings["mcpServers"]["ossia"] = entry;
        self.config.after =
            Some(serde_json::to_vec_pretty(&self.settings).map_err(record::storage)?);
        self.skill.after = Some(skill);
        IntegrationPlan::new([self.config, self.skill], entries).execute(ctx)
    }

    pub fn remove(mut self, ctx: &AgentContext) -> Result<(), AppError> {
        if !self.conflicts.is_empty() {
            return Err(conflict_error(&self.conflicts));
        }
        if let Some(servers) = self
            .settings
            .get_mut("mcpServers")
            .and_then(Value::as_object_mut)
        {
            servers.remove("ossia");
        }
        if self.config.before.is_some() {
            self.config.after =
                Some(serde_json::to_vec_pretty(&self.settings).map_err(record::storage)?);
        }
        self.skill.after = None;
        IntegrationPlan::new([self.config, self.skill], Vec::new())
            .execute(ctx)
            .map(|_| ())
    }
}
