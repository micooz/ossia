//! Download and verify homr's pinned ONNX models.
use ossia_backend::{AppError, ErrorCode, Result};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    sync::Arc,
    time::Duration,
};

type Cancel = tokio::sync::watch::Receiver<bool>;
type Progress = Arc<dyn Fn(u8) + Send + Sync>;

fn failure(error: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::StorageError, error.to_string())
}

fn check(cancelled: &Cancel) -> Result<()> {
    if *cancelled.borrow() {
        Err(failure("Download cancelled"))
    } else {
        Ok(())
    }
}

fn model_url(source: ossia_types::UpdateSource, model: &ossia_backend::homr::Model) -> String {
    crate::download_source::url(
        source,
        &ossia_backend::homr::archive_url(model),
        &ossia_backend::homr::archive_path(model),
    )
}

/// Prepare verified model files in a private staging directory.
pub(super) async fn prepare(
    stage: &Path,
    source: ossia_types::UpdateSource,
    mut cancelled: Cancel,
    progress: Progress,
) -> Result<()> {
    check(&cancelled)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(failure)?;
    let models = ossia_backend::homr::models();
    let total: u64 = models.iter().map(|model| model.archive_size).sum();
    let mut completed = 0u64;
    for model in models {
        let archive = stage.join(model.archive);
        let url = model_url(source, model);
        download(
            &client,
            &url,
            &archive,
            model.archive_size,
            model.archive_sha256,
            &mut cancelled,
            &|done| progress(((completed + done) * 95 / total) as u8),
        )
        .await?;
        let target = stage.join(model.file);
        let archive_path = archive.clone();
        let expected_name = model.file.to_owned();
        let expected_size = model.size;
        let extract_cancelled = cancelled.clone();
        tauri::async_runtime::spawn_blocking(move || {
            extract(
                &archive_path,
                &target,
                &expected_name,
                expected_size,
                &extract_cancelled,
            )
        })
        .await
        .map_err(failure)??;
        fs::remove_file(archive).map_err(failure)?;
        completed += model.archive_size;
    }
    check(&cancelled)?;
    let path = stage.to_owned();
    let verify_cancelled = cancelled.clone();
    tauri::async_runtime::spawn_blocking(move || {
        ossia_backend::homr::verify_directory(&path, &|| {
            if *verify_cancelled.borrow() {
                Err(std::io::Error::other("Download cancelled"))
            } else {
                Ok(())
            }
        })
    })
    .await
    .map_err(failure)?
    .map_err(failure)?;
    check(&cancelled)?;
    progress(100);
    Ok(())
}

fn extract(archive: &Path, target: &Path, name: &str, size: u64, cancelled: &Cancel) -> Result<()> {
    let mut zip = zip::ZipArchive::new(File::open(archive).map_err(failure)?).map_err(failure)?;
    if zip.len() != 1 {
        return Err(failure("Unexpected homr model archive contents"));
    }
    let mut entry = zip.by_index(0).map_err(failure)?;
    if entry.name().map_err(failure)?.as_ref() != name || entry.size() != size || !entry.is_file() {
        return Err(failure("Unexpected homr model archive contents"));
    }
    let mut output = File::create(target).map_err(failure)?;
    let mut total = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        check(cancelled)?;
        let count = entry.read(&mut buffer).map_err(failure)?;
        if count == 0 {
            break;
        }
        total += count as u64;
        if total > size {
            return Err(failure("Extracted homr model exceeds expected size"));
        }
        output.write_all(&buffer[..count]).map_err(failure)?;
    }
    if total != size {
        return Err(failure("Extracted homr model size mismatch"));
    }
    Ok(())
}

async fn download(
    client: &reqwest::Client,
    url: &str,
    path: &Path,
    expected_size: u64,
    expected_hash: &str,
    cancelled: &mut Cancel,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<()> {
    check(cancelled)?;
    let mut response = tokio::select! {
        response = client.get(url).send() => response.map_err(|e| failure(e.without_url()))?.error_for_status().map_err(|e| failure(e.without_url()))?,
        _ = cancelled.changed() => return Err(failure("Download cancelled")),
    };
    let mut output = File::create(path).map_err(failure)?;
    let mut hash = Sha256::new();
    let mut size = 0u64;
    loop {
        let chunk = tokio::select! {
            chunk = response.chunk() => chunk.map_err(|e| failure(e.without_url()))?,
            _ = cancelled.changed() => return Err(failure("Download cancelled")),
        };
        let Some(chunk) = chunk else { break };
        size += chunk.len() as u64;
        if size > expected_size {
            return Err(failure("Download exceeds expected size"));
        }
        hash.update(&chunk);
        output.write_all(&chunk).map_err(failure)?;
        progress(size);
    }
    let actual: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if size != expected_size || actual != expected_hash {
        return Err(failure("Download checksum mismatch"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/model_install/homr_provision.rs"]
mod tests;
