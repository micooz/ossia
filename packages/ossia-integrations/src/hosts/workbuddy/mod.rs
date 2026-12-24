use crate::hosts::marketplace::Marketplace;
use crate::resources::Resource;
use crate::*;
use ossia_types::*;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

mod detect;

const INSTALLER: Marketplace = Marketplace {
    name: "WorkBuddy",
    source: MARKETPLACE,
    plugin: PLUGIN_ID,
    root: marketplace_root,
    files: plugin_files,
    source_path: marketplace_path,
    explicit_name: true,
    notice: |state| match state {
        AgentState::Disabled => Some(AgentNotice::WorkbuddyPluginDisabled),
        AgentState::Broken => Some(AgentNotice::WorkbuddyPluginMissing),
        AgentState::Conflict => Some(AgentNotice::WorkbuddyUnmanagedConfig),
        _ => None,
    },
};
#[cfg(test)]
#[path = "../../../tests/hosts/workbuddy/mod.rs"]
mod tests;

const MARKETPLACE: &str = "ossia-workbuddy";
const PLUGIN: &str = "ossia";
const PLUGIN_ID: &str = "ossia@ossia-workbuddy";

pub(crate) struct WorkBuddy {
    instance: detect::AppInstance,
}

pub(crate) fn instances(paths: &HostPaths) -> Vec<WorkBuddy> {
    detect::instances(paths)
        .into_iter()
        .map(|instance| WorkBuddy { instance })
        .collect()
}

pub(crate) fn app_candidates(home: &Path) -> Vec<PathBuf> {
    detect::app_candidates(home)
}

impl AgentAdapter for WorkBuddy {
    fn id(&self) -> &str {
        &self.instance.id
    }

    fn name(&self) -> &str {
        "WorkBuddy"
    }

    fn icon(&self) -> &str {
        "workbuddy"
    }

    fn instance_group(&self) -> Option<&'static str> {
        Some("workbuddy")
    }

    fn default_config_root(&self, _: &HostPaths) -> String {
        path_text(&self.instance.config_root)
    }

    fn method(&self) -> InstallMethod {
        InstallMethod::Plugin
    }

    fn profile(&self) -> &'static str {
        "desktop"
    }

    fn reload_hint(&self) -> AgentNotice {
        AgentNotice::WorkbuddyReloadAndTrust
    }

    fn detect(&self, _paths: &HostPaths) -> Option<DetectedAgent> {
        detect::detect(&self.instance).ok().flatten()
    }

    fn detect_with_env(
        &self,
        _: &HostPaths,
        _: &command::AgentEnvironment,
    ) -> Result<Option<DetectedAgent>, AppError> {
        detect::detect(&self.instance)
    }

    fn config_path(&self, ctx: &AgentContext) -> PathBuf {
        installed_plugins_path(ctx.detected)
    }

    fn status(
        &self,
        ctx: &AgentContext,
        record: Option<&ManagedRecord>,
    ) -> Result<AgentInspection, AppError> {
        INSTALLER.status(ctx, record)
    }

    fn plugin_files(&self, ctx: &AgentContext) -> Result<Vec<FilePlan>, AppError> {
        plugin_files(ctx).map(|(_, files)| files)
    }

    fn install(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        INSTALLER.install(ctx, previous, overwrite)
    }

    fn sync(
        &self,
        ctx: &AgentContext,
        record: &ManagedRecord,
    ) -> Result<Option<Vec<ManagedEntry>>, AppError> {
        INSTALLER.sync(ctx, record)
    }

    fn remove(&self, ctx: &AgentContext, record: &ManagedRecord) -> Result<(), AppError> {
        INSTALLER.remove(ctx, record)?;
        cleanup_shared_dir(ctx);
        Ok(())
    }

    fn remove_legacy(&self, ctx: &AgentContext, record: &LegacyRecord) -> Result<(), AppError> {
        delete_entries(&record.entries)?;
        cleanup_shared_dir(ctx);
        Ok(())
    }
}

fn storage_key(config_root: &Path) -> String {
    let mut hash = ContentHash::of(normalize_path(&path_text(config_root)).as_bytes()).to_string();
    hash.truncate(12);
    format!("workbuddy-{hash}")
}

fn shared_instance_root(ctx: &AgentContext) -> PathBuf {
    ctx.shared_root()
        .join("workbuddy")
        .join(storage_key(&ctx.detected.config_root))
}

fn marketplace_root(ctx: &AgentContext) -> PathBuf {
    shared_instance_root(ctx).join("marketplace")
}

fn plugin_dir(ctx: &AgentContext) -> PathBuf {
    marketplace_root(ctx).join("plugins").join(PLUGIN)
}

fn plugin_manifest_path(ctx: &AgentContext) -> PathBuf {
    plugin_dir(ctx)
        .join(".codebuddy-plugin")
        .join("plugin.json")
}

fn installed_plugins_path(detected: &DetectedAgent) -> PathBuf {
    detected
        .config_root
        .join("plugins")
        .join("installed_plugins.json")
}

fn marketplace_path(entry: &Value) -> Option<&str> {
    entry
        .get("installLocation")
        .and_then(Value::as_str)
        .or_else(|| entry.pointer("/source/path").and_then(Value::as_str))
}

fn plugin_files(ctx: &AgentContext) -> Result<(String, Vec<FilePlan>), AppError> {
    let root = plugin_dir(ctx);
    let skill = ctx.skill()?;
    let icon = ctx.icon()?;
    let piano = ctx.resource(Resource::SKILL_PIANO)?;
    let single_staff = ctx.resource(Resource::SKILL_SINGLE_STAFF)?;
    let guitar_tab = ctx.resource(Resource::SKILL_GUITAR_TAB)?;
    let jianpu = ctx.resource(Resource::SKILL_JIANPU)?;
    let chinese_ensemble = ctx.resource(Resource::SKILL_CHINESE_ENSEMBLE)?;
    let server = json!({
        "type": "stdio",
        "command": path_text(ctx.executable()),
        "args": ctx.mcp_command(),
        "env": ctx.integrator.launch_env(),
    });
    let version = super::plugin_version(
        MARKETPLACE,
        &[
            skill.as_bytes(),
            &piano,
            &single_staff,
            &guitar_tab,
            &jianpu,
            &chinese_ensemble,
            &icon,
        ],
        &server,
    );
    let manifest = json!({
        "name": PLUGIN,
        "version": version,
        "description": "Local score creation, editing, engraving, and export through the Ossia runtime.",
        "author": {"name": "Ossia"},
        "license": "GPL-3.0-or-later",
        "keywords": ["score", "music", "lilypond", "mcp"],
        "skills": "./skills/",
        "mcpServers": "./.mcp.json",
    });
    let marketplace = json!({
        "name": MARKETPLACE,
        "owner": {"name": "Ossia"},
        "plugins": [{
            "name": PLUGIN,
            "source": "./plugins/ossia",
            "description": "Local score editing through the Ossia runtime.",
            "version": version,
            "category": "Productivity"
        }]
    });
    let files = vec![
        json_file(
            marketplace_root(ctx)
                .join(".codebuddy-plugin")
                .join("marketplace.json"),
            marketplace,
            "marketplace",
        ),
        json_file(plugin_manifest_path(ctx), manifest, "plugin-manifest"),
        json_file(
            root.join(".mcp.json"),
            json!({"mcpServers": {"ossia": server}}),
            "mcp",
        ),
        FilePlan {
            path: root.join("skills/ossia/SKILL.md"),
            bytes: skill.into_bytes(),
            kind: "skill",
        },
        FilePlan {
            path: root.join("skills/ossia/references/piano.ly"),
            bytes: piano,
            kind: "skill-reference",
        },
        FilePlan {
            path: root.join("skills/ossia/references/single-staff.ly"),
            bytes: single_staff,
            kind: "skill-reference",
        },
        FilePlan {
            path: root.join("skills/ossia/references/guitar-tab.ly"),
            bytes: guitar_tab,
            kind: "skill-reference",
        },
        FilePlan {
            path: root.join("skills/ossia/references/jianpu.ly"),
            bytes: jianpu,
            kind: "skill-reference",
        },
        FilePlan {
            path: root.join("skills/ossia/references/chinese-ensemble.ly"),
            bytes: chinese_ensemble,
            kind: "skill-reference",
        },
        FilePlan {
            path: root.join("assets/ossia.svg"),
            bytes: icon,
            kind: "asset",
        },
    ];
    Ok((version, files))
}

fn cleanup_shared_dir(ctx: &AgentContext) {
    let _ = fs::remove_dir_all(shared_instance_root(ctx));
}
