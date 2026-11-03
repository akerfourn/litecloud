use std::path::PathBuf;

use axum::{Json, Router, http::StatusCode, routing::get};
use serde::Serialize;
use tower_http::services::ServeDir;

pub fn app(web_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        .route("/v1/server", get(server_info))
        .fallback(not_found);

    let router = Router::new()
        .route("/healthz", get(health))
        .nest("/api", api);

    match web_dir {
        Some(path) => router.fallback_service(ServeDir::new(path)),
        None => router.fallback(not_found),
    }
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}

#[derive(Serialize)]
struct ServerInfo {
    name: &'static str,
    version: &'static str,
}

async fn server_info() -> Json<ServerInfo> {
    Json(ServerInfo {
        name: "LiteCloud",
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[derive(Serialize)]
struct ApiError {
    error: &'static str,
}

async fn not_found() -> (StatusCode, Json<ApiError>) {
    (
        StatusCode::NOT_FOUND,
        Json(ApiError {
            error: "route not found",
        }),
    )
}
