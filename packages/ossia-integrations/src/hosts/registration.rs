//! Transactional ownership of one JSON entry and its companion files.
use super::mcp::digest;
use crate::{transaction::File, *};
use serde_json::Value;

pub(super) fn validate_root(root: &Path) -> Result<(), AppError> {
    let shared = |path: &Path| {
        path.components().any(|c| {
            c == std::path::Component::ParentDir || c.as_os_str().eq_ignore_ascii_case(".agents")
        })
    };
    if !root.is_absolute()
        || shared(root)
        || root
            .ancestors()
            .find(|p| p.exists())
            .map(Path::canonicalize)
            .transpose()
            .map_err(record::storage)?
            .as_deref()
            .is_some_and(shared)
    {
        return Err(AppError::new(
            ErrorCode::Conflict,
            "Expected a product-specific configuration directory",
        ));
    }
    Ok(())
}

// Never follow a user-level redirect into a cross-product Skill directory.
fn private_file(root: &Path, path: PathBuf) -> Result<File, AppError> {
    if path
        .ancestors()
        .take_while(|p| p.starts_with(root))
        .any(|p| p.is_symlink())
    {
        return Err(AppError::new(
            ErrorCode::Conflict,
            format!(
                "Expected a product-specific configuration path: {}",
                path.display()
            ),
        ));
    }
    File::read(path)
}

pub(super) struct Registration {
    pub inspection: AgentInspection,
    config: File,
    registered: bool,
    install: Option<Vec<u8>>,
    remove: Option<Vec<u8>>,
    changes: Vec<File>,
    entries: Vec<ManagedEntry>,
}

pub(super) struct Entry {
    pub id: &'static str,
    pub current: Option<Value>,
    pub desired: Value,
    pub installed: Value,
    pub removed: Value,
}

pub(super) fn read_config(ctx: &AgentContext, path: PathBuf) -> Result<(File, Value), AppError> {
    let root = &ctx.detected.config_root;
    validate_root(root)?;
    let config = private_file(root, path)?;
    let settings =
        parse_json_or_empty(config.before.as_deref().unwrap_or_default()).map_err(|e| {
            record::storage(format!(
                "Invalid configuration at {}: {e}",
                config.path.display()
            ))
        })?;
    if !settings.is_object() {
        return Err(record::storage(format!(
            "Expected JSON object at {}",
            config.path.display()
        )));
    }
    Ok((config, settings))
}

impl Registration {
    pub fn inspect(
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        skill: PathBuf,
        plans: Vec<FilePlan>,
        config: File,
        entry: Entry,
    ) -> Result<Self, AppError> {
        let root = &ctx.detected.config_root;
        let Entry {
            id,
            desired,
            current,
            installed,
            removed,
        } = entry;
        let mut conflicts = vec![];
        let mut changes = vec![];
        let mut entries = vec![];
        let mut complete = true;
        for plan in plans {
            let mut file = private_file(root, plan.path)?;
            let entry = file_entry(&file.path, &plan.bytes, plan.kind);
            if let Some(bytes) = &file.before {
                if !previous.is_some_and(|r| {
                    r.owns(
                        &entry.path,
                        &entry.ownership_id,
                        Some(plan.kind),
                        &ContentHash::of(bytes),
                    )
                }) {
                    conflicts.push(conflict(
                        &entry.path,
                        plan.kind,
                        "Ossia file is unmanaged or modified",
                    ));
                }
            } else {
                complete = false;
            }
            file.after = Some(plan.bytes);
            entries.push(entry);
            changes.push(file);
        }
        let config_path = path_text(&config.path);
        if previous.is_some_and(|r| {
            r.entries
                .iter()
                .any(|e| e.ownership_id == id && e.path != config_path)
        }) {
            return Err(AppError::new(
                ErrorCode::Conflict,
                "Configuration root changed. Restore the previous root before disconnecting.",
            ));
        }
        if let Some(current) = &current {
            if !previous
                .is_some_and(|r| r.owns(&config_path, id, Some("json-entry"), &digest(current)))
            {
                conflicts.push(conflict(
                    id,
                    "json-entry",
                    format!("{id} is unmanaged or modified"),
                ));
            }
        } else {
            complete = false;
        }
        entries.push(ManagedEntry {
            ownership_id: id.into(),
            path: config_path,
            kind: "json-entry".into(),
            sha256: Some(digest(&desired)),
        });

        let encode =
            |settings: &Value| serde_json::to_vec_pretty(settings).map_err(record::storage);
        Ok(Self {
            inspection: AgentInspection::resources(
                previous.is_some(),
                complete,
                Some(path_text(skill)),
                conflicts,
            ),
            config,
            registered: current.is_some(),
            install: (current.as_ref() != Some(&desired))
                .then(|| encode(&installed))
                .transpose()?,
            remove: current.is_some().then(|| encode(&removed)).transpose()?,
            changes,
            entries,
        })
    }

    pub fn install(
        mut self,
        ctx: &AgentContext,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        if !overwrite && !self.inspection.conflicts.is_empty() {
            return Err(conflict_error(&self.inspection.conflicts));
        }
        if let Some(bytes) = self.install {
            self.config.after = Some(bytes);
        }
        self.changes.push(self.config);
        IntegrationPlan::new(self.changes, self.entries).execute(ctx)
    }

    pub fn sync(self, ctx: &AgentContext) -> Result<Option<Vec<ManagedEntry>>, AppError> {
        if !self.registered || !self.inspection.conflicts.is_empty() {
            return Ok(None);
        }
        self.install(ctx, false).map(Some)
    }

    pub fn remove(mut self, ctx: &AgentContext) -> Result<(), AppError> {
        if !self.inspection.conflicts.is_empty() {
            return Err(conflict_error(&self.inspection.conflicts));
        }
        for file in &mut self.changes {
            file.after = None;
        }
        if let Some(bytes) = self.remove {
            self.config.after = Some(bytes);
        }
        self.changes.insert(0, self.config);
        IntegrationPlan::new(self.changes, vec![])
            .execute(ctx)
            .map(|_| ())
    }
}

#[cfg(test)]
#[path = "../../tests/hosts/registration.rs"]
pub(crate) mod tests;
