use crate::record::LegacyRecord;
use crate::*;
use ossia_types::{AgentConflict, AgentNotice, AgentState, InstallMethod};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub(crate) struct DetectedAgent {
    pub(crate) executable: PathBuf,
    pub(crate) command: PathBuf,
    pub(crate) command_args: Vec<String>,
    pub(crate) version: String,
    pub(crate) config_root: PathBuf,
    pub(crate) profile: &'static str,
    pub(crate) env: BTreeMap<String, String>,
}

pub(crate) struct AgentContext<'a> {
    pub(crate) integrator: &'a Integrator,
    pub(crate) detected: &'a DetectedAgent,
    pub(crate) files: transaction::FileTransaction,
}

impl<'a> AgentContext<'a> {
    pub(crate) fn new(integrator: &'a Integrator, detected: &'a DetectedAgent) -> Self {
        Self {
            integrator,
            detected,
            files: Default::default(),
        }
    }

    pub(crate) fn executable(&self) -> &Path {
        self.integrator.executable()
    }

    pub(crate) fn shared_root(&self) -> &Path {
        self.integrator.shared_root()
    }

    pub(crate) fn skill(&self) -> Result<String, AppError> {
        self.integrator.skill()
    }

    pub(crate) fn icon(&self) -> Result<Vec<u8>, AppError> {
        self.integrator.icon()
    }

    pub(crate) fn resource(&self, resource: Resource) -> Result<Vec<u8>, AppError> {
        self.integrator.read_resource(resource)
    }

    pub(crate) fn mcp_command(&self) -> Vec<String> {
        self.integrator.mcp_command()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AgentInspection {
    pub(crate) state: AgentState,
    pub(crate) installed: bool,
    pub(crate) enabled: bool,
    pub(crate) managed: bool,
    pub(crate) path: Option<String>,
    pub(crate) message: Option<AgentNotice>,
    pub(crate) conflicts: Vec<AgentConflict>,
}

pub(crate) trait AgentAdapter: Sync {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn icon(&self) -> &str;
    fn method(&self) -> InstallMethod;
    fn profile(&self) -> &'static str;
    fn visible_profile(&self) -> Option<&'static str> {
        None
    }
    fn reload_hint(&self) -> AgentNotice;
    fn detect(&self, paths: &HostPaths) -> Option<DetectedAgent>;
    fn detect_with_env(
        &self,
        paths: &HostPaths,
        _: &command::AgentEnvironment,
    ) -> Result<Option<DetectedAgent>, AppError> {
        Ok(self.detect(paths))
    }
    /// Attach per-client details for hosts sharing one installation.
    fn clients(&self) -> &[Client] {
        &[]
    }
    fn present(&self, agent: &mut AgentIntegration, _problem: Option<&str>) {
        present_hosts(agent, self.clients());
    }
    /// Whether a subsequent sync can connect a newly discovered client.
    fn includes_future_hosts(&self) -> bool {
        false
    }
    fn default_config_root(&self, _paths: &HostPaths) -> String {
        String::new()
    }
    fn config_path(&self, ctx: &AgentContext) -> PathBuf;
    fn status(
        &self,
        ctx: &AgentContext,
        record: Option<&ManagedRecord>,
    ) -> Result<AgentInspection, AppError>;
    /// Files created by plugin installers outside the host configuration.
    fn plugin_files(&self, _: &AgentContext) -> Result<Vec<FilePlan>, AppError> {
        Ok(Vec::new())
    }
    fn install(
        &self,
        ctx: &AgentContext,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Result<Vec<ManagedEntry>, AppError>;
    fn sync(
        &self,
        ctx: &AgentContext,
        record: &ManagedRecord,
    ) -> Result<Option<Vec<ManagedEntry>>, AppError>;
    fn remove(&self, ctx: &AgentContext, record: &ManagedRecord) -> Result<(), AppError>;
    fn remove_legacy(&self, ctx: &AgentContext, record: &LegacyRecord) -> Result<(), AppError>;
}

#[derive(Clone)]
pub(crate) struct Client {
    pub(crate) name: &'static str,
    pub(crate) executable: PathBuf,
    pub(crate) version: String,
}

pub(crate) fn present_hosts(agent: &mut AgentIntegration, hosts: &[Client]) {
    if let [host] = hosts {
        agent.name = host.name.into();
    }
    agent.hosts = hosts
        .iter()
        .map(|host| host.detail(agent, agent.config_path.clone(), agent.error.clone()))
        .collect();
    if !agent.hosts.is_empty() {
        agent.reload_hint = None;
    }
}

impl Client {
    pub fn detail(
        &self,
        agent: &AgentIntegration,
        config_path: String,
        error: Option<String>,
    ) -> AgentHost {
        AgentHost {
            name: self.name.into(),
            error,
            method: agent.method,
            state: agent.state,
            version: (!self.version.is_empty()).then(|| self.version.clone()),
            config_path,
            reload_hint: Some(AgentNotice::RestartSession {
                agent: self.name.into(),
            }),
            conflicts: agent.conflicts.clone(),
        }
    }
}
