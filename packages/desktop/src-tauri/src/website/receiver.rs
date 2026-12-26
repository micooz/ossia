//! A fixed loopback port independent of the library's configurable HTTP service.
//! Only a short-lived OS activation can authorize a matching website request.
use super::{storage, valid_score, AppError, Package, Result, Url, MAX_BYTES};
use axum::{
    body::to_bytes,
    extract::{Path, Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use ossia_types::ContentHash;
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::oneshot;
use uuid::Uuid;

const ADDRESS: &str = "127.0.0.1:3213";
const LIFETIME: Duration = Duration::from_secs(120);

pub(super) struct Link {
    pub slug: String,
    revision: String,
    session: String,
    version: u32,
}

impl Link {
    pub fn parse(url: Url) -> Result<Self> {
        let invalid = || AppError::invalid("invalid website score link");
        if url.scheme() != "ossia"
            || url.host_str() != Some("import")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
            || url.fragment().is_some()
        {
            return Err(invalid());
        }
        let slug = url
            .path()
            .strip_prefix('/')
            .ok_or_else(invalid)?
            .to_string();
        let mut revision = None;
        let mut session = None;
        let mut version = None;
        for (name, value) in url.query_pairs() {
            match name.as_ref() {
                "revision" if revision.is_none() => revision = Some(value.into_owned()),
                "session" if session.is_none() => session = Some(value.into_owned()),
                "v" if version.is_none() => version = Some(value.parse().map_err(|_| invalid())?),
                _ => return Err(invalid()),
            }
        }
        let revision = revision.ok_or_else(invalid)?;
        let session = session.ok_or_else(invalid)?;
        let id = Uuid::parse_str(&session).map_err(|_| invalid())?;
        if !valid_score(&slug, &revision) || id.get_version_num() != 4 || id.to_string() != session
        {
            return Err(invalid());
        }
        Ok(Self {
            slug,
            revision,
            session,
            version: version.ok_or_else(invalid)?,
        })
    }

    fn digest(&self) -> String {
        ContentHash::of(self.session.as_bytes()).to_string()
    }
}

pub(super) enum Action {
    Reveal,
    Import(Package, oneshot::Sender<bool>),
}

struct Session {
    link: Link,
    started: Instant,
    existing: bool,
    ready: bool,
    sender: oneshot::Sender<Action>,
}

#[derive(Default)]
struct Pending {
    sessions: HashMap<String, Session>,
    listening: bool,
}

type Shared = Arc<Mutex<Pending>>;

#[derive(Default)]
pub(super) struct Receiver(Shared);

impl Receiver {
    pub async fn receive(&self, link: Link, existing: bool) -> Result<Option<Action>> {
        let (sender, receiver) = oneshot::channel();
        {
            let mut pending = self.0.lock().unwrap();
            let key = link.digest();
            if pending.sessions.contains_key(&key) {
                return Ok(None);
            }
            if pending.sessions.len() >= 16 {
                return Err(AppError::invalid("too many pending imports"));
            }
            if !pending.listening {
                let socket = std::net::TcpListener::bind(ADDRESS).map_err(storage)?;
                socket.set_nonblocking(true).map_err(storage)?;
                let listener = tokio::net::TcpListener::from_std(socket).map_err(storage)?;
                pending.listening = true;
                tokio::spawn(serve(listener, self.0.clone()));
            }
            pending.sessions.insert(
                key,
                Session {
                    link,
                    started: Instant::now(),
                    existing,
                    ready: false,
                    sender,
                },
            );
        }
        Ok(receiver.await.ok())
    }
}

async fn serve(listener: tokio::net::TcpListener, shared: Shared) {
    let router = routes(shared.clone());
    let sessions = shared.clone();
    let stop = async move {
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let mut pending = sessions.lock().unwrap();
            pending
                .sessions
                .retain(|_, s| s.started.elapsed() < LIFETIME && !s.sender.is_closed());
            if pending.sessions.is_empty() {
                pending.listening = false;
                break;
            }
        }
    };
    if let Err(error) = axum::serve(listener, router)
        .with_graceful_shutdown(stop)
        .await
    {
        let mut pending = shared.lock().unwrap();
        pending.listening = false;
        pending.sessions.clear();
        eprintln!("ossia: website import listener failed: {error}");
    }
}

fn routes(shared: Shared) -> Router {
    Router::new()
        .route(
            "/v1/import/{digest}",
            get(handshake)
                .post(upload)
                .options(|| async { StatusCode::NO_CONTENT }),
        )
        .layer(middleware::from_fn(authorize))
        .with_state(shared)
}

fn trusted(headers: &HeaderMap) -> bool {
    if headers.get(header::HOST).and_then(|h| h.to_str().ok()) != Some(ADDRESS) {
        return false;
    }
    let Some(origin) = headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) else {
        return false;
    };
    if origin == "https://ossia.apporz.com" {
        return true;
    }
    cfg!(debug_assertions)
        && Url::parse(origin).is_ok_and(|url| {
            url.scheme() == "http"
                && url.origin().ascii_serialization() == origin
                && matches!(url.host_str(), Some("localhost" | "127.0.0.1"))
        })
}

async fn authorize(request: Request, next: Next) -> Response {
    if !trusted(request.headers()) || request.method() == Method::HEAD {
        return StatusCode::FORBIDDEN.into_response();
    }
    let origin = request.headers()[header::ORIGIN].clone();
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        "GET, POST, OPTIONS".parse().unwrap(),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        "Content-Type".parse().unwrap(),
    );
    headers.insert(
        "access-control-allow-private-network",
        "true".parse().unwrap(),
    );
    response
}

async fn handshake(State(shared): State<Shared>, Path(key): Path<String>) -> Response {
    let mut pending = shared.lock().unwrap();
    let Some(session) = pending
        .sessions
        .get_mut(&key)
        .filter(|s| s.started.elapsed() < LIFETIME)
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // The site verifies this proof against its original random token before sending any private state.
    let body = Json(json!({
        "session":session.link.session,
        "importProtocol":1,
        "supportedSnapshotVersions":[1],
        "existing":session.existing,
    }));
    if session.link.version != 1 {
        return (StatusCode::UPGRADE_REQUIRED, body).into_response();
    }
    if session.existing {
        if let Some(s) = pending.sessions.remove(&key) {
            let _ = s.sender.send(Action::Reveal);
        }
    } else {
        session.ready = true;
    }
    body.into_response()
}

async fn upload(
    State(shared): State<Shared>,
    Path(key): Path<String>,
    request: Request,
) -> StatusCodeResponse {
    if request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        != Some("application/json")
    {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    // Reserve before reading the body to bound parallel uploads and reject replay.
    let session = shared
        .lock()
        .unwrap()
        .sessions
        .remove(&key)
        .ok_or(StatusCode::NOT_FOUND)?;
    if !session.ready || session.started.elapsed() >= LIFETIME {
        return Err(StatusCode::CONFLICT);
    }
    let bytes = tokio::time::timeout(
        Duration::from_secs(30),
        to_bytes(request.into_body(), MAX_BYTES),
    )
    .await
    .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
    .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?;
    let package = Package::decode(&bytes).map_err(|_| StatusCode::BAD_REQUEST)?;
    if package.slug != session.link.slug || package.revision != session.link.revision {
        return Err(StatusCode::CONFLICT);
    }
    let (sender, receiver) = oneshot::channel();
    session
        .sender
        .send(Action::Import(package, sender))
        .map_err(|_| StatusCode::GONE)?;
    match receiver.await {
        Ok(true) => Ok(Json(json!({"ok":true}))),
        _ => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

type StatusCodeResponse = std::result::Result<Json<serde_json::Value>, StatusCode>;

#[cfg(test)]
#[path = "../../tests/website/receiver.rs"]
mod tests;
