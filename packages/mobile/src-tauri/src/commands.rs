use crate::error::Error;
use crate::library::{Entry, Library, MarkEdit, MarkView, Offline, Opened, Refresh};
use ossia_types::ContentHash;
use tauri::{AppHandle, Builder, Manager, Wry, async_runtime::spawn_blocking, ipc::Channel};

use crate::library::RemovalPlan;
use crate::source::pairing::{LibraryInfo, Pairing, RemotePage};
use uuid::Uuid;

#[tauri::command]
async fn list_libraries(app: AppHandle) -> Result<Vec<LibraryInfo>, Error> {
    spawn_blocking(move || app.state::<Library>().libraries())
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn probe_library(app: AppHandle, url: String) -> Result<LibraryInfo, Error> {
    spawn_blocking(move || app.state::<Library>().probe(&url))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn request_pairing(
    app: AppHandle,
    url: String,
    library_id: Uuid,
    name: String,
) -> Result<Pairing, Error> {
    spawn_blocking(move || app.state::<Library>().pair(&url, library_id, name))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn poll_pairing(app: AppHandle, id: Uuid) -> Result<Option<LibraryInfo>, Error> {
    spawn_blocking(move || app.state::<Library>().poll(id))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn cancel_pairing(app: AppHandle, id: Uuid) -> Result<(), Error> {
    spawn_blocking(move || app.state::<Library>().cancel(id))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn list_remote(app: AppHandle, library_id: Uuid, offset: usize) -> Result<RemotePage, Error> {
    spawn_blocking(move || app.state::<Library>().remote(library_id, offset))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn import_score(
    app: AppHandle,
    url: String,
    library_id: Option<Uuid>,
) -> Result<Entry, Error> {
    spawn_blocking(move || app.state::<Library>().import_score(&url, library_id))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn sync_score(
    app: AppHandle,
    id: ContentHash,
    progress: Channel<(usize, usize)>,
) -> Result<(), Error> {
    spawn_blocking(move || {
        app.state::<Library>().sync_score(id, |done, total| {
            let _ = progress.send((done, total));
        })
    })
    .await
    .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn storage_bytes(app: AppHandle) -> Result<u64, Error> {
    spawn_blocking(move || app.state::<Library>().storage_bytes())
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn removal_plan(app: AppHandle, ids: Vec<ContentHash>) -> Result<RemovalPlan, Error> {
    spawn_blocking(move || app.state::<Library>().removal_plan(&ids))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn remove_scores(
    app: AppHandle,
    ids: Vec<ContentHash>,
    token: ContentHash,
) -> Result<(), Error> {
    spawn_blocking(move || app.state::<Library>().remove_scores(&ids, &token))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn save_marks(app: AppHandle, key: ContentHash, edit: MarkEdit) -> Result<MarkView, Error> {
    spawn_blocking(move || app.state::<Library>().save_marks(key, edit))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn sync_marks(app: AppHandle, key: ContentHash) -> Result<MarkView, Error> {
    spawn_blocking(move || app.state::<Library>().sync_marks(key))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn clean_storage(app: AppHandle, target: Option<(ContentHash, u64)>) -> Result<u64, Error> {
    spawn_blocking(move || app.state::<Library>().clean(target))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn close_score(app: AppHandle, edition: uuid::Uuid) -> Result<(), Error> {
    spawn_blocking(move || app.state::<Library>().close(edition))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn first_page(app: AppHandle, id: ContentHash, saved_at: u64) -> Result<String, Error> {
    spawn_blocking(move || app.state::<Library>().first_page(&id, saved_at))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn list_scores(app: AppHandle) -> Result<Vec<Entry>, Error> {
    spawn_blocking(move || app.state::<Library>().list())
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn open_link(app: AppHandle, url: String) -> Result<Opened, Error> {
    spawn_blocking(move || app.state::<Library>().open_link(&url))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn open_saved(app: AppHandle, id: ContentHash) -> Result<Opened, Error> {
    spawn_blocking(move || app.state::<Library>().open_saved(id))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn refresh_score(app: AppHandle, id: ContentHash) -> Result<Refresh, Error> {
    spawn_blocking(move || app.state::<Library>().refresh(id))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn reopen_score(app: AppHandle, id: ContentHash) -> Result<Opened, Error> {
    spawn_blocking(move || app.state::<Library>().reopen(id))
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn prepare_score(
    app: AppHandle,
    edition: uuid::Uuid,
    progress: Channel<(usize, usize)>,
) -> Result<Offline, Error> {
    spawn_blocking(move || {
        app.state::<Library>().prepare(edition, |done, total| {
            // Closing the reader must not discard verified downloads.
            let _ = progress.send((done, total));
        })
    })
    .await
    .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn save_sound(
    app: AppHandle,
    edition: uuid::Uuid,
    change: crate::library::SoundChange,
    progress: Channel<(usize, usize)>,
) -> Result<ossia_types::ScoreSettings, Error> {
    spawn_blocking(move || {
        app.state::<Library>()
            .save_sound(edition, change, |done, total| {
                let _ = progress.send((done, total));
            })
    })
    .await
    .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn verify_scores(app: AppHandle) -> Result<Vec<Entry>, Error> {
    spawn_blocking(move || app.state::<Library>().verify())
        .await
        .map_err(|_| Error::Storage)?
}

#[tauri::command]
async fn quantize_page(png: String, quality: u8) -> Result<String, Error> {
    spawn_blocking(move || crate::png_export::quantize(&png, quality))
        .await
        .map_err(|_| Error::Invalid)?
}

/// Bind native commands and the reader protocol to the same application library.
pub fn register(builder: Builder<Wry>) -> Builder<Wry> {
    crate::protocol::register(builder)
        .setup(|app| {
            app.manage(Library::new(app.path().app_data_dir()?.join("scores-v1")));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_libraries,
            probe_library,
            request_pairing,
            poll_pairing,
            cancel_pairing,
            list_remote,
            import_score,
            sync_score,
            storage_bytes,
            removal_plan,
            remove_scores,
            save_marks,
            sync_marks,
            clean_storage,
            close_score,
            quantize_page,
            first_page,
            list_scores,
            open_link,
            open_saved,
            refresh_score,
            reopen_score,
            prepare_score,
            save_sound,
            verify_scores
        ])
}
