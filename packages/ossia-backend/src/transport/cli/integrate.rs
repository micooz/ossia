use super::resource_override_args;
use crate::{path_text, server, storage, value, AgentManualIntegration, AgentsChange, Result};
use clap::Subcommand;
use serde_json::Value;

/// Inspect, export or modify the current Ossia instance’s Agent connections.
#[derive(Subcommand)]
pub enum IntegrateAction {
    Detect,
    Status,
    /// Export the MCP launch settings and materialize the complete Ossia Skill.
    Manual,
    /// Connect a detected Agent or inspect the scope of that change.
    Install {
        agent: String,
        /// Report shared hosts, conflicts and legacy cleanup without installing.
        #[arg(long)]
        dry_run: bool,
    },
    Remove {
        agent: String,
    },
    Sync,
}

/// Use the same resource paths for native connections from the desktop and CLI.
pub fn integrator(config: &server::Config) -> Result<ossia_integrations::Integrator> {
    let executable = std::env::current_exe().map_err(storage)?;
    let mut paths = ossia_integrations::HostPaths::detected();
    paths
        .launch_env
        .insert("OSSIA_DOCS_ROOT".into(), path_text(&config.docs_root));
    paths
        .launch_env
        .insert("OSSIA_ENGINE_ROOT".into(), path_text(&config.engine_root));
    if let Some(static_dir) = &config.static_dir {
        paths
            .launch_env
            .insert("OSSIA_STATIC_DIR".into(), path_text(static_dir));
    }
    ossia_integrations::Integrator::with_paths(&config.home, executable, paths, config.port)
}

/// Materialize a runtime Skill and express resource overrides as MCP arguments.
pub fn manual_integration(config: &server::Config) -> Result<AgentManualIntegration> {
    let host = integrator(config)?;
    ossia_integrations::launcher::publish(&config.home, host.executable())?;
    let mut manual = host.manual_integration()?;
    manual
        .args
        .extend(resource_override_args(config, host.executable())?);
    manual.env.clear();
    Ok(manual)
}

pub(super) fn run(config: &server::Config, action: IntegrateAction) -> Result<Value> {
    match action {
        IntegrateAction::Detect | IntegrateAction::Status => value(integrator(config)?.agents()?),
        IntegrateAction::Manual => value(manual_integration(config)?),
        IntegrateAction::Install {
            agent,
            dry_run: true,
        } => value(integrator(config)?.preview_install(&agent)?),
        IntegrateAction::Install {
            agent,
            dry_run: false,
        } => {
            let host = integrator(config)?;
            ossia_integrations::launcher::publish(&config.home, host.executable())?;
            value(host.set_agents(AgentsChange {
                agent_ids: vec![agent],
                enabled: true,
                overwrite: false,
            })?)
        }
        IntegrateAction::Remove { agent } => {
            value(integrator(config)?.set_agents(AgentsChange {
                agent_ids: vec![agent],
                enabled: false,
                overwrite: false,
            })?)
        }
        IntegrateAction::Sync => {
            let host = integrator(config)?;
            ossia_integrations::launcher::publish(&config.home, host.executable())?;
            value(host.sync_managed()?)
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/transport/cli/integrate.rs"]
mod tests;
