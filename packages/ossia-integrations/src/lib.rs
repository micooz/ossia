mod agent;
mod aggregation;
mod command;
mod discovery;
mod environment;
mod files;
mod hosts;
mod intent;
pub mod launcher;
mod lifecycle;
mod plan;
mod preview;
mod record;
mod registry;
mod resources;
mod scan;
mod transaction;

pub use environment::HostPaths;
pub use preview::{InstallPreview, LegacyCleanup};
pub use record::{ManagedEntry, ManagedRecord, TEMPLATE_VERSION};
use resources::{Resource, ResourceSource};

use agent::{AgentAdapter, AgentContext, AgentInspection};
use aggregation::ClientPolicy;
use files::*;
use ossia_types::*;
use plan::{IntegrationPlan, PluginPlan};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

static SYNCING: AtomicBool = AtomicBool::new(false);

pub(crate) use agent::DetectedAgent;
pub(crate) use record::LegacyRecord;

#[derive(Debug, Clone)]
pub struct Integrator {
    home: PathBuf,
    executable: PathBuf,
    shared_root: PathBuf,
    resources: ResourceSource,
    paths: HostPaths,
    port: u16,
}

impl Integrator {
    pub fn new(
        home: impl AsRef<Path>,
        executable: impl AsRef<Path>,
        port: u16,
    ) -> Result<Self, AppError> {
        Self::with_paths(home, executable, HostPaths::detected(), port)
    }

    pub fn with_paths(
        home: impl AsRef<Path>,
        executable: impl AsRef<Path>,
        paths: HostPaths,
        port: u16,
    ) -> Result<Self, AppError> {
        let home = absolute_path(home.as_ref(), "integration home")?;
        let shared_root = default_shared_root(&home)?;
        Self::build(
            home,
            executable,
            ResourceSource::Bundled,
            paths,
            shared_root,
            port,
        )
    }

    pub fn with_resource_dir(
        home: impl AsRef<Path>,
        executable: impl AsRef<Path>,
        resources: impl AsRef<Path>,
        paths: HostPaths,
        port: u16,
    ) -> Result<Self, AppError> {
        let home = absolute_path(home.as_ref(), "integration home")?;
        let shared_root = default_shared_root(&home)?;
        Self::build(
            home,
            executable,
            ResourceSource::directory(resources.as_ref())?,
            paths,
            shared_root,
            port,
        )
    }

    pub fn with_shared_root(mut self, root: impl AsRef<Path>) -> Result<Self, AppError> {
        self.shared_root = absolute_path(root.as_ref(), "shared integration root")?;
        Ok(self)
    }

    fn build(
        home: impl AsRef<Path>,
        executable: impl AsRef<Path>,
        resources: ResourceSource,
        paths: HostPaths,
        shared_root: PathBuf,
        port: u16,
    ) -> Result<Self, AppError> {
        Ok(Self {
            home: absolute_path(home.as_ref(), "integration home")?,
            executable: absolute_path(executable.as_ref(), "integration executable")?,
            shared_root: absolute_path(&shared_root, "shared integration root")?,
            resources,
            paths,
            port,
        })
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn shared_root(&self) -> &Path {
        &self.shared_root
    }

    pub fn executable(&self) -> &Path {
        &self.executable
    }

    pub fn paths(&self) -> &HostPaths {
        &self.paths
    }

    /// Return the current instance's Skill and MCP configuration for manual installation.
    pub fn manual_integration(&self) -> Result<AgentManualIntegration, AppError> {
        let root = self.home.join("integrations/manual/skills/ossia");
        let skill_path = root.join("SKILL.md");
        let files = self.skill_files(&root)?;
        write_files(&files)?;
        Ok(AgentManualIntegration {
            command: path_text(&self.executable),
            args: self.mcp_command(),
            env: self.launch_env(),
            skill_path: path_text(skill_path),
        })
    }

    fn skill_files(&self, root: &Path) -> Result<Vec<FilePlan>, AppError> {
        let mut files = vec![FilePlan {
            path: root.join("SKILL.md"),
            bytes: self.skill()?.into_bytes(),
            kind: "skill",
        }];
        for (name, resource) in [
            ("piano.ly", Resource::SKILL_PIANO),
            ("single-staff.ly", Resource::SKILL_SINGLE_STAFF),
            ("guitar-tab.ly", Resource::SKILL_GUITAR_TAB),
            ("jianpu.ly", Resource::SKILL_JIANPU),
            ("chinese-ensemble.ly", Resource::SKILL_CHINESE_ENSEMBLE),
        ] {
            files.push(FilePlan {
                path: root.join("references").join(name),
                bytes: self.resources.read(resource)?,
                kind: "skill-reference",
            });
        }
        Ok(files)
    }

    pub(crate) fn skill(&self) -> Result<String, AppError> {
        let command = launcher::guide_command(&self.home, &self.paths.launch_env);
        let language = if cfg!(windows) { "powershell" } else { "sh" };
        Ok(self.resources.read_text(Resource::SKILL)?.replace(
            "{{OSSIA_CLI_GUIDE}}",
            &format!("```{language}\n{command}\n```"),
        ))
    }

    pub(crate) fn icon(&self) -> Result<Vec<u8>, AppError> {
        self.resources.read(Resource::ICON)
    }

    pub(crate) fn read_resource(&self, resource: Resource) -> Result<Vec<u8>, AppError> {
        self.resources.read(resource)
    }

    pub(crate) fn mcp_command(&self) -> Vec<String> {
        vec![
            "mcp".into(),
            "--home".into(),
            path_text(&self.home),
            "--port".into(),
            self.port.to_string(),
        ]
    }

    pub(crate) fn launch_env(&self) -> BTreeMap<String, String> {
        self.paths
            .launch_env
            .iter()
            .map(|(key, value)| (key.clone(), normalize_path(value)))
            .collect()
    }
}

fn default_shared_root(home: &Path) -> Result<PathBuf, AppError> {
    absolute_path(
        &absolute_env("OSSIA_HOST_INTEGRATION_ROOT")
            .unwrap_or_else(|| home.join("integrations/hosts")),
        "shared integration root",
    )
}

#[cfg(test)]
#[path = "../tests/lib.rs"]
mod tests;
