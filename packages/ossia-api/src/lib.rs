//! HTTP API for Ossia model services.
mod config;
mod omr;

pub use config::Config;
use ossia_types::{AppError, ErrorCode};

type Result<T> = std::result::Result<T, AppError>;

fn diagnostic(event: &'static str, fields: serde_json::Value) {
    let failed = event == "api.auth_rejected"
        || fields.get("success") == Some(&serde_json::Value::Bool(false));
    ossia_log::event(if failed { "warn" } else { "info" }, event, fields);
}

/// Run the API until it receives a shutdown signal.
pub async fn serve(config: Config) -> Result<()> {
    ossia_log::init(&config.home, "api");
    diagnostic("api.start", serde_json::json!({}));
    let running = match omr::start(&config) {
        Ok(running) => running,
        Err(error) => {
            diagnostic(
                "api.start_failed",
                serde_json::json!({"success":false,"phase":"initialize","errorCode":error.code}),
            );
            ossia_log::flush();
            return Err(error);
        }
    };
    let listener = match tokio::net::TcpListener::bind(config.listen).await {
        Ok(listener) => listener,
        Err(error) => {
            running.stop();
            diagnostic(
                "api.start_failed",
                serde_json::json!({"success":false,"phase":"bind"}),
            );
            ossia_log::flush();
            return Err(AppError::new(
                ErrorCode::RuntimeUnavailable,
                format!("cannot bind {}: {error}", config.listen),
            ));
        }
    };
    println!(
        "ossia-api {} listening on {}",
        env!("CARGO_PKG_VERSION"),
        config.listen
    );
    let result = axum::serve(listener, router(running.app.clone()))
        .with_graceful_shutdown(shutdown_signal())
        .await;
    running.stop();
    diagnostic("api.stop", serde_json::json!({"success":result.is_ok()}));
    ossia_log::flush();
    result.map_err(|error| {
        AppError::new(
            ErrorCode::RuntimeUnavailable,
            format!("API HTTP service failed: {error}"),
        )
    })
}

fn router(omr: axum::Router) -> axum::Router {
    axum::Router::new()
        .route(
            "/v1/health",
            axum::routing::get(|| async {
                axum::Json(
                    serde_json::json!({"ok": true, "serviceVersion": env!("CARGO_PKG_VERSION")}),
                )
            }),
        )
        .merge(omr)
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut terminate = signal(SignalKind::terminate()).expect("install SIGTERM handler");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = terminate.recv() => {} }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
