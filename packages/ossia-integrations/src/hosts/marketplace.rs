//! User-scoped plugins installed via a local marketplace.
use crate::*;
use serde_json::Value;
use std::fs;

enum Check {
    Status { managed: bool },
    Install { managed: bool },
    Remove,
}

type PluginFiles = fn(&AgentContext) -> Result<(String, Vec<FilePlan>), AppError>;

pub(super) struct Marketplace {
    pub name: &'static str,
    pub source: &'static str,
    pub plugin: &'static str,
    pub root: fn(&AgentContext) -> PathBuf,
    pub files: PluginFiles,
    pub source_path: fn(&Value) -> Option<&str>,
    pub explicit_name: bool,
    pub notice: fn(AgentState) -> Option<AgentNotice>,
}

fn known_marketplaces_path(detected: &DetectedAgent) -> PathBuf {
    detected
        .config_root
        .join("plugins")
        .join("known_marketplaces.json")
}

fn run(ctx: &AgentContext, args: &[&str]) -> Result<String, AppError> {
    let args = args
        .iter()
        .map(|value| (*value).to_string())
        .collect::<Vec<_>>();
    command::run_with_prefix(
        &ctx.detected.command,
        &ctx.detected.command_args,
        &args,
        &ctx.detected.env,
    )
}

fn same_path(left: &str, right: &Path) -> bool {
    Path::new(left)
        .canonicalize()
        .ok()
        .zip(right.canonicalize().ok())
        .is_some_and(|(left, right)| left == right)
        || normalize_path(left) == normalize_path(&path_text(right))
}

impl Marketplace {
    fn read_json(&self, path: &Path) -> Result<Option<Value>, AppError> {
        if !path.exists() {
            return Ok(None);
        }
        let bytes = fs::read(path).map_err(record::storage)?;
        serde_json::from_slice(&bytes).map(Some).map_err(|error| {
            record::storage(format!(
                "invalid {} configuration {}: {error}",
                self.name,
                path.display()
            ))
        })
    }

    fn plugin_entry(&self, ctx: &AgentContext) -> Result<Option<Value>, AppError> {
        let text = run(ctx, &["plugin", "list", "--json"])?;
        let value: Value = serde_json::from_str(&text).map_err(|error| {
            AppError::new(
                ErrorCode::RuntimeUnavailable,
                format!("{} plugin list returned invalid JSON: {error}", self.name),
            )
        })?;
        Ok(value.as_array().and_then(|items| {
            items
                .iter()
                .find(|item| item.get("id").and_then(Value::as_str) == Some(self.plugin))
                .cloned()
        }))
    }

    fn marketplace_entry(&self, ctx: &AgentContext) -> Result<Option<Value>, AppError> {
        let value = self.read_json(&known_marketplaces_path(ctx.detected))?;
        Ok(value.and_then(|value| value.get(self.source).cloned()))
    }

    fn marketplace_matches(&self, ctx: &AgentContext, entry: &Value) -> bool {
        (self.source_path)(entry).is_some_and(|path| same_path(path, &(self.root)(ctx)))
    }

    fn conflicts(
        &self,
        ctx: &AgentContext,
        marketplace: Option<&Value>,
        plugin: Option<&Value>,
        check: Check,
    ) -> Vec<AgentConflict> {
        let mut conflicts = Vec::new();
        if marketplace.is_some_and(|m| !self.marketplace_matches(ctx, m)) {
            conflicts.push(conflict(
                self.source,
                "user-config",
                format!(
                    "the {} marketplace name belongs to another source",
                    self.name
                ),
            ));
        }
        if let Some(plugin) = plugin {
            let user_scope = plugin.get("scope").and_then(Value::as_str) == Some("user");
            if !user_scope {
                conflicts.push(conflict(
                    self.plugin,
                    "user-config",
                    format!("the {} plugin is installed in another scope", self.name),
                ));
            }
            // Status reports both problems. Installation prioritizes a scope mismatch.
            if match check {
                Check::Status { managed } => !managed,
                Check::Install { managed } => !managed && user_scope,
                Check::Remove => false,
            } {
                conflicts.push(conflict(
                    self.plugin,
                    "unmanaged",
                    format!(
                        "the {} plugin exists without an ownership record",
                        self.name
                    ),
                ));
            }
        }
        conflicts
    }

    pub(crate) fn status(
        &self,
        ctx: &AgentContext,
        record: Option<&ManagedRecord>,
    ) -> Result<AgentInspection, AppError> {
        let plugin = self.plugin_entry(ctx)?;
        let marketplace = self.marketplace_entry(ctx)?;
        let mut conflicts = self.conflicts(
            ctx,
            marketplace.as_ref(),
            plugin.as_ref(),
            Check::Status {
                managed: record.is_some(),
            },
        );
        if let Some(record) = record {
            conflicts.extend(record_file_conflicts(&record.entries));
        }
        let installed = plugin
            .as_ref()
            .is_some_and(|plugin| plugin.get("installPath").and_then(Value::as_str).is_some())
            && marketplace
                .as_ref()
                .is_some_and(|marketplace| self.marketplace_matches(ctx, marketplace));
        let enabled = plugin
            .as_ref()
            .and_then(|plugin| plugin.get("enabled"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let install_path_missing = plugin
            .as_ref()
            .and_then(|plugin| plugin.get("installPath"))
            .and_then(Value::as_str)
            .is_some_and(|path| !Path::new(path).exists());
        let missing_files = record.is_some_and(|record| record_files_missing(&record.entries));
        let managed = record.is_some();
        let state = if !conflicts.is_empty() {
            AgentState::Conflict
        } else if missing_files || install_path_missing || (managed && !installed) {
            AgentState::Broken
        } else if installed && !enabled {
            AgentState::Disabled
        } else if installed {
            AgentState::Installed
        } else {
            AgentState::Available
        };
        let message = (self.notice)(state);
        let path = plugin
            .as_ref()
            .and_then(|plugin| plugin.get("installPath"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| path_text((self.root)(ctx).join("plugins/ossia")));
        Ok(AgentInspection {
            state,
            installed,
            enabled,
            path: Some(path),
            message,
            conflicts,
        })
    }

    pub(crate) fn install(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        let (_version, files) = (self.files)(ctx)?;
        let plugin = self.plugin_entry(ctx)?;
        let marketplace = self.marketplace_entry(ctx)?;
        let mut plan = PluginPlan::inspect(files, previous, overwrite);
        if !overwrite {
            plan.conflicts.extend(self.conflicts(
                ctx,
                marketplace.as_ref(),
                plugin.as_ref(),
                Check::Install {
                    managed: previous.is_some(),
                },
            ));
        }
        let files = plan.checked()?;
        let previous_version = plugin
            .as_ref()
            .and_then(|plugin| plugin.get("version"))
            .and_then(Value::as_str)
            .map(str::to_string);
        self.refresh(ctx, files, previous_version)
    }

    pub(crate) fn sync(
        &self,
        ctx: &AgentContext,
        record: &ManagedRecord,
    ) -> Result<Option<Vec<ManagedEntry>>, AppError> {
        let Some(plugin) = self.plugin_entry(ctx)? else {
            return Ok(None);
        };
        if plugin.get("scope").and_then(Value::as_str) != Some("user")
            || !plugin
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        {
            return Ok(None);
        }
        let Some(marketplace) = self.marketplace_entry(ctx)? else {
            return Ok(None);
        };
        if !self.marketplace_matches(ctx, &marketplace) {
            return Ok(None);
        }
        if !record_file_conflicts(&record.entries).is_empty() {
            return Ok(None);
        }
        let (version, files) = (self.files)(ctx)?;
        if !file_conflicts(&files, Some(record)).is_empty() {
            return Ok(None);
        }
        if plugin.get("version").and_then(Value::as_str) == Some(version.as_str())
            && !record_files_missing(&record.entries)
        {
            return Ok(Some(record.entries.clone()));
        }
        let previous_version = plugin
            .get("version")
            .and_then(Value::as_str)
            .map(str::to_string);
        self.refresh(ctx, files, previous_version).map(Some)
    }

    pub(crate) fn remove(
        &self,
        ctx: &AgentContext,
        record: &ManagedRecord,
    ) -> Result<(), AppError> {
        let plugin = self.plugin_entry(ctx)?;
        let marketplace = self.marketplace_entry(ctx)?;
        if let Some(problem) = self
            .conflicts(ctx, marketplace.as_ref(), plugin.as_ref(), Check::Remove)
            .first()
        {
            return Err(AppError::new(ErrorCode::Conflict, &problem.message));
        }
        if plugin.is_some() {
            run(
                ctx,
                &["plugin", "uninstall", self.plugin, "--scope", "user", "-y"],
            )?;
        }
        if marketplace.is_some() {
            run(ctx, &["plugin", "marketplace", "remove", self.source])?;
        }
        delete_entries(&record.entries)?;
        Ok(())
    }

    fn refresh(
        &self,
        ctx: &AgentContext,
        files: Vec<FilePlan>,
        previous_version: Option<String>,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        let result =
            PluginPlan::prepare(files).and_then(|plan| plan.activate(|| self.activate(ctx)));
        if result.is_err() {
            if let Some(version) = previous_version {
                let _ = self.activate_version(ctx, &version);
            }
        }
        result
    }

    fn activate(&self, ctx: &AgentContext) -> Result<(), AppError> {
        if self.marketplace_entry(ctx)?.is_some() {
            run(ctx, &["plugin", "marketplace", "remove", self.source])?;
        } else if self.plugin_entry(ctx)?.is_some() {
            run(
                ctx,
                &["plugin", "uninstall", self.plugin, "--scope", "user", "-y"],
            )?;
        }
        let marketplace = path_text((self.root)(ctx));
        let mut args = vec!["plugin", "marketplace", "add", &marketplace];
        if self.explicit_name {
            args.extend(["--name", self.source]);
        }
        run(ctx, &args)?;
        run(ctx, &["plugin", "install", self.plugin, "--scope", "user"])?;
        let plugin = self.plugin_entry(ctx)?.ok_or_else(|| {
            AppError::new(
                ErrorCode::RuntimeUnavailable,
                format!("{} did not report the installed Ossia plugin", self.name),
            )
        })?;
        if !plugin
            .get("enabled")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                format!(
                    "{} installed the Ossia plugin but left it disabled",
                    self.name
                ),
            ));
        }
        Ok(())
    }

    fn activate_version(&self, ctx: &AgentContext, version: &str) -> Result<(), AppError> {
        self.activate(ctx)?;
        let plugin = self.plugin_entry(ctx)?.ok_or_else(|| {
            AppError::new(
                ErrorCode::RuntimeUnavailable,
                format!("{} did not report the restored Ossia plugin", self.name),
            )
        })?;
        if plugin.get("version").and_then(Value::as_str) != Some(version) {
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                format!("{} restored a different Ossia plugin version", self.name),
            ));
        }
        Ok(())
    }
}
