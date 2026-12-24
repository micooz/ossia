use super::*;
use serde_json::{json, Value};
use std::{fs, io::ErrorKind};

const MCP: &str = "mcpServers.ossia";
const SKILL: &str = "skill.ossia";

fn read(path: &Path) -> Result<Option<Vec<u8>>, AppError> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(record::storage(format!("{}: {e}", path.display()))),
        Ok(meta) if !meta.is_file() => Err(record::storage(format!(
            "{}: expected a regular file",
            path.display()
        ))),
        Ok(_) => fs::read(path)
            .map(Some)
            .map_err(|e| record::storage(format!("{}: {e}", path.display()))),
    }
}

struct Target {
    path: PathBuf,
    before: Option<Vec<u8>>,
    settings: Option<Value>,
}

impl Target {
    fn load(path: PathBuf, mcp: bool) -> Result<Self, AppError> {
        let before = read(&path)?;
        let settings = if mcp {
            let value = parse_json_or_empty(before.as_deref().unwrap_or_default())
                .map_err(|e| record::storage(format!("{}: {e}", path.display())))?;
            if !value.is_object() || value.get("mcpServers").is_some_and(|v| !v.is_object()) {
                return Err(record::storage(format!(
                    "{}: invalid MCP settings",
                    path.display()
                )));
            }
            Some(value)
        } else {
            None
        };
        Ok(Self {
            path,
            before,
            settings,
        })
    }

    fn id(&self) -> &'static str {
        if self.settings.is_some() {
            MCP
        } else {
            SKILL
        }
    }

    fn hash(&self) -> Option<ContentHash> {
        match &self.settings {
            Some(value) => value
                .get("mcpServers")?
                .get("ossia")
                .map(|v| ContentHash::of(v.to_string().as_bytes())),
            None => self.before.as_deref().map(ContentHash::of),
        }
    }
}

#[derive(Default)]
pub(super) struct Plan {
    targets: Vec<Target>,
    pub conflicts: Vec<AgentConflict>,
    pub complete: bool,
}

impl Plan {
    pub fn load(
        roots: &[PathBuf],
        previous: Option<&ManagedRecord>,
        removing: bool,
    ) -> Result<Self, AppError> {
        let mut plan = Self {
            complete: true,
            ..Self::default()
        };
        let entries = previous.map_or(&[][..], |r| &r.entries[..]);
        let mut paths = Vec::new();
        if !removing {
            for (index, root) in roots.iter().enumerate() {
                if roots[..index].contains(root) {
                    continue;
                }
                paths.push((root.join("settings.json"), true));
                paths.push((root.join("skills/ossia/SKILL.md"), false));
            }
        } else {
            for entry in entries {
                paths.push((PathBuf::from(&entry.path), entry.ownership_id == MCP));
            }
        }
        for (path, mcp) in paths {
            let target = Target::load(path, mcp)?;
            if let Some(hash) = target.hash() {
                if !entries.iter().any(|e| {
                    e.path == path_text(&target.path)
                        && e.ownership_id == target.id()
                        && e.sha256.as_ref() == Some(&hash)
                }) {
                    plan.conflicts.push(conflict(
                        path_text(&target.path),
                        if mcp { "json-entry" } else { "file" },
                        format!("{} is unmanaged or modified", target.id()),
                    ));
                }
            } else {
                plan.complete = false;
            }
            plan.targets.push(target);
        }
        Ok(plan)
    }

    pub fn apply(
        self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        remove: bool,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        if !overwrite && !self.conflicts.is_empty() {
            return Err(AppError::new(
                ErrorCode::Conflict,
                self.conflicts
                    .iter()
                    .map(|c| format!("{}: {}", c.target, c.message))
                    .collect::<Vec<_>>()
                    .join("; "),
            ));
        }
        let server = json!({
            "command": path_text(ctx.executable()),
            "args": ctx.mcp_command(),
            "env": ctx.integrator.launch_env()
        });
        let skill = if remove {
            None
        } else {
            Some(ctx.skill()?.into_bytes())
        };
        // Keep ownership of previously installed roots when a client disappears.
        let mut entries = previous.map(|r| r.entries.clone()).unwrap_or_default();
        let mut changes = Vec::new();
        for mut target in self.targets {
            let id = target.id();
            let path = path_text(&target.path);
            let (after, hash, kind) = if let Some(value) = &mut target.settings {
                let unchanged = !remove && value["mcpServers"].get("ossia") == Some(&server);
                if remove {
                    if value["mcpServers"].get("ossia").is_none() {
                        continue;
                    }
                    value["mcpServers"].as_object_mut().unwrap().remove("ossia");
                } else {
                    value
                        .as_object_mut()
                        .unwrap()
                        .entry("mcpServers")
                        .or_insert_with(|| json!({}))["ossia"] = server.clone();
                }
                (
                    if unchanged {
                        target.before.clone()
                    } else {
                        Some(serde_json::to_vec_pretty(value).map_err(record::storage)?)
                    },
                    Some(ContentHash::of(server.to_string().as_bytes())),
                    "json-entry",
                )
            } else {
                (
                    skill.clone(),
                    skill.as_deref().map(ContentHash::of),
                    "skill",
                )
            };
            entries.retain(|e| e.path != path);
            entries.push(ManagedEntry {
                ownership_id: id.into(),
                path,
                kind: kind.into(),
                sha256: hash,
            });
            if after != target.before {
                changes.push(transaction::File {
                    link: None,
                    path: target.path,
                    before: target.before,
                    after,
                });
            }
        }
        ctx.files.apply(changes)?;
        Ok(entries)
    }
}
