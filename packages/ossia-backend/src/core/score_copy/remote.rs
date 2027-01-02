//! One transfer, one explicitly pinned HTTPS peer. Never consult DNS,
//! proxy settings, desktop pairing credentials, or a browser cookie jar.
use super::*;
use reqwest::{Certificate, Client, StatusCode, redirect::Policy};
use std::net::SocketAddrV4;

const MAX_RESPONSE: usize = BLOCK.div_ceil(3) * 4 + 1024;

pub(super) struct Remote {
    client: Client,
    address: SocketAddrV4,
    started: Instant,
    acknowledged: AtomicBool,
}

fn address(origin: &str) -> Result<SocketAddrV4> {
    let raw = origin.strip_suffix('/').unwrap_or(origin);
    raw.strip_prefix("https://")
        .and_then(|host| host.parse::<SocketAddrV4>().ok())
        .filter(|addr| addr.ip().is_private() && addr.port() != 0)
        .ok_or_else(|| invalid("score-copy-address"))
}

fn unavailable(_: reqwest::Error) -> AppError {
    AppError::new(ErrorCode::RuntimeUnavailable, "score-copy-unavailable")
}

fn incompatible() -> AppError {
    AppError::new(ErrorCode::RuntimeIncompatible, "score-copy-incompatible")
}

impl Remote {
    pub(super) fn new(origin: &str, pem: &str) -> Result<Self> {
        let address = address(origin)?;
        if pem.len() > 16 * 1024 || pem.matches("-----BEGIN CERTIFICATE-----").count() != 1 {
            return Err(incompatible());
        }
        let cert = Certificate::from_pem(pem.as_bytes()).map_err(|_| incompatible())?;
        let client = Client::builder()
            .https_only(true)
            .no_proxy()
            .redirect(Policy::none())
            .tls_certs_only([cert])
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| incompatible())?;
        Ok(Self {
            client,
            address,
            started: Instant::now(),
            acknowledged: AtomicBool::new(false),
        })
    }

    fn post(&self, operation: &str, claim: &ScoreClaim) -> reqwest::RequestBuilder {
        self.client
            .post(format!(
                "https://{}/api/v1/library/copy-once/{operation}",
                self.address
            ))
            .json(claim)
    }

    pub(super) async fn cancel(&self, claim: &ScoreClaim) {
        let _ = self
            .post("cancel", claim)
            .timeout(Duration::from_secs(3))
            .send()
            .await;
    }

    pub(super) async fn read(&self, claim: &ScoreClaim) -> Result<Option<ScoreChunk>> {
        let mut response = self.post("read", claim).send().await.map_err(unavailable)?;
        match response.status() {
            StatusCode::OK => self.acknowledged.store(true, Ordering::Relaxed),
            // A drop can reach the receiver before the source browser has
            // finished preparing its offer. Once even a null was returned,
            // a missing offer is final. Poll on the regular Waiting cadence.
            StatusCode::GONE
                if claim.offset == 0
                    && !self.acknowledged.load(Ordering::Relaxed)
                    && self.started.elapsed() < Duration::from_millis(1500) =>
            {
                return Ok(None);
            }
            StatusCode::FORBIDDEN => {
                return Err(AppError::new(ErrorCode::Forbidden, "score-copy-denied"));
            }
            StatusCode::GONE => return Err(expired()),
            _ => return Err(incompatible()),
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(unavailable)? {
            if chunk.len() > MAX_RESPONSE - body.len() {
                return Err(invalid("invalid score copy size"));
            }
            body.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&body).map_err(|_| incompatible())
    }
}

#[cfg(test)]
#[path = "../../../tests/core/score_copy/remote.rs"]
mod tests;
