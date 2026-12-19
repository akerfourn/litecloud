use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::{any, delete, get, post},
};
use serde::Serialize;
use tower_http::services::{ServeDir, ServeFile};

use crate::{admin, auth, dav, error::AppError, mfa, native, ocs, state::AppState};

pub fn app(state: AppState) -> Router {
    let api = Router::new()
        .route("/v1/server", get(server_info))
        .route(
            "/v1/shares",
            get(crate::shares::native::list).post(crate::shares::native::create),
        )
        .route(
            "/v1/shares/{id}",
            axum::routing::put(crate::shares::native::update).delete(crate::shares::native::revoke),
        )
        .route("/v1/public-shares/open", post(crate::shares::public::open))
        .route(
            "/v1/public-shares/{id}/content",
            get(crate::shares::public::content),
        )
        .route("/v1/auth/login", post(auth::login))
        .route("/v1/auth/login/totp", post(mfa::complete))
        .route("/v1/auth/totp", get(mfa::status))
        .route("/v1/auth/totp/setup", post(mfa::begin).delete(mfa::cancel))
        .route("/v1/auth/totp/confirm", post(mfa::confirm))
        .route("/v1/auth/totp/disable", post(mfa::disable))
        .route("/v1/admin/users", get(admin::users))
        .route(
            "/v1/admin/account-links",
            get(crate::account_links::list).post(crate::account_links::create),
        )
        .route(
            "/v1/admin/account-links/{id}",
            delete(crate::account_links::revoke),
        )
        .route(
            "/v1/account-links/inspect",
            post(crate::account_links::inspect),
        )
        .route(
            "/v1/account-links/accept",
            post(crate::account_links::accept),
        )
        .route("/v1/admin/users/{username}/usage", get(admin::usage))
        .route(
            "/v1/admin/users/{username}/quota",
            axum::routing::patch(admin::quota),
        )
        .route("/v1/auth/me", get(auth::me))
        .route(
            "/v1/auth/language",
            axum::routing::patch(crate::language_preferences::update_account),
        )
        .route(
            "/v1/admin/language",
            axum::routing::patch(crate::language_preferences::update_instance),
        )
        .route("/v1/auth/logout", post(auth::logout))
        .route("/v1/auth/password", post(auth::change_password))
        .route("/v1/auth/tokens", get(auth::tokens).post(auth::new_token))
        .route("/v1/auth/tokens/{id}", delete(auth::revoke_token))
        .route("/v1/auth/approve", post(auth::approve_flow))
        .route("/v1/auth/flow-info", post(auth::flow_info))
        .route("/v1/files", get(native::list))
        .route("/v1/upload-limits", get(native::upload_limits))
        .route("/v1/preview-settings", get(crate::preview_settings::get))
        .route(
            "/v1/admin/preview-settings",
            axum::routing::patch(crate::preview_settings::update),
        )
        .route("/v1/folder-sizes", get(native::folder_sizes))
        .route("/v1/content", get(native::get).put(native::put))
        .route("/v1/media", get(crate::media::get))
        .route("/v1/directories", post(native::directory))
        .route("/v1/move", post(native::move_entry))
        .route("/v1/copy", post(native::copy_entry))
        .route("/v1/trash", get(native::trash).post(native::remove))
        .route("/v1/trash/restore", post(native::restore))
        .route("/v1/trash/{id}", delete(native::purge))
        .route("/v1/quota", get(native::quota))
        .fallback(not_found);
    let mut router = Router::new()
        .route("/healthz", get(health))
        .route("/status.php", get(ocs::status))
        .route("/index.php/204", get(|| async { StatusCode::NO_CONTENT }))
        .route("/index.php/login/v2", post(auth::begin_flow))
        .route("/index.php/login/v2/poll", post(auth::poll_flow))
        .route("/login/v2", post(auth::begin_flow))
        .route("/login/v2/poll", post(auth::poll_flow))
        .route("/remote.php/dav", any(dav::handle))
        .route("/remote.php/dav/", any(dav::handle))
        .route("/remote.php/dav/{*rest}", any(dav::handle))
        .route("/remote.php/webdav", any(dav::handle))
        .route("/remote.php/webdav/", any(dav::handle))
        .route("/remote.php/webdav/{*rest}", any(dav::handle))
        .route("/ocs/v1.php/{*rest}", any(ocs::handle))
        .route("/ocs/v2.php/{*rest}", any(ocs::handle))
        .route(
            "/.well-known/webdav",
            get(|| async { Redirect::temporary("/remote.php/dav/") }),
        )
        .nest("/api", api);
    if let Some(path) = &state.config.web_dir {
        router = router.route_service("/admin", ServeFile::new(path.join("index.html")));
        router = router.route_service("/profile", ServeFile::new(path.join("index.html")));
        router = router.route_service("/access", ServeFile::new(path.join("index.html")));
        router = router.route_service("/s", ServeFile::new(path.join("index.html")));
        router = router.route_service("/shares", ServeFile::new(path.join("index.html")));
        router = router.fallback_service(ServeDir::new(path));
    } else {
        router = router.fallback(not_found);
    }
    router
        .layer(DefaultBodyLimit::max(16384))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            security_headers,
        ))
        .layer(middleware::from_fn(crate::language::request_language))
        .with_state(state)
}

async fn security_headers(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let permit = match state.requests.clone().try_acquire_owned() {
        Ok(permit) => permit,
        Err(_) => {
            return AppError::new(StatusCode::SERVICE_UNAVAILABLE, "Serveur occupé.")
                .into_response();
        }
    };
    if request.uri().to_string().len() > 4096 {
        return StatusCode::URI_TOO_LONG.into_response();
    }
    let path = request.uri().path();
    let login_poll = matches!(path, "/index.php/login/v2/poll" | "/login/v2/poll");
    let credentials = path.starts_with("/remote.php/") || path.starts_with("/ocs/");
    let asset = path.starts_with("/assets/");
    let native_write = path.starts_with("/api/")
        && !matches!(request.method().as_str(), "GET" | "HEAD" | "OPTIONS");
    if native_write && let Err(error) = auth::check_browser_write(&state, request.headers()) {
        return error.into_response();
    }
    let request = if streams_file_upload(&request) {
        request
    } else {
        timed_body(request)
    };
    let mut response = next.run(request).await;
    drop(permit);
    if login_poll {
        tracing::info!(
            event = "nextcloud_login_poll",
            status = response.status().as_u16(),
            "Nextcloud login polling response"
        );
    }
    let unauthorized = response.status() == StatusCode::UNAUTHORIZED;
    let headers = response.headers_mut();
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    headers.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    headers.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    // Only the two pinned Video.js component styles are allowed inline by hash.
    headers.insert(
        "content-security-policy",
        HeaderValue::from_static(include_str!("security-policy.txt").trim()),
    );
    headers.insert(
        "cache-control",
        HeaderValue::from_static(if asset {
            "public, max-age=31536000, immutable"
        } else {
            "no-store"
        }),
    );
    if credentials && unauthorized {
        headers.insert(
            "www-authenticate",
            HeaderValue::from_static("Basic realm=\"LiteCloud\", charset=\"UTF-8\""),
        );
    }
    if state.config.public_url.starts_with("https:") {
        headers.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=15552000"),
        );
    }
    response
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
    default_language: crate::language::Language,
}
async fn server_info(State(state): State<AppState>) -> crate::error::Result<Json<ServerInfo>> {
    let default_language = state
        .db
        .call(|db| crate::language_preferences::default_language(db))
        .await?;
    Ok(Json(ServerInfo {
        name: "LiteCloud",
        version: env!("CARGO_PKG_VERSION"),
        default_language,
    }))
}

async fn not_found() -> Response {
    AppError::new(StatusCode::NOT_FOUND, "route not found").into_response()
}

fn streams_file_upload(request: &Request) -> bool {
    let path = request.uri().path();
    request.method() == "PUT"
        && (path == "/api/v1/content"
            || path.starts_with("/remote.php/dav/")
            || path.starts_with("/remote.php/webdav/"))
}

fn timed_body(request: Request) -> Request {
    use futures_util::StreamExt;
    let (parts, body) = request.into_parts();
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
    let stream =
        futures_util::stream::try_unfold(body.into_data_stream(), move |mut stream| async move {
            let wait = deadline
                .saturating_duration_since(tokio::time::Instant::now())
                .min(std::time::Duration::from_secs(15));
            let next = tokio::time::timeout(wait, stream.next())
                .await
                .map_err(|_| {
                    AppError::new(
                        StatusCode::REQUEST_TIMEOUT,
                        "Lecture de la requête expirée.",
                    )
                })?;
            match next {
                Some(Ok(chunk)) => Ok(Some((chunk, stream))),
                Some(Err(_)) => Err(AppError::bad_request("Requête interrompue.")),
                None => Ok(None),
            }
        });
    Request::from_parts(parts, axum::body::Body::from_stream(stream))
}

#[cfg(test)]
mod tests {
    use super::{Request, streams_file_upload};

    #[test]
    fn test_request_deadline_should_leave_only_file_uploads_on_the_streaming_timeout() {
        for (method, path, streams) in [
            ("PUT", "/api/v1/content?path=photo.png", true),
            ("PUT", "/remote.php/dav/files/alice/photo.png", true),
            ("PUT", "/remote.php/dav/uploads/alice/upload/1", true),
            ("PUT", "/remote.php/webdav/photo.png", true),
            ("PUT", "/api/v1/shares/5", false),
            (
                "PUT",
                "/ocs/v2.php/apps/files_sharing/api/v1/shares/5",
                false,
            ),
            ("MOVE", "/remote.php/dav/uploads/alice/upload/.file", false),
        ] {
            let request = Request::builder()
                .method(method)
                .uri(path)
                .body(axum::body::Body::empty())
                .unwrap();
            assert_eq!(streams_file_upload(&request), streams, "{method} {path}");
        }
    }
}
