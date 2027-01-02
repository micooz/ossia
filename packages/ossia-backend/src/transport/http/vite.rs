use super::{Arc, Runtime, is_loopback_name, origin_host_port, request_host};
use axum::{
    body::Body,
    extract::{Request, State},
    http::{Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::{TokioExecutor, TokioIo},
};

#[derive(Clone)]
pub(super) struct Proxy {
    origin: String,
    runtime: Arc<Runtime>,
    client: Client<HttpConnector, Body>,
}

impl Proxy {
    pub(super) fn new(origin: &str, runtime: Arc<Runtime>) -> Self {
        Self {
            origin: origin.to_owned(),
            runtime,
            client: Client::builder(TokioExecutor::new()).build_http(),
        }
    }
}

pub(super) async fn serve(State(proxy): State<Proxy>, request: Request, next: Next) -> Response {
    // Paired LAN devices receive the built reader only. Keep the development
    // server's source tree and HMR socket on the computer running Ossia.
    if request.extensions().get::<super::lan::Remote>().is_some() {
        return next.run(request).await;
    }
    let path = request.uri().path();
    let hmr = path == "/"
        && matches!(
            request
                .headers()
                .get(header::SEC_WEBSOCKET_PROTOCOL)
                .and_then(|v| v.to_str().ok()),
            Some("vite-hmr" | "vite-ping")
        );
    // Both browser entry points must load the same live modules, even when
    // dist still contains a library built before the current backend.
    let page = !hmr && matches!(path, "/" | "/index.html" | "/scores");
    let module = path == "/@react-refresh"
        || (path.starts_with("/@fs/")
            && (path.contains("/node_modules/")
                || path.contains("/packages/ossia-score-viewer/src/")))
        || ["/@vite/", "/@id/", "/src/", "/node_modules/"]
            .iter()
            .any(|prefix| path.starts_with(prefix));
    if !matches!(*request.method(), Method::GET | Method::HEAD) || !(page || module || hmr) {
        return next.run(request).await;
    }

    let decoded = percent_encoding::percent_decode_str(path).decode_utf8_lossy();
    if decoded.split(['/', '\\']).any(|segment| segment == "..") {
        return StatusCode::BAD_REQUEST.into_response();
    }

    // The outer HTTP boundary has already checked the Host and Origin.
    let local = request
        .headers()
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .and_then(request_host)
        .is_some_and(|(name, _)| is_loopback_name(&name));
    let route = request.uri().path_and_query().unwrap();
    if local {
        if !page {
            return next.run(request).await;
        }
        // Resolve at navigation time so newly opened pages follow network changes.
        let access = proxy.runtime.web_access();
        let origin = if proxy.runtime.lan.get().is_none()
            && origin_host_port(&access.base_url).is_some_and(|(host, _)| !is_loopback_name(&host))
        {
            &access.base_url
        } else {
            &proxy.origin
        };
        return Redirect::temporary(&format!("{origin}{route}")).into_response();
    }

    let target = format!("{}{route}", proxy.origin);
    forward(&proxy, request, target, hmr).await
}

async fn forward(proxy: &Proxy, mut request: Request, target: String, hmr: bool) -> Response {
    // Only pass module cache validators and Vite's WebSocket handshake to loopback.
    let mut builder = Request::builder().method(request.method()).uri(target);
    for name in [header::ACCEPT, header::IF_NONE_MATCH] {
        if let Some(value) = request.headers().get(&name) {
            builder = builder.header(name, value);
        }
    }
    if hmr {
        for name in [
            header::UPGRADE,
            header::CONNECTION,
            header::ORIGIN,
            header::SEC_WEBSOCKET_KEY,
            header::SEC_WEBSOCKET_VERSION,
            header::SEC_WEBSOCKET_PROTOCOL,
        ] {
            let Some(value) = request.headers().get(&name) else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            builder = builder.header(name, value);
        }
    }
    let Ok(upstream) = builder.body(Body::empty()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let mut response = match proxy.client.request(upstream).await {
        Ok(response) => response,
        Err(error) => {
            tracing::warn!(%error, "Vite request failed");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };
    if hmr && response.status() == StatusCode::SWITCHING_PROTOCOLS {
        // Keep Vite's token check and frame handling on the original WebSocket server.
        let browser = hyper::upgrade::on(&mut request);
        let vite = hyper::upgrade::on(&mut response);
        tokio::spawn(async move {
            if let Ok((browser, vite)) = tokio::try_join!(browser, vite) {
                let _ = tokio::io::copy_bidirectional(
                    &mut TokioIo::new(browser),
                    &mut TokioIo::new(vite),
                )
                .await;
            }
        });
    }
    response.map(Body::new)
}
