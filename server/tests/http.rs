use std::path::PathBuf;

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header::CONTENT_TYPE},
    response::Response,
};
use litecloud_server::app;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn request(path: &str, web_dir: Option<PathBuf>) -> Response {
    app(web_dir)
        .oneshot(
            Request::builder()
                .uri(path)
                .body(Body::empty())
                .expect("test request should be valid"),
        )
        .await
        .expect("router should handle the request")
}

async fn json_body(response: Response) -> Value {
    let body = to_bytes(response.into_body(), 4096)
        .await
        .expect("response should fit the test limit");
    serde_json::from_slice(&body).expect("response should contain valid JSON")
}

#[tokio::test]
async fn test_health_should_report_ok_when_server_is_running() {
    let response = request("/healthz", None).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/json");
    assert_eq!(json_body(response).await, json!({"status": "ok"}));
}

#[tokio::test]
async fn test_server_info_should_identify_litecloud_when_requested() {
    let response = request("/api/v1/server", None).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        json_body(response).await,
        json!({"name": "LiteCloud", "version": env!("CARGO_PKG_VERSION")})
    );
}

#[tokio::test]
async fn test_api_should_return_json_error_when_route_is_unknown() {
    let response = request("/api/v1/missing", None).await;

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        json_body(response).await,
        json!({"error": "route not found"})
    );
}

#[tokio::test]
async fn test_webdav_should_return_not_found_when_not_implemented() {
    let response = request("/remote.php/dav/files/alice/", None).await;

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_frontend_should_serve_index_when_web_directory_is_configured() {
    let web_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/web");
    let response = request("/", Some(web_dir)).await;

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[CONTENT_TYPE], "text/html");
    let body = to_bytes(response.into_body(), 4096)
        .await
        .expect("fixture should fit the test limit");
    assert!(String::from_utf8_lossy(&body).contains("LiteCloud fixture"));
}

#[tokio::test]
async fn test_api_should_preserve_json_errors_when_frontend_is_enabled() {
    let web_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/web");
    let response = request("/api/v1/missing", Some(web_dir)).await;

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        json_body(response).await,
        json!({"error": "route not found"})
    );
}
