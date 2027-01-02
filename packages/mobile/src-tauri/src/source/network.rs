//! A LAN address may have a different owner on the next connection. Probe it
//! without a document ID, then pin each request and check the server's reply.
use super::{Error, Link, Target};
use reqwest::{StatusCode, blocking::Client, redirect::Policy};
use serde::Deserialize;
use std::{
    io::Read,
    time::{Duration, Instant},
};
use uuid::Uuid;

pub(super) const LIBRARY_HEADER: &str = "x-ossia-library-id";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    library_id: Uuid,
}

#[derive(Clone, Copy)]
pub(super) enum Scope {
    Identity,
    Desktop(Uuid),
    Version(Uuid),
    Website,
}

impl Link {
    /// Resolve a scanned address or check the previous library before a retry.
    /// An unsuccessful probe also invalidates an earlier resolution.
    pub(crate) fn resolve(&mut self, expected: Option<Uuid>) -> Result<(), Error> {
        let Target::Desktop(address, _, id) = &mut self.0 else {
            return if expected.is_some() {
                Err(Error::SourceChanged)
            } else {
                Ok(())
            };
        };
        *id = None;
        let url = format!("http://{address}/api/v1/library/identity");
        let bytes = get(
            &client()?,
            Scope::Identity,
            url,
            16384,
            Instant::now() + Duration::from_secs(5),
        )?;
        let Identity { library_id } = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        if library_id.is_nil() {
            return Err(Error::Corrupt);
        }
        if expected.is_some_and(|expected| expected != library_id) {
            return Err(Error::SourceChanged);
        }
        *id = Some(library_id);
        Ok(())
    }

    /// Share the connection pool, identity guard and time budget of one download.
    pub(crate) fn requests(
        &self,
        budget: Duration,
    ) -> Result<impl Fn(String, u64) -> Result<Vec<u8>, Error> + Sync, Error> {
        let scope = match self.0 {
            Target::Desktop(_, _, id) => Scope::Desktop(id.ok_or(Error::SourceChanged)?),
            Target::Website(_) => Scope::Website,
        };
        let session = match self.0 {
            Target::Website(_) => super::pairing::Session::website()?,
            Target::Desktop(address, _, Some(id)) => {
                super::pairing::Session::authorized(address, id)?
            }
            _ => return Err(Error::SourceChanged),
        };
        let deadline = Instant::now() + budget;
        Ok(move |url: String, limit| {
            send(
                session.request(reqwest::Method::GET, &url)?,
                scope,
                limit,
                deadline,
            )
        })
    }
}

pub(super) fn client() -> Result<Client, Error> {
    Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|_| Error::Unsupported)
}

pub(super) fn get(
    client: &Client,
    scope: Scope,
    url: String,
    limit: u64,
    deadline: Instant,
) -> Result<Vec<u8>, Error> {
    send(client.get(url), scope, limit, deadline)
}

impl Link {
    /// A saved version has no upload path. Older servers and unsaved drafts
    /// may have no matching history; never substitute the current workspace.
    pub(crate) fn version_marks(
        &self,
        key: &ossia_types::ContentHash,
        version: ossia_types::VersionId,
        device: Uuid,
    ) -> Result<Option<ossia_types::MarkSnapshot>, Error> {
        let Target::Desktop(address, document, Some(library)) = self.0 else {
            return Err(Error::Unverified);
        };
        let url =
            format!("http://{address}/api/v1/documents/{document}/marks/{key}/{device}/{version}");
        let session = super::pairing::Session::authorized(address, library)?;
        let bytes = match send(
            session.request(reqwest::Method::GET, &url)?,
            Scope::Version(library),
            34 * super::MIB,
            Instant::now() + Duration::from_secs(20),
        ) {
            Err(Error::Incompatible | Error::VersionChanged) => return Ok(None),
            other => other?,
        };
        let snapshot: ossia_types::MarkSnapshot =
            serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        if &snapshot.render_key != key || snapshot.head_version_id != Some(version) {
            return Err(Error::VersionChanged);
        }
        Ok(Some(snapshot))
    }

    /// Writes never follow redirects or use a user-supplied resource path.
    pub(crate) fn marks(
        &self,
        key: &ossia_types::ContentHash,
        device: Uuid,
        change: Option<&ossia_types::MarkWrite>,
    ) -> Result<ossia_types::MarkSnapshot, Error> {
        let Target::Desktop(address, document, Some(library)) = self.0 else {
            return Err(Error::Unverified);
        };
        let url = format!("http://{address}/api/v1/documents/{document}/marks/{key}/{device}");
        let session = super::pairing::Session::authorized(address, library)?;
        let request = match change {
            Some(body) => session
                .request(reqwest::Method::PUT, &url)?
                .header("content-type", "application/json")
                .body(serde_json::to_vec(body).map_err(|_| Error::Corrupt)?),
            None => session.request(reqwest::Method::GET, &url)?,
        };
        let bytes = send(
            request,
            Scope::Desktop(library),
            34 * super::MIB,
            Instant::now() + Duration::from_secs(20),
        )?;
        let snapshot: ossia_types::MarkSnapshot =
            serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        if &snapshot.render_key != key {
            return Err(Error::VersionChanged);
        }
        Ok(snapshot)
    }
}

pub(super) fn send(
    request: reqwest::blocking::RequestBuilder,
    scope: Scope,
    limit: u64,
    deadline: Instant,
) -> Result<Vec<u8>, Error> {
    let remaining = deadline
        .checked_duration_since(Instant::now())
        .ok_or(Error::Unavailable)?;
    let mut request = request.timeout(remaining.min(Duration::from_secs(20)));
    if let Scope::Desktop(library) | Scope::Version(library) = scope {
        request = request.header(LIBRARY_HEADER, library.to_string());
    }
    let mut response = request.send().map_err(|e| {
        if e.is_connect() || e.is_timeout() {
            Error::Unavailable
        } else {
            Error::Corrupt
        }
    })?;
    match (scope, response.status()) {
        (Scope::Desktop(id) | Scope::Version(id), StatusCode::UNAUTHORIZED) => {
            super::pairing::revoke(id)?;
            return Err(Error::Unauthorized);
        }
        (_, StatusCode::FORBIDDEN) => return Err(Error::Denied),
        (Scope::Identity, StatusCode::NOT_FOUND) => return Err(Error::Incompatible),
        (Scope::Version(_), StatusCode::NOT_FOUND)
        | (Scope::Desktop(_) | Scope::Version(_), StatusCode::CONFLICT)
        | (Scope::Desktop(_), StatusCode::BAD_REQUEST | StatusCode::PAYLOAD_TOO_LARGE)
        | (_, StatusCode::OK | StatusCode::ACCEPTED) => {}
        _ => return Err(Error::Corrupt),
    }
    if let Scope::Desktop(library) | Scope::Version(library) = scope {
        let mut values = response.headers().get_all(LIBRARY_HEADER).iter();
        if !values
            .next()
            .is_some_and(|value| value == library.to_string().as_str())
            || values.next().is_some()
        {
            return Err(Error::SourceChanged);
        }
    }
    match response.status() {
        StatusCode::NOT_FOUND => return Err(Error::Incompatible),
        StatusCode::CONFLICT => return Err(Error::VersionChanged),
        _ => {}
    }
    // Only an explicit rejection from the pinned library is conclusive.
    // A missing reply or malformed success might follow a committed write.
    if !response.status().is_success() {
        return Err(Error::Rejected);
    }
    if response.content_length().is_some_and(|len| len > limit) {
        return Err(Error::Corrupt);
    }
    let mut data = Vec::new();
    let mut buf = [0; 32 * 1024];
    loop {
        if Instant::now() >= deadline {
            return Err(Error::Interrupted);
        }
        let n = response.read(&mut buf).map_err(|_| Error::Interrupted)?;
        if n == 0 {
            return Ok(data);
        }
        if (data.len() + n) as u64 > limit {
            return Err(Error::Corrupt);
        }
        data.extend_from_slice(&buf[..n]);
    }
}

#[cfg(test)]
#[path = "../../tests/source/network.rs"]
mod tests;
