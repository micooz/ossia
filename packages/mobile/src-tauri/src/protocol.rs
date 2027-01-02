//! The WebView can only read resources belonging to the open edition.
use crate::library::Library;
use tauri::{
    Builder, Manager, Wry,
    async_runtime::spawn_blocking,
    http::{Method, Response},
};

pub(crate) fn register(builder: Builder<Wry>) -> Builder<Wry> {
    builder.register_asynchronous_uri_scheme_protocol("score", |ctx, request, responder| {
        let app = ctx.app_handle().clone();
        spawn_blocking(move || {
            let uri = request.uri();
            let resource = if request.method() == Method::GET
                && uri.authority().is_some_and(|a| a == "localhost")
                && uri.query().is_none()
            {
                app.state::<Library>().resource(uri.path())
            } else {
                None
            };
            let (status, mime, body) = match resource {
                Some((mime, bytes)) => (200, mime, bytes),
                None => (404, "text/plain", Vec::new()),
            };
            responder.respond(
                Response::builder()
                    .status(status)
                    .header("Content-Type", mime)
                    .header("X-Content-Type-Options", "nosniff")
                    .header("Content-Security-Policy", "default-src 'none'; sandbox")
                    .header("Access-Control-Allow-Origin", crate::READER_ORIGIN)
                    .header("Cache-Control", "no-store")
                    .body(body)
                    .expect("valid score response"),
            );
        });
    })
}
