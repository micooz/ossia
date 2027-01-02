use crate::error::Error;
use crate::library::{Entry, Library, MarkEdit, MarkView, Offline, Opened, Refresh};
use ossia_types::ContentHash;
use tauri::{AppHandle, Builder, Manager, Wry, async_runtime::spawn_blocking, ipc::Channel};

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

/// Bind native commands and the reader protocol to the same application library.
pub fn register(builder: Builder<Wry>) -> Builder<Wry> {
    crate::protocol::register(builder)
        .setup(|app| {
            app.manage(Library::new(app.path().app_data_dir()?.join("scores-v1")));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            save_marks,
            sync_marks,
            clean_storage,
            close_score,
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
