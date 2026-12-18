//! Streaming asset downloads with checksum computation.

use super::{fetch, Error, Result};
use crate::transfer::{self, Asset};
use reqwest::{
    header::{HeaderMap, LOCATION},
    Response,
};
use std::{fs::File, io, path::Path};

pub async fn to_file(
    url: &str,
    token: Option<&str>,
    dest: &Path,
    asset: Asset<'_>,
    progress: impl FnMut(u64) + Send,
) -> Result<()> {
    asset
        .receive(
            |range| asset_response(url, token, range),
            File::create(dest)?,
            progress,
        )
        .await
        .inspect_err(|e| {
            if e.kind() == io::ErrorKind::InvalidData {
                ossia_backend::diagnostics::event(
                    "warn",
                    "update.failed",
                    serde_json::json!({"phase":"verify","errorCode":"checksum-mismatch"}),
                );
            }
        })?;
    Ok(())
}

pub async fn text(url: &str, token: Option<&str>) -> Result<String> {
    let task = transfer::DOWNLOADS.task();
    let _slot = task.acquire().await;
    let mut response = success(asset_response(url, token, None).await?).await?;
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| Error::other(format!("download: {error}")))?
    {
        let remaining = (1024 * 1024usize).saturating_sub(body.len());
        body.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
        if remaining <= chunk.len() {
            break;
        }
    }
    String::from_utf8(body).map_err(|error| Error::other(format!("download: {error}")))
}

async fn asset_response(
    url: &str,
    token: Option<&str>,
    range: Option<String>,
) -> io::Result<Response> {
    let other = |e: Error| io::Error::other(e.to_string());
    fetch::ensure_secure(url).map_err(other)?;
    let client = async_client(false).map_err(other)?;
    let mut request = client
        .get(url)
        .header(reqwest::header::ACCEPT, "application/octet-stream")
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(token) = token {
        if !fetch::token_destination(url).map_err(other)? {
            return Err(io::Error::other(
                "refusing to send a GitHub token outside https://api.github.com",
            ));
        }
        request = request.bearer_auth(token);
    }
    let response = transfer::ranged(request, range.as_deref())
        .send()
        .await
        .map_err(transfer::network)?;
    if !response.status().is_redirection() {
        return Ok(response);
    }
    let location = redirect_location(url, response.headers()).map_err(other)?;
    fetch::ensure_secure(&location).map_err(other)?;
    // A redirect receives the byte range but never the API credential.
    let request = async_client(true).map_err(other)?.get(location);
    transfer::ranged(request, range.as_deref())
        .send()
        .await
        .map_err(transfer::network)
}

fn async_client(redirect: bool) -> Result<reqwest::Client> {
    let policy = if redirect {
        reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5
                || fetch::ensure_secure(attempt.url().as_str()).is_err()
            {
                attempt.error("invalid update redirect")
            } else {
                attempt.follow()
            }
        })
    } else {
        reqwest::redirect::Policy::none()
    };
    transfer::client()
        .user_agent(concat!("ossia/", env!("CARGO_PKG_VERSION")))
        .redirect(policy)
        .build()
        .map_err(|error| Error::other(error.to_string()))
}

async fn success(mut response: Response) -> Result<Response> {
    let status = response.status().as_u16();
    if (200..300).contains(&status) {
        return Ok(response);
    }
    let headers = response.headers().clone();
    let mut body = Vec::new();
    while let Ok(Some(chunk)) = response.chunk().await {
        let remaining = 8192usize.saturating_sub(body.len());
        body.extend_from_slice(&chunk[..chunk.len().min(remaining)]);
        if remaining <= chunk.len() {
            break;
        }
    }
    Err(Error::other(format!(
        "download: {}",
        super::github::describe_failure(status, &headers, &String::from_utf8_lossy(&body))
    )))
}

fn redirect_location(url: &str, headers: &HeaderMap) -> Result<String> {
    let location = headers
        .get(LOCATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| Error::other("download redirect has no location"))?;
    reqwest::Url::parse(url)
        .and_then(|base| base.join(&location))
        .map(|url| url.to_string())
        .map_err(|error| Error::other(format!("download redirect: {error}")))
}
