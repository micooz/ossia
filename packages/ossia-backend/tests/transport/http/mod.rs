use super::*;
use axum::body::to_bytes;
use serde_json::json;

#[tokio::test]
async fn error_responses_hide_windows_verbatim_prefixes() {
    let mut error = AppError::new(
        ErrorCode::StorageError,
        r"cannot open \\?\E:\Projects\ossia\score.ly",
    );
    error.detail = Some(json!({"path": r"\\?\E:\Projects\ossia\score.ly"}));

    let response = AppErrorResponse(error).into_response();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        response.extensions().get::<ErrorCode>(),
        Some(&ErrorCode::StorageError)
    );
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(
        body["error"]["message"],
        r"cannot open E:\Projects\ossia\score.ly"
    );
    assert_eq!(
        body["error"]["detail"]["path"],
        r"E:\Projects\ossia\score.ly"
    );
}

#[test]
fn diagnostic_routes_hide_identifiers_and_disambiguate_operations() {
    for (method, path, name) in [
        ("GET", "/api/v1/renders/a/compare/b", "render-compare"),
        ("GET", "/api/v1/documents/private/drawing", "drawing-read"),
        ("PUT", "/api/v1/documents/private/drawing", "drawing-write"),
        (
            "POST",
            "/api/v1/documents/d/versions/delete",
            "version-delete",
        ),
        ("GET", "/api/v1/jobs/j/outputs/1", "output-download"),
        ("GET", "/audio/private.ogg", "audio-sample"),
        ("GET", "/api/v1/private", "other"),
    ] {
        assert_eq!(diagnostic_operation(method, path), name);
    }
}

#[test]
fn browser_diagnostics_accept_only_bounded_metrics_and_fixed_categories() {
    let valid = json!({"failure":"audio-decode","format":"ogg","durationMs":34,"count":2});
    assert!(serde_json::from_value::<BrowserDiagnostic>(valid.clone()).is_ok());
    for (field, value) in [
        ("format", json!("/private/path")),
        ("message", json!("secret")),
        ("failure", json!("user text")),
        ("count", json!(-1)),
        ("durationMs", json!(4294967296u64)),
    ] {
        let mut invalid = valid.clone();
        invalid[field] = value;
        assert!(serde_json::from_value::<BrowserDiagnostic>(invalid).is_err());
    }
}
