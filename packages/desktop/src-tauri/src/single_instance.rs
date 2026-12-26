use fs2::FileExt;
use interprocess::local_socket::{
    tokio::{prelude::*, Listener, Stream},
    GenericFilePath,
};
use ossia_backend::{ipc, AppError, ErrorCode, Result};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn error(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::RuntimeUnavailable, error.to_string())
}

// Keep the file alive for the entire lifetime of the management process.
pub struct Owner(File);

pub fn acquire(home: &Path) -> Result<Option<Owner>> {
    fs::create_dir_all(home).map_err(error)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(home.join("desktop.lock"))
        .map_err(error)?;
    match file.try_lock_exclusive() {
        Ok(()) => Ok(Some(Owner(file))),
        Err(e) if e.raw_os_error() == fs2::lock_contended_error().raw_os_error() => Ok(None),
        Err(e) => Err(error(e)),
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.0);
    }
}

fn endpoint(home: &Path) -> Result<PathBuf> {
    let mut path = ipc::endpoint(home)?.into_os_string();
    path.push(".desktop");
    Ok(path.into())
}

pub fn listen(home: &Path) -> Result<Listener> {
    let runtime = tauri::async_runtime::handle();
    let _guard = runtime.inner().enter();
    ipc::listen(&endpoint(home)?)
}

pub async fn activate(home: &Path, timeout: Duration, url: Option<&str>) -> Result<()> {
    let path = endpoint(home)?;
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let name = path
            .as_path()
            .to_fs_name::<GenericFilePath>()
            .map_err(error)?;
        match tokio::time::timeout_at(deadline, Stream::connect(name)).await {
            Ok(Ok(mut stream)) => {
                return tokio::time::timeout_at(deadline, async {
                    if let Some(url) = url {
                        stream.write_all(b"open\n").await.map_err(error)?;
                        stream.write_u32(url.len() as u32).await.map_err(error)?;
                        stream.write_all(url.as_bytes()).await.map_err(error)?;
                    } else {
                        stream.write_all(b"show\n").await.map_err(error)?;
                    }
                    let mut response = [0; 2];
                    stream.read_exact(&mut response).await.map_err(error)?;
                    if &response != b"ok" {
                        return Err(error("Ossia could not show the management window"));
                    }
                    Ok(())
                })
                .await
                .map_err(|_| error("Ossia management window did not respond"))?;
            }
            Ok(Err(_)) if tokio::time::Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            _ => return Err(error("Ossia management window did not become ready")),
        }
    }
}

async fn handle(
    stream: &mut Stream,
    show: impl FnOnce(Option<String>) -> Result<()>,
) -> Result<()> {
    let url = tokio::time::timeout(Duration::from_secs(5), async {
        let mut request = [0; 5];
        stream.read_exact(&mut request).await.map_err(error)?;
        match &request {
            b"show\n" => Ok(None),
            b"open\n" => {
                let size = stream.read_u32().await.map_err(error)? as usize;
                if size == 0 || size > 64 * 1024 {
                    return Err(error("invalid desktop activation length"));
                }
                let mut bytes = vec![0; size];
                stream.read_exact(&mut bytes).await.map_err(error)?;
                Ok(Some(String::from_utf8(bytes).map_err(error)?))
            }
            _ => Err(error("invalid desktop activation request")),
        }
    })
    .await
    .map_err(|_| error("desktop activation request timed out"))??;
    show(url)?;
    stream.write_all(b"ok").await.map_err(error)
}

pub fn serve(listener: Listener, app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let mut stream = match listener.accept().await {
                Ok(stream) => stream,
                Err(error) => {
                    eprintln!("ossia: desktop activation listener failed: {error}");
                    break;
                }
            };
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = handle(&mut stream, |url| match url {
                    Some(url) => {
                        crate::website::open(&app, &url);
                        Ok(())
                    }
                    None => crate::window::show(&app),
                })
                .await
                {
                    eprintln!("ossia: desktop activation failed: {error}");
                }
            });
        }
    });
}

#[cfg(test)]
#[path = "../tests/single_instance.rs"]
mod tests;
