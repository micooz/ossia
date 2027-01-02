//! Remote requests only reach reader operations after local approval. Neither
//! a Host header nor a library UUID proves that the caller is on this machine.
use super::{WebState, body, is_loopback_name, request_host};
use crate::runtime::lan::{CopyError, Lan, transport::Peer};
use crate::{AppError, ErrorCode, Result, decode, invalid};
use axum::{
    Json,
    extract::{ConnectInfo, Request},
    http::{HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use serde_json::json;
use std::net::SocketAddr;
use uuid::Uuid;

#[derive(Clone, Copy)]
pub(super) struct Remote(pub Uuid);

// Positive list: a newly added backend route is private by default.
fn reader(method: &str, path: &str) -> bool {
    let Some(api) = path.strip_prefix("/api/v1/") else {
        return matches!(method, "GET" | "HEAD") && !path.starts_with("/api/");
    };
    let parts: Vec<_> = api.split('/').collect();
    matches!(
        (method, parts.as_slice()),
        ("GET", ["events" | "status"])
            | ("GET", ["library", "instance" | "scores"])
            | ("POST", ["library", "scores", _, "preview"])
            | ("GET", ["documents"])
            | ("GET", ["documents", _, "context" | "versions"])
            | ("GET" | "PUT", ["documents", _, "drawing" | "settings"])
            | ("GET" | "PUT", ["documents", _, "drawing", _])
            | ("GET" | "PUT" | "POST", ["documents", _, "memory", _])
            | ("GET" | "PUT", ["documents", _, "marks", _, _])
            | ("GET", ["documents", _, "marks", _, _, _])
            | ("PUT", ["documents", _, "selection"])
            | ("POST", ["documents", _, "locate"])
            | ("POST", ["documents", _, "versions", _, "render"])
            | ("GET", ["renders", _, "geometry" | "playback"])
            | ("GET", ["renders", _, "pages" | "compare", _])
            | ("GET", ["jobs", _])
            | ("GET", ["jobs", _, "output"])
            | ("GET", ["jobs", _, "outputs", _])
            | ("POST", ["outputs"])
            | ("POST", ["diagnostics", "browser"])
    )
}

fn access_error(code: ErrorCode) -> Response {
    super::AppErrorResponse(AppError::new(code, "LAN access requires device approval"))
        .into_response()
}

fn pairing_page() -> Response {
    ([
        (header::CACHE_CONTROL,"no-store"),
        (header::CONTENT_SECURITY_POLICY,"default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'"),
        (header::REFERRER_POLICY,"no-referrer"),
    ],Html(include_str!("pair.html"))).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PairRequest {
    request_id: Uuid,
    name: Option<String>,
    nonce: Option<Uuid>,
}

async fn pairing(lan: &Lan, request: Request, browser: bool) -> Result<Response> {
    if request.method() != "POST"
        || request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|s| s.to_str().ok())
            .and_then(|s| s.split(';').next())
            != Some("application/json")
    {
        return Err(invalid("pairing requires JSON"));
    }
    let path = request.uri().path().to_owned();
    let data = body(request, 1024).await?;
    if path == "/api/v1/pair/prepare" && !browser {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Prepare {
            commitment: String,
        }
        let prepare: Prepare = decode(data)?;
        let nonce = lan.prepare(prepare.commitment)?;
        return Ok((
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"nonce":nonce})),
        )
            .into_response());
    }
    let pair: PairRequest = decode(data)?;
    let mut response = match path.as_str() {
        "/api/v1/pair/start" => Json(
            lan.start(
                pair.request_id,
                pair.name
                    .as_deref()
                    .ok_or_else(|| invalid("missing device name"))?,
                browser,
                pair.nonce,
            )?,
        )
        .into_response(),
        "/api/v1/pair/poll" | "/api/v1/pair/cancel" => {
            let (mut data, token) =
                lan.poll(pair.request_id, browser, path.ends_with("/cancel"))?;
            if let Some(token) = token {
                if browser {
                    let cookie = format!(
                        "__Host-ossia={token}; Path=/; HttpOnly; SameSite=Strict; Secure; Max-Age=31536000"
                    );
                    let mut response = Json(data).into_response();
                    response.headers_mut().insert(
                        header::SET_COOKIE,
                        HeaderValue::from_str(&cookie).map_err(crate::storage)?,
                    );
                    response
                } else {
                    data["token"] = json!(token);
                    Json(data).into_response()
                }
            } else {
                Json(data).into_response()
            }
        }
        _ => return Err(invalid("unknown pairing operation")),
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

fn credential(request: &Request) -> Option<(&str, bool)> {
    let headers = request.headers();
    if let Some(value) = headers.get(header::AUTHORIZATION) {
        return Some((value.to_str().ok()?.strip_prefix("Bearer ")?, false));
    }
    let token = headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|s| s.trim().strip_prefix("__Host-ossia="))?;
    Some((token, true))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PrepareCopy {
    offer: crate::ScoreOffer,
    document_id: crate::DocumentId,
}

async fn copy_once(
    state: &WebState,
    request: Request,
    peer: Peer,
    origin: Option<String>,
) -> Result<Response> {
    if request.method() != "POST"
        || request.uri().query().is_some()
        || request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|s| s.to_str().ok())
            .and_then(|s| s.split(';').next())
            != Some("application/json")
    {
        return Err(invalid("copy requires JSON"));
    }
    let runtime = state.runtime.clone();
    let ip = peer.address.ip();
    let work = match request.uri().path() {
        "/api/v1/library/copy-once/prepare" => {
            let Some((token, true)) = credential(&request) else {
                return Ok(access_error(ErrorCode::Unauthorized));
            };
            let Some(device) = runtime.lan.get().unwrap().authenticate(token, true) else {
                return Ok(access_error(ErrorCode::Unauthorized));
            };
            let args: PrepareCopy = decode(body(request, 16 * 1024).await?)?;
            if origin.as_ref() != Some(&args.offer.origin) {
                return Ok(access_error(ErrorCode::Forbidden));
            }
            tokio::task::spawn_blocking(move || {
                let lan = runtime.lan.get().unwrap();
                lan.offer_copy(&runtime, ip, device, args.offer, args.document_id)?;
                Ok(Json(json!({"kind":"ready"})).into_response())
            })
        }
        "/api/v1/library/copy-once/read" | "/api/v1/library/copy-once/cancel" => {
            if origin.is_some()
                || request.headers().contains_key(header::COOKIE)
                || request.headers().contains_key(header::AUTHORIZATION)
            {
                return Ok(access_error(ErrorCode::Forbidden));
            }
            let cancel = request.uri().path().ends_with("/cancel");
            let claim = decode(body(request, 16 * 1024).await?)?;
            tokio::task::spawn_blocking(move || {
                let lan = runtime.lan.get().unwrap();
                let chunk = lan.claim_copy(&runtime, ip, claim, cancel)?;
                Ok(Json(chunk).into_response())
            })
        }
        _ => return Err(invalid("unknown score copy operation")),
    };
    let mut response = match work.await.map_err(crate::storage)? {
        Ok(response) => response,
        Err(error) => {
            let (status, message) = match error {
                CopyError::Gone => (StatusCode::GONE, "score-copy-expired"),
                CopyError::Forbidden => (StatusCode::FORBIDDEN, "score-copy-denied"),
                CopyError::Busy => (StatusCode::TOO_MANY_REQUESTS, "score-copy-busy"),
                CopyError::Failed => (StatusCode::INTERNAL_SERVER_ERROR, "score-copy-unavailable"),
            };
            (status, Json(json!({"error":{"message":message}}))).into_response()
        }
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

pub(super) async fn authorize(
    state: &WebState,
    mut request: Request,
) -> std::result::Result<Request, Response> {
    let peer = request.extensions().get::<ConnectInfo<Peer>>().map(|p| p.0);
    if let Some(peer) = peer {
        request.extensions_mut().insert(ConnectInfo(peer.address));
    }
    let address = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|a| a.0);
    // Test-only in-process routers with no LAN listener run without ConnectInfo.
    if address.is_none() && state.runtime.lan.get().is_none() {
        return Ok(request);
    }
    let host = request.headers()[header::HOST].to_str().unwrap();
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|o| o.to_str().ok());
    let local = address.is_some_and(|a| a.ip().is_loopback())
        && request_host(host).is_some_and(|(name, _)| is_loopback_name(&name));
    if local {
        if origin.is_some_and(|o| {
            super::origin_host_port(o).is_some_and(|(name, _)| !is_loopback_name(&name))
        }) {
            return Err(access_error(ErrorCode::Forbidden));
        }
        return Ok(request);
    }
    let Some(lan) = state.runtime.lan.get() else {
        return Err(access_error(ErrorCode::Forbidden));
    };
    let path = request.uri().path();
    let navigation = request.method() == "GET"
        && matches!(path, "/" | "/scores" | "/index.html" | "/scores.html");
    if request.method() == "GET" && path == "/api/v1/library/identity" {
        return Ok(request);
    }
    if !peer.is_some_and(|peer| peer.tls) {
        if navigation {
            let destination = format!("https://{host}{}", request.uri().path_and_query().unwrap());
            return Err(Redirect::temporary(&destination).into_response());
        }
        return Err(access_error(ErrorCode::Unauthorized));
    }
    if origin.is_some_and(|o| o != format!("https://{host}")) {
        return Err(access_error(ErrorCode::Forbidden));
    }
    if path.starts_with("/api/v1/library/copy-once/") {
        let origin = origin.map(str::to_owned);
        return Err(copy_once(state, request, peer.unwrap(), origin)
            .await
            .unwrap_or_else(|e| super::AppErrorResponse(e).into_response()));
    }
    if path.starts_with("/api/v1/pair/") {
        let browser = origin.is_some();
        return Err(pairing(lan, request, browser)
            .await
            .unwrap_or_else(|e| super::AppErrorResponse(e).into_response()));
    }
    let Some((id, browser)) = credential(&request)
        .and_then(|(token, browser)| lan.authenticate(token, browser).map(|id| (id, browser)))
    else {
        return Err(if navigation {
            pairing_page()
        } else {
            access_error(ErrorCode::Unauthorized)
        });
    };
    if browser && origin.is_none() && !matches!(request.method().as_str(), "GET" | "HEAD")
        || !reader(request.method().as_str(), path)
    {
        return Err(access_error(ErrorCode::Forbidden));
    }
    if let Some(path) = path.strip_prefix("/api/v1/jobs/")
        && !path
            .split('/')
            .next()
            .and_then(|j| j.parse().ok())
            .is_some_and(|job| lan.owns_job(id, job))
    {
        return Err(access_error(ErrorCode::Forbidden));
    }
    request.extensions_mut().insert(Remote(id));
    Ok(request)
}
