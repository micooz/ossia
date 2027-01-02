use crate::{Management, config, open_external, storage};
use ossia_backend::{
    DocumentIdArgs, DocumentSummary, ListArgs, ManagementScorePage, ManagementScorePreview,
    ManagementScorePreviewArgs, PurgedDocument, Result, StorageCleanupReport, StorageStatus,
    TrashedDocumentSummary, UpdateMetadataArgs, ipc, server,
};
use serde::de::DeserializeOwned;
use serde_json::json;

/// Drain the pending selection after the management page has subscribed to notifications.
#[tauri::command]
pub(crate) fn management_take_website_score(
    state: tauri::State<'_, crate::website::Bridge>,
) -> Option<ossia_types::DocumentId> {
    state.take_selection()
}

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
pub(crate) async fn management_lan(
    state: tauri::State<'_, Management>,
    change: Option<serde_json::Value>,
) -> Result<serde_json::Value> {
    // Approval belongs to the native dialog. The WebView only manages
    // existing devices and the display name of this library.
    if let Some(change) = &change
        && !matches!(change["action"].as_str(), Some("rename" | "revoke"))
    {
        return Err(ossia_backend::AppError::invalid("invalid device action"));
    }
    let read = change.is_none();
    match management_runtime_call::<serde_json::Value>(
        &config(&state)?,
        "management-lan",
        json!(change),
    )
    .await
    {
        Err(e) if read && e.code == ossia_backend::ErrorCode::RuntimeUnavailable => {
            Ok(json!({"name":"","enabled":false,"devices":[]}))
        }
        result => result.map(|mut snapshot| {
            if let Some(fields) = snapshot.as_object_mut() {
                fields.remove("pending");
                fields.remove("copies");
            }
            snapshot
        }),
    }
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
pub(crate) async fn management_rename_score(
    state: tauri::State<'_, Management>,
    args: UpdateMetadataArgs,
) -> Result<DocumentSummary> {
    management_runtime_call(&config(&state)?, "update_metadata", json!(args)).await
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

#[tauri::command]
pub(crate) async fn management_score_copy(
    state: tauri::State<'_, Management>,
    args: ossia_backend::ScoreCopyRequest,
) -> Result<ossia_backend::ScoreCopyResult> {
    management_runtime_call(&config(&state)?, "management-score-copy", json!(args)).await
}
