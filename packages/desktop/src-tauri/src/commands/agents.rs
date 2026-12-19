use crate::{config, storage, Management};
use ossia_backend::{
    cli::integrator, server, AgentManualIntegration, AgentsChange, AgentsMutation, AgentsSnapshot,
    Result, SkillsChange, SkillsSnapshot,
};
use tauri::Emitter;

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
    ossia_backend::cli::manual_integration(&config(&state)?)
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
