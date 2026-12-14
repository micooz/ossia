use crate::{config, open_external, storage, Management};
use ossia_backend::{
    ipc, server, DocumentIdArgs, DocumentSummary, ListArgs, ManagementScorePage,
    ManagementScorePreview, ManagementScorePreviewArgs, PurgedDocument, Result,
    StorageCleanupReport, StorageStatus, TrashedDocumentSummary,
};
use serde::de::DeserializeOwned;
use serde_json::json;

async fn management_runtime_call<T: DeserializeOwned>(
    config: &server::Config,
    method: &str,
    params: serde_json::Value,
) -> Result<T> {
    let discovery = ipc::connect(&config.home).await?;
    let value = ipc::call(&discovery.endpoint, method, params).await?;
    serde_json::from_value(value).map_err(storage)
}

#[tauri::command]
pub(crate) async fn management_open_service(state: tauri::State<'_, Management>) -> Result<()> {
    let url: String =
        management_runtime_call(&config(&state)?, "management-service-url", json!({})).await?;
    tauri::async_runtime::spawn_blocking(move || open_external(&url))
        .await
        .map_err(storage)?
}

#[tauri::command]
pub(crate) async fn management_storage_status(
    state: tauri::State<'_, Management>,
) -> Result<StorageStatus> {
    management_runtime_call(&config(&state)?, "storage-status", json!({})).await
}

#[tauri::command]
pub(crate) async fn management_storage_cleanup(
    state: tauri::State<'_, Management>,
) -> Result<StorageCleanupReport> {
    management_runtime_call(&config(&state)?, "storage-cleanup", json!({})).await
}

#[tauri::command]
pub(crate) async fn management_scores(
    state: tauri::State<'_, Management>,
    args: ListArgs,
) -> Result<ManagementScorePage> {
    management_runtime_call(&config(&state)?, "management-scores", json!(args)).await
}

#[tauri::command]
pub(crate) async fn management_archived_scores(
    state: tauri::State<'_, Management>,
    args: ListArgs,
) -> Result<ManagementScorePage> {
    management_runtime_call(&config(&state)?, "management-archived-scores", json!(args)).await
}

#[tauri::command]
pub(crate) async fn management_score_preview(
    state: tauri::State<'_, Management>,
    args: ManagementScorePreviewArgs,
) -> Result<ManagementScorePreview> {
    management_runtime_call(&config(&state)?, "management-score-preview", json!(args)).await
}

#[tauri::command]
pub(crate) async fn management_archive_score(
    state: tauri::State<'_, Management>,
    args: DocumentIdArgs,
) -> Result<TrashedDocumentSummary> {
    management_runtime_call(&config(&state)?, "management-archive-score", json!(args)).await
}

#[tauri::command]
pub(crate) async fn management_restore_score(
    state: tauri::State<'_, Management>,
    args: DocumentIdArgs,
) -> Result<DocumentSummary> {
    management_runtime_call(&config(&state)?, "untrash", json!(args)).await
}

#[tauri::command]
pub(crate) async fn management_delete_score(
    state: tauri::State<'_, Management>,
    args: DocumentIdArgs,
) -> Result<PurgedDocument> {
    management_runtime_call(&config(&state)?, "purge", json!(args)).await
}

#[tauri::command]
pub(crate) async fn management_open_score(
    state: tauri::State<'_, Management>,
    args: DocumentIdArgs,
) -> Result<()> {
    let url: String =
        management_runtime_call(&config(&state)?, "management-score-url", json!(args)).await?;
    tauri::async_runtime::spawn_blocking(move || open_external(&url))
        .await
        .map_err(storage)?
}
