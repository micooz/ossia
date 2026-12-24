use crate::hosts::marketplace::Marketplace;
use crate::resources::Resource;
use crate::*;
use ossia_types::*;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

const INSTALLER: Marketplace = Marketplace {
    name: "Claude Code",
    source: MARKETPLACE,
    plugin: PLUGIN_ID,
    root: marketplace_root,
    files: plugin_files,
    source_path: marketplace_path,
    explicit_name: false,
    notice: |state| match state {
        AgentState::Disabled | AgentState::Broken | AgentState::Conflict => {
            Some(AgentNotice::RestartSession {
                agent: "Claude Code".into(),
            })
        }
        _ => None,
    },
};
#[cfg(test)]
#[path = "../../../../tests/hosts/claude/code/mod.rs"]
mod tests;

const MARKETPLACE: &str = "ossia-claude";
const PLUGIN: &str = "ossia";
const PLUGIN_ICON: &str = "./assets/ossia.svg";
const PLUGIN_ID: &str = "ossia@ossia-claude";

pub(crate) struct ClaudeCode;

impl AgentAdapter for ClaudeCode {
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
        InstallMethod::Plugin
    }

    fn profile(&self) -> &'static str {
        "code"
    }

    fn visible_profile(&self) -> Option<&'static str> {
        Some("code")
    }

    fn reload_hint(&self) -> AgentNotice {
        AgentNotice::RestartSession {
            agent: "Claude Code".into(),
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
        let root = std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| paths.user_home().join(".claude"));
        let env = command::host_env("CLAUDE_CONFIG_DIR", &root);
        let Some((executable, env, text)) = resolver.detect(
            "claude",
            paths.claude_bin.as_deref(),
            scan::common_bin("claude"),
            env,
            &["plugin", "--help"],
        )?
        else {
            return Ok(None);
        };
        let version = text
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_string();
        Ok(Some(DetectedAgent {
            command: executable.clone(),
            command_args: Vec::new(),
            executable,
            version,
            config_root: root,
            profile: "code",
            env,
        }))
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
        verify_owned_files(&record.entries)?;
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
    format!("claude-{hash}")
}

fn shared_instance_root(ctx: &AgentContext) -> PathBuf {
    ctx.shared_root()
        .join("claude")
        .join(storage_key(&ctx.detected.config_root))
}

fn marketplace_root(ctx: &AgentContext) -> PathBuf {
    shared_instance_root(ctx).join("marketplace")
}

fn plugin_dir(ctx: &AgentContext) -> PathBuf {
    marketplace_root(ctx).join("plugins").join(PLUGIN)
}

fn plugin_manifest_path(ctx: &AgentContext) -> PathBuf {
    plugin_dir(ctx).join(".claude-plugin").join("plugin.json")
}

fn installed_plugins_path(detected: &DetectedAgent) -> PathBuf {
    detected
        .config_root
        .join("plugins")
        .join("installed_plugins.json")
}

fn marketplace_path(entry: &Value) -> Option<&str> {
    entry
        .pointer("/source/path")
        .and_then(Value::as_str)
        .or_else(|| entry.get("installLocation").and_then(Value::as_str))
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
    let version = crate::hosts::plugin_version(
        MARKETPLACE,
        &[
            skill.as_bytes(),
            &piano,
            &single_staff,
            &guitar_tab,
            &jianpu,
            &chinese_ensemble,
            PLUGIN_ICON.as_bytes(),
            &icon,
        ],
        &server,
    );
    let manifest = json!({
        "name": PLUGIN,
        "version": version,
        "icon": PLUGIN_ICON,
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
                .join(".claude-plugin")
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
            path: root.join(PLUGIN_ICON),
            bytes: icon,
            kind: "asset",
        },
    ];
    Ok((version, files))
}

fn cleanup_shared_dir(ctx: &AgentContext) {
    let root = shared_instance_root(ctx);
    for path in [
        root.join("marketplace/plugins/ossia/skills/ossia/references"),
        root.join("marketplace/plugins/ossia/skills/ossia"),
        root.join("marketplace/plugins/ossia/skills"),
        root.join("marketplace/plugins/ossia/.claude-plugin"),
        root.join("marketplace/plugins/ossia/assets"),
        root.join("marketplace/plugins/ossia"),
        root.join("marketplace/plugins"),
        root.join("marketplace/.claude-plugin"),
        root.join("marketplace"),
        root,
    ] {
        let _ = fs::remove_dir(path);
    }
}
