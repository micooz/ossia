use super::WebState;
use crate::*;
use axum::{
    extract::{FromRequest, Multipart, Request},
    http::StatusCode,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use serde_json::{Value, json};
use std::{convert::Infallible, sync::Arc, time::Duration};

// LAN access to a library does not authorize compilation of arbitrary source.
// Check the transport peer as well as the HTTP boundary's Host and Origin.
pub(super) async fn score_package(runtime: Arc<Runtime>, request: Request) -> Result<Response> {
    use crate::score_package::MAX_PACKAGE_BYTES;
    use axum::{extract::ConnectInfo, http::header};
    use hyper::body::Body;
    use std::net::{IpAddr, SocketAddr};
    use tokio::io::AsyncWriteExt;

    let denied = || {
        AppError::new(
            ErrorCode::Forbidden,
            "drop a score on the computer running Ossia",
        )
    };
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .ok_or_else(denied)?
        .0
        .ip();
    if !peer.is_loopback()
        && !matches!(peer, IpAddr::V4(ip) if crate::runtime::web_access::local_ipv4_addresses()?.contains(&ip))
    {
        return Err(denied());
    }
    let headers = request.headers();
    if !headers.contains_key(header::ORIGIN)
        || headers
            .get(header::CONTENT_TYPE)
            .is_none_or(|v| v != "application/octet-stream")
    {
        return Err(denied());
    }
    let confirmation = request
        .uri()
        .query()
        .map(|q| {
            ContentHash::try_from(
                q.strip_prefix("confirm=")
                    .ok_or_else(|| invalid("invalid confirmation"))?
                    .to_owned(),
            )
        })
        .transpose()?;
    let mut file = tokio::fs::File::from_std(tempfile::tempfile().map_err(storage)?);
    let mut body = Box::pin(request.into_body());
    let mut length = 0u64;
    while let Some(frame) = std::future::poll_fn(|cx| body.as_mut().poll_frame(cx)).await {
        if let Ok(data) = frame.map_err(|_| invalid("invalid upload"))?.into_data() {
            length += data.len() as u64;
            if length > MAX_PACKAGE_BYTES {
                return Err(invalid("oversized score package"));
            }
            file.write_all(&data).await.map_err(storage)?;
        }
    }
    file.flush().await.map_err(storage)?;
    let file = file.into_std().await;
    let result = tokio::task::spawn_blocking(move || runtime.open_package(file, confirmation))
        .await
        .map_err(storage)??;
    Ok(axum::Json(result).into_response())
}

pub(super) async fn upload(
    runtime: Arc<Runtime>,
    request: Request,
    request_id: Option<String>,
) -> Result<Response> {
    let mut multipart = Multipart::from_request(request, &())
        .await
        .map_err(|_| invalid("expected multipart/form-data"))?;
    let mut metadata = None;
    let mut bytes = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| invalid("invalid or oversized multipart upload"))?
    {
        match field.name() {
            Some("metadata") if metadata.is_none() => {
                let text = field
                    .text()
                    .await
                    .map_err(|_| invalid("invalid metadata"))?;
                let mut data: Value =
                    serde_json::from_str(&text).map_err(|_| invalid("metadata must be JSON"))?;
                if !data.is_object() {
                    return Err(invalid("metadata must be an object"));
                }
                if data.get("path").is_some() {
                    return Err(invalid("page uploads cannot import local paths"));
                }
                data["path"] = json!("");
                metadata = Some(decode::<ImportArgs>(data)?);
            }
            Some("file") if bytes.is_none() => {
                let data = field
                    .bytes()
                    .await
                    .map_err(|_| invalid("invalid file upload"))?;
                if data.len() > 128 * 1024 * 1024 {
                    return Err(invalid("file exceeds 128 MiB"));
                }
                bytes = Some(data.to_vec());
            }
            _ => return Err(invalid("expected one metadata and one file field")),
        }
    }
    let job = crate::diagnostics::with_request(request_id, || {
        runtime.import(
            metadata.ok_or_else(|| invalid("missing metadata"))?,
            bytes.ok_or_else(|| invalid("missing file"))?,
        )
    })?;
    let mut job = value(job)?;
    normalize_outbound_paths(&mut job);
    Ok((StatusCode::ACCEPTED, axum::Json(job)).into_response())
}

pub(super) fn events(
    state: WebState,
    query: &str,
    remote: Option<super::lan::Remote>,
) -> Result<Response> {
    let mut instance = None;
    let mut after = None;
    let mut document = None;
    for pair in query.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            match key {
                "instanceId" => instance = Some(value.to_string()),
                "after" => {
                    after = Some(
                        value
                            .parse::<u64>()
                            .map_err(|_| invalid("invalid offset"))?,
                    )
                }
                "documentId" => {
                    document = Some(
                        value
                            .parse::<DocumentId>()
                            .map_err(|_| invalid("invalid identifier"))?,
                    )
                }
                _ => {}
            }
        }
    }
    let instance = instance.ok_or_else(|| invalid("events requires snapshot instanceId"))?;
    let mut after = after.ok_or_else(|| invalid("events requires snapshot cursor after"))?;
    state.runtime.events(document, &instance, after)?;
    let stream = async_stream::stream! {
        loop {
            if remote.is_some_and(|device| !state.runtime.lan.get().is_some_and(|lan| lan.active(device.0))) {
                break;
            }
            let notified = state.runtime.changed.notified();
            match state.runtime.events(document, &instance, after) {
                Ok(events) => {
                    for mut event in events {
                        after = event.seq;
                        if remote.is_some() {
                            // Browser listeners need only invalidation hints, never local job bodies.
                            if let Some(payload) = event.payload.as_object_mut() {
                                payload.retain(|key, _| matches!(key.as_str(), "language" | "kinds" | "clientId" | "revision"));
                            } else {
                                event.payload = serde_json::json!({});
                            }
                        }
                        yield Ok::<_, Infallible>(Event::default().id(event.seq.to_string()).event("runtime").data(event_data(&event)));
                    }
                }
                Err(_) => {
                    yield Ok(Event::default().event("resync-required").data("{}"));
                    break;
                }
            }
            if state.runtime.stopping.load(std::sync::atomic::Ordering::Acquire) {
                break;
            }
            tokio::select! {
                _ = notified => {},
                _ = tokio::time::sleep(Duration::from_secs(1)) => {}
            }
        }
    };
    Ok(Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
        .into_response())
}

pub(super) fn event_data(event: &RuntimeEvent) -> String {
    let mut value = serde_json::to_value(event).expect("event serialization");
    normalize_outbound_paths(&mut value);
    serde_json::to_string(&value).expect("event serialization")
}

#[cfg(test)]
#[path = "../../../tests/transport/http/transfer.rs"]
mod tests;
