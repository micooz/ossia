use crate::{config, storage, Management};
use ossia_backend::{
    path_text, server, AgentManualIntegration, AgentsChange, AgentsMutation, AgentsSnapshot,
    Result, SkillsChange, SkillsSnapshot,
};
use tauri::Emitter;

fn integrator(config: &server::Config) -> Result<ossia_integrations::Integrator> {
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

pub(crate) fn sync_managed(handle: tauri::AppHandle, config: Result<server::Config>) {
    std::thread::spawn(move || {
        if let Ok(config) = config {
            if let Ok(integrator) = integrator(&config) {
                let _ = integrator.sync_managed();
            }
        }
        let _ = handle.emit("agents-updated", ());
    });
}

#[tauri::command]
pub(crate) async fn management_agents_state(
    state: tauri::State<'_, Management>,
) -> Result<AgentsSnapshot> {
    integrator(&config(&state)?)?.agents()
}

#[tauri::command]
pub(crate) async fn management_agent_manual_integration(
    state: tauri::State<'_, Management>,
) -> Result<AgentManualIntegration> {
    let config = config(&state)?;
    let executable = std::env::current_exe().map_err(storage)?;
    let mut integration = integrator(&config)?.manual_integration()?;
    integration
        .args
        .extend(ossia_backend::cli::resource_override_args(
            &config,
            &executable,
        )?);
    integration.env.clear();
    Ok(integration)
}

#[tauri::command]
pub(crate) async fn management_agents_change(
    state: tauri::State<'_, Management>,
    change: AgentsChange,
) -> Result<AgentsMutation> {
    integrator(&config(&state)?)?.set_agents(change)
}

#[tauri::command]
pub(crate) async fn management_agents_forget(
    state: tauri::State<'_, Management>,
    agent_id: String,
) -> Result<AgentsSnapshot> {
    integrator(&config(&state)?)?.forget_agent(&agent_id)
}

#[tauri::command]
pub(crate) async fn management_skills_state(
    state: tauri::State<'_, Management>,
) -> Result<SkillsSnapshot> {
    let home = config(&state)?.home;
    tauri::async_runtime::spawn_blocking(move || ossia_backend::skills::state(&home))
        .await
        .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_skills_change(
    state: tauri::State<'_, Management>,
    change: SkillsChange,
) -> Result<SkillsSnapshot> {
    let home = config(&state)?.home;
    tauri::async_runtime::spawn_blocking(move || ossia_backend::skills::change(&home, change))
        .await
        .map_err(storage)?
}
