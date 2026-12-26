use crate::{config, open_external, storage, Management};
use ossia_backend::{
    ipc, server, DocumentIdArgs, DocumentSummary, ListArgs, ManagementScorePage,
    ManagementScorePreview, ManagementScorePreviewArgs, PurgedDocument, Result,
    StorageCleanupReport, StorageStatus, TrashedDocumentSummary, UpdateMetadataArgs,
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

/// WebViews keep their restrictive connect-src policy. Read only a bounded
/// block from the fixed transfer route on a numeric LAN address.
#[tauri::command]
pub(crate) async fn management_read_score_chunk(
    state: tauri::State<'_, Management>,
    args: ossia_backend::ScoreClaim,
) -> Result<Option<ossia_backend::ScoreChunk>> {
    use ossia_backend::{AppError, ErrorCode};
    use std::net::Ipv4Addr;
    let config = config(&state)?;
    if !ossia_backend::preferences::load(&config.home)?.allow_lan_score_copy {
        return Err(AppError::new(ErrorCode::Forbidden, "score-copy-disabled"));
    }
    let runtime = ipc::connect(&config.home).await?.runtime;
    if runtime.instance_id != args.target.to_string() || args.target == args.offer.source {
        return Err(AppError::invalid("score-copy-expired"));
    }
    let invalid = || AppError::invalid("score-copy-address");
    let origin = &args.offer.origin;
    let (host, port) = origin
        .strip_prefix("http://")
        .and_then(|s| s.split_once(':'))
        .ok_or_else(invalid)?;
    let host: Ipv4Addr = host.parse().map_err(|_| invalid())?;
    let port: u16 = port.parse().map_err(|_| invalid())?;
    if port == 0 || !(host.is_private() || host.is_link_local()) {
        return Err(invalid());
    }
    let mut response = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(storage)?
        .post(format!(
            "http://{host}:{port}/api/v1/library/score-copy/read"
        ))
        .header("Origin", runtime.web_base_url)
        .header("Content-Type", "application/json")
        .body(serde_json::to_vec(&args).map_err(storage)?)
        .send()
        .await
        .map_err(storage)?;
    if response.status() == reqwest::StatusCode::FORBIDDEN {
        return Err(AppError::new(ErrorCode::Forbidden, "score-copy-disabled"));
    }
    if !response.status().is_success() {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    while let Some(part) = response.chunk().await.map_err(storage)? {
        if bytes.len() + part.len() > 1024 * 1024 {
            return Err(invalid());
        }
        bytes.extend_from_slice(&part);
    }
    serde_json::from_slice(&bytes).map_err(storage)
}
