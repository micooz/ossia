use crate::*;
use axum::{
    Router,
    body::to_bytes,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderValue, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};
use tower_http::services::ServeFile;

const CLIENT_ID_HEADER: &str = "x-ossia-client-id";
const LIBRARY_ID_HEADER: &str = "x-ossia-library-id";

mod api;
mod lan;
mod transfer;
mod vite;

use api::api;

#[derive(Clone)]
pub struct WebState {
    pub runtime: Arc<Runtime>,
    pub dev_origin: Option<String>,
    audio: Option<PathBuf>,
}

impl IntoResponse for AppErrorResponse {
    fn into_response(self) -> Response {
        let mut error = self.0;
        normalize_outbound_error(&mut error);
        let code = match error.code {
            ErrorCode::Unauthorized => StatusCode::UNAUTHORIZED,
            ErrorCode::Forbidden => StatusCode::FORBIDDEN,
            ErrorCode::NotFound => StatusCode::NOT_FOUND,
            ErrorCode::Conflict
            | ErrorCode::EditBusy
            | ErrorCode::DirtyWorkspace
            | ErrorCode::StaleSelection
            | ErrorCode::LibraryBusy => StatusCode::CONFLICT,
            ErrorCode::InvalidRequest | ErrorCode::InvalidInput | ErrorCode::InvalidEncoding => {
                StatusCode::BAD_REQUEST
            }
            ErrorCode::StorageError => StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::RuntimeUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        };
        let mut response = (code, axum::Json(json!({"error":error}))).into_response();
        response.extensions_mut().insert(error.code);
        response
    }
}

pub struct AppErrorResponse(pub AppError);

impl From<AppError> for AppErrorResponse {
    fn from(error: AppError) -> Self {
        Self(error)
    }
}

pub fn router(
    runtime: Arc<Runtime>,
    static_dir: Option<PathBuf>,
    dev_origin: Option<String>,
) -> Router {
    let state = WebState {
        runtime,
        audio: crate::sounds::audio_root(static_dir.as_deref(), dev_origin.is_some()),
        dev_origin,
    };
    let mut app = Router::new()
        .route(
            "/health",
            get(|| async { axum::Json(json!({"alive":true,"protocolVersion":PROTOCOL_VERSION})) }),
        )
        .route("/api/v1/{*path}", any(api))
        .layer(DefaultBodyLimit::max(129 * 1024 * 1024));
    if let Some(path) = static_dir {
        app = app.route("/audio/{*name}", get(sound_file));
        app = app.route_service("/", ServeFile::new(path.join("index.html")));
        app = app.route_service("/scores", ServeFile::new(path.join("scores.html")));
        app = app.fallback_service(tower_http::services::ServeDir::new(path));
        if let Some(origin) = &state.dev_origin {
            app = app.layer(middleware::from_fn_with_state(
                vite::Proxy::new(origin, state.runtime.clone()),
                vite::serve,
            ));
        }
    }
    app.layer(middleware::from_fn_with_state(state.clone(), boundary))
        .with_state(state)
}

async fn sound_file(
    State(state): State<WebState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    uri: Uri,
) -> std::result::Result<Response, AppErrorResponse> {
    let audio = state
        .audio
        .ok_or_else(|| invalid("Missing audio resources"))?;
    let home = state.runtime.library.home().to_path_buf();
    let (kind, bytes) = tokio::task::spawn_blocking(move || -> Result<_> {
        if name == "manifest.json" {
            let catalog = crate::sounds::catalog(&home, &audio)?;
            return Ok((
                "application/json",
                serde_json::to_vec(&catalog).map_err(storage)?,
            ));
        }
        let kind = if name.ends_with(".ogg") {
            "audio/ogg"
        } else if name.ends_with(".mp3") {
            "audio/mpeg"
        } else {
            return Err(AppError::new(ErrorCode::NotFound, "Unknown audio file"));
        };
        let revision = uri.query().and_then(|q| q.strip_prefix("v="));
        Ok((kind, crate::sounds::sample(&home, &audio, &name, revision)?))
    })
    .await
    .map_err(storage)??;
    Ok((
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "no-store"),
        ],
        bytes,
    )
        .into_response())
}

async fn boundary(State(state): State<WebState>, mut request: Request, next: Next) -> Response {
    let request_id = uuid::Uuid::new_v4().to_string();
    request
        .extensions_mut()
        .insert(RequestId(request_id.clone()));
    let started = std::time::Instant::now();
    let operation = diagnostic_operation(request.method().as_str(), request.uri().path());
    let access = state.runtime.web_access();
    let base = access.base_url.as_str();
    let expected_port = Uri::try_from(base)
        .ok()
        .and_then(|uri| uri.port_u16())
        .unwrap_or(80);
    let valid_host = request
        .headers()
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .is_some_and(|host| allowed_host(host, expected_port, &access.allowed_hosts));
    if !valid_host {
        return rejected_request(&request_id, "host");
    }
    let origin = request.headers().get(header::ORIGIN).cloned();
    if let Some(origin) = &origin {
        let allowed = origin.to_str().ok().is_some_and(|s| {
            state.dev_origin.as_deref() == Some(s)
                || allowed_origin(s, expected_port, &access.allowed_hosts)
        });
        if !allowed {
            return rejected_request(&request_id, "origin");
        }
    }
    let request = match lan::authorize(&state, request).await {
        Ok(request) => request,
        Err(response) => return response,
    };
    let remote = request.extensions().get::<lan::Remote>().is_some();
    let mut response = if request.method() == axum::http::Method::OPTIONS {
        (
            StatusCode::NO_CONTENT,
            [
                (header::ACCESS_CONTROL_ALLOW_METHODS, "GET, POST, PUT"),
                (
                    header::ACCESS_CONTROL_ALLOW_HEADERS,
                    "Content-Type, X-Ossia-Client-Id",
                ),
            ],
        )
            .into_response()
    } else if let Some(expected) = request.headers().get(LIBRARY_ID_HEADER).cloned() {
        // A LAN address can change hands between requests. Check the optional
        // precondition before serving any part of a score, including samples.
        let mut response = if expected != state.runtime.library.library_id()
            || request
                .headers()
                .get_all(LIBRARY_ID_HEADER)
                .iter()
                .nth(1)
                .is_some()
        {
            AppErrorResponse(AppError::new(
                ErrorCode::Conflict,
                "library identity mismatch",
            ))
            .into_response()
        } else {
            let mut response = next.run(request).await;
            response.headers_mut().insert(LIBRARY_ID_HEADER, expected);
            response
        };
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        response
    } else {
        next.run(request).await
    };
    if remote {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        );
        response
            .headers_mut()
            .insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    }
    if let Some(origin) = origin {
        response
            .headers_mut()
            .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        response
            .headers_mut()
            .insert(header::VARY, HeaderValue::from_static("Origin"));
    }
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    if let Ok(value) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert("x-ossia-request-id", value);
    }
    let status = response.status().as_u16();
    crate::diagnostics::event(
        if status >= 400 {
            "warn"
        } else if matches!(
            operation,
            "import"
                | "edit"
                | "check"
                | "commit"
                | "version-render"
                | "version-delete"
                | "restore"
                | "output"
                | "cancel"
        ) {
            "info"
        } else {
            "debug"
        },
        "http.response",
        json!({"requestId":request_id,"operation":operation,"status":status,"errorCode":response.extensions().get::<ErrorCode>(),"durationMs":started.elapsed().as_millis() as u64}),
    );
    response
}

fn rejected_request(request_id: &str, phase: &'static str) -> Response {
    crate::diagnostics::event(
        "warn",
        "http.rejected",
        json!({"requestId":request_id,"phase":phase}),
    );
    let mut response = AppErrorResponse(AppError::new(
        ErrorCode::Forbidden,
        if phase == "host" {
            "invalid Host"
        } else {
            "Origin is not allowed"
        },
    ))
    .into_response();
    if let Ok(value) = HeaderValue::from_str(request_id) {
        response.headers_mut().insert("x-ossia-request-id", value);
    }
    response
}

#[derive(Clone)]
struct RequestId(String);

fn diagnostic_operation(method: &str, path: &str) -> &'static str {
    if path == "/audio/manifest.json" {
        return "audio-catalog";
    }
    if path.starts_with("/audio/") {
        return "audio-sample";
    }
    let Some(path) = path.strip_prefix("/api/v1/") else {
        return "other";
    };
    let parts: Vec<_> = path.split('/').collect();
    match (method, parts.as_slice()) {
        ("GET", ["renders", _, "compare", _]) => "render-compare",
        ("GET", ["renders", _, "geometry"]) => "render-geometry",
        ("GET", ["renders", _, "playback"]) => "render-playback",
        ("GET", ["renders", _, "pages", _]) => "render-page",
        ("GET", ["documents", _, "memory", _]) => "memory-read",
        ("PUT" | "POST", ["documents", _, "memory", _]) => "memory-write",
        ("GET", ["documents", _, "drawing"] | ["documents", _, "drawing", _]) => "drawing-read",
        ("PUT", ["documents", _, "drawing"] | ["documents", _, "drawing", _]) => "drawing-write",
        ("GET", ["documents", _, "settings"]) => "settings-read",
        ("PUT", ["documents", _, "settings"]) => "settings-write",
        ("PUT", ["documents", _, "selection"]) => "selection",
        ("POST", ["documents", _, "locate"]) => "locate",
        ("GET", ["documents", _, "marks", _, _, _]) => "version-marks-read",
        ("GET", ["documents", _, "marks", _, _]) => "marks-read",
        ("PUT", ["documents", _, "marks", _, _]) => "marks-write",
        ("GET", ["library", "identity"]) => "library-identity",
        ("GET", ["library", "scores"]) => "library-list",
        ("POST", ["library", "scores", _, "preview"]) => "library-preview",
        ("GET", ["documents"]) => "document-list",
        ("GET", ["documents", _]) => "document",
        ("GET", ["documents", _, "context"]) => "context",
        ("GET", ["documents", _, "versions"]) => "history",
        ("POST", ["documents", _, "versions", "delete"]) => "version-delete",
        ("GET", ["jobs", _]) => "job-status",
        ("GET", ["jobs", _, "output"] | ["jobs", _, "outputs", _]) => "output-download",
        ("POST", ["jobs", _, "reveal"] | ["jobs", _, "outputs", _, "reveal"]) => "output-reveal",
        ("PUT", ["ui-language"]) => "language",
        ("POST", ["documents"]) => "import",
        ("POST", ["documents", _, "edits"]) => "edit",
        ("POST", ["documents", _, "check"]) => "check",
        ("POST", ["documents", _, "commit"]) => "commit",
        ("POST", ["documents", _, "versions", _, "render"]) => "version-render",
        ("POST", ["documents", _, "restore"]) => "restore",
        ("POST", ["outputs"]) => "output",
        ("POST", ["jobs", _, "cancel"]) => "cancel",
        (_, ["diagnostics", "browser"]) => "browser-diagnostic",
        (_, ["events"]) => "events",
        (_, ["status"]) => "status",
        _ => "other",
    }
}

fn normalized_host(host: &str) -> String {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase()
}

fn request_host(host: &str) -> Option<(String, u16)> {
    let authority: axum::http::uri::Authority = host.parse().ok()?;
    Some((normalized_host(authority.host()), authority.port_u16()?))
}

fn is_loopback_name(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

fn allowed_host(host: &str, port: u16, allowed_hosts: &[String]) -> bool {
    request_host(host).is_some_and(|(name, actual)| {
        actual == port
            && (is_loopback_name(&name)
                || allowed_hosts
                    .iter()
                    .any(|allowed| normalized_host(allowed) == name))
    })
}

fn origin_host_port(origin: &str) -> Option<(String, u16)> {
    let uri = Uri::try_from(origin).ok()?;
    if !matches!(uri.scheme_str(), Some("http" | "https")) {
        return None;
    }
    Some((normalized_host(uri.host()?), uri.port_u16()?))
}

fn allowed_origin(origin: &str, port: u16, allowed_hosts: &[String]) -> bool {
    origin_host_port(origin).is_some_and(|(host, actual)| {
        actual == port
            && (is_loopback_name(&host)
                || allowed_hosts
                    .iter()
                    .any(|allowed| normalized_host(allowed) == host))
    })
}

fn id<T: std::str::FromStr>(text: &str) -> Result<T> {
    text.parse().map_err(|_| invalid("invalid identifier"))
}

async fn body(request: Request, limit: usize) -> Result<Value> {
    let bytes = to_bytes(request.into_body(), limit)
        .await
        .map_err(|_| invalid("invalid or oversized JSON request"))?;
    serde_json::from_slice(&bytes).map_err(|e| invalid(e.to_string()))
}

fn bind_document(data: &Value, document: DocumentId) -> Result<()> {
    if data.get("documentId").and_then(Value::as_str) != Some(document.to_string().as_str()) {
        return Err(invalid("body documentId must match route"));
    }
    Ok(())
}

fn page_args(query: &str) -> Result<ListArgs> {
    let mut limit = None;
    let mut offset = 0;
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "limit" => limit = Some(value.parse().map_err(|_| invalid("invalid limit"))?),
            "offset" => offset = value.parse().map_err(|_| invalid("invalid offset"))?,
            _ => {}
        }
    }
    Ok(ListArgs { limit, offset })
}

fn job_args(query: &str, job_id: JobId, action: JobAction) -> Result<JobArgs> {
    let mut args = JobArgs {
        detail: DetailLevel::Summary,
        job_id,
        action,
        wait_ms: None,
        section: None,
        offset: 0,
        limit: None,
        measure_range: None,
        voice: None,
        track: None,
        channel: None,
    };
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "detail" => {
                args.detail = match value {
                    "summary" => DetailLevel::Summary,
                    "full" => DetailLevel::Full,
                    _ => return Err(invalid("invalid detail")),
                }
            }
            "waitMs" => args.wait_ms = Some(value.parse().map_err(|_| invalid("invalid waitMs"))?),
            "section" => {
                args.section = Some(match value {
                    "performance" => AnalysisSection::Performance,
                    "source" => AnalysisSection::Source,
                    "differences" => AnalysisSection::Differences,
                    "diagnostics" => AnalysisSection::Diagnostics,
                    _ => return Err(invalid("invalid section")),
                })
            }
            "offset" => args.offset = value.parse().map_err(|_| invalid("invalid offset"))?,
            "limit" => args.limit = Some(value.parse().map_err(|_| invalid("invalid limit"))?),
            _ => {}
        }
    }
    Ok(args)
}

#[cfg(test)]
#[path = "../../../tests/transport/http/mod.rs"]
mod tests;
