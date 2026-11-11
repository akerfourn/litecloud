use std::sync::Arc;

use axum::{
    Json,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;
use zeroize::Zeroizing;

use super::{Record, SELECT, active, read, unavailable};
use crate::{
    auth,
    error::{AppError, Result},
    files,
    security::{digest, verify_password},
    state::AppState,
};

const GRANT_SECONDS: i64 = 3600;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    token: Zeroizing<String>,
    password: Option<Zeroizing<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentQuery {
    etag: String,
    #[serde(default)]
    media: bool,
}

fn by_token(db: &Connection, hash: &str, now: i64) -> Result<Record> {
    let record = db
        .query_row(&format!("{SELECT} AND s.token_hash = ?1"), [hash], read)
        .optional()?
        .ok_or_else(unavailable)?;
    active(&record, now)?;
    Ok(record)
}

fn token_hash(token: &str) -> Result<String> {
    if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(unavailable());
    }
    Ok(digest(token))
}

fn cookie_name(state: &AppState) -> &'static str {
    if state.config.public_url.starts_with("https:") {
        "__Secure-litecloud_share"
    } else {
        "litecloud_share"
    }
}

fn cookie(state: &AppState, id: i64, token: &str) -> HeaderValue {
    let mut value = format!(
        "{}={token}; Path=/api/v1/public-shares/{id}/; HttpOnly; SameSite=Strict; Max-Age={GRANT_SECONDS}",
        cookie_name(state)
    );
    if state.config.public_url.starts_with("https:") {
        value.push_str("; Secure");
    }
    HeaderValue::from_str(&value).expect("generated share credential")
}

fn grant_hash(state: &AppState, headers: &HeaderMap) -> Result<String> {
    let prefix = format!("{}=", cookie_name(state));
    let mut values = headers
        .get_all("cookie")
        .iter()
        .filter_map(|header| header.to_str().ok())
        .flat_map(|header| header.split(';'))
        .filter_map(|value| value.trim().strip_prefix(&prefix));
    let value = values.next().ok_or_else(denied)?;
    if values.next().is_some() {
        return Err(denied());
    }
    token_hash(value).map_err(|_| denied())
}

fn denied() -> AppError {
    AppError::new(
        StatusCode::FORBIDDEN,
        "Rouvrez le lien pour accéder à ce partage.",
    )
}

fn check_block(record: &Record, now: i64) -> Result<()> {
    if record.blocked_until > now {
        return Err(AppError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "Trop de tentatives. Réessayez dans une minute.",
        )
        .retry_after((record.blocked_until - now) as u64));
    }
    Ok(())
}

pub async fn open(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Open>,
) -> Result<Response> {
    auth::check_browser_write(&state, &headers)?;
    state.limit_share_open()?;
    let hash = token_hash(&input.token)?;
    let checked_hash = hash.clone();
    let now = state.now();
    let checked = state
        .db
        .call(move |db| by_token(db, &checked_hash, now))
        .await?;
    if checked.password_hash.is_some() && input.password.is_none() {
        return Ok(Json(json!({"password_required": true})).into_response());
    }
    let mut valid = true;
    let mut password_permit = None;
    if let Some(password_hash) = checked.password_hash {
        check_block_value(checked.blocked_until, state.now())?;
        let password = input
            .password
            .unwrap_or_else(|| Zeroizing::new(String::new()));
        if password.len() > crate::security::MAX_PASSWORD_BYTES {
            return Err(AppError::bad_request("Mot de passe trop long."));
        }
        let permit = state.passwords.clone().try_acquire_owned().map_err(|_| {
            AppError::new(StatusCode::TOO_MANY_REQUESTS, "Réessayez dans un instant.")
        })?;
        let (proof, permit) = verify_password(password, password_hash, permit, None).await?;
        valid = proof.valid;
        password_permit = Some(permit);
    }
    let token = Zeroizing::new(state.random()?);
    let credential = digest(&token);
    let expected_revision = checked.revision;
    let clock = state.secrets.now.clone();
    let guard = Arc::new(state.mutations.clone().lock_owned().await);
    let write_guard = guard.clone();
    let record = state.db.call(move |db| {
        let _guard = write_guard;
        let _permit = password_permit;
        let now = clock();
        let transaction = db.transaction()?;
        let record = by_token(&transaction, &hash, now)?;
        if record.revision != expected_revision { return Err(denied()); }
        check_block(&record, now)?;
        if !valid {
            transaction.execute(
                "UPDATE public_shares SET failed_attempts = CASE WHEN blocked_until > 0 THEN 1 ELSE failed_attempts + 1 END,
                 blocked_until = CASE WHEN blocked_until = 0 AND failed_attempts >= 4 THEN ?1 ELSE 0 END WHERE id = ?2",
                params![now + 60, record.id])?;
            transaction.commit()?;
            return Err(AppError::new(StatusCode::FORBIDDEN, "Mot de passe invalide."));
        }
        transaction.execute("UPDATE public_shares SET failed_attempts = 0, blocked_until = 0 WHERE id = ?1", [record.id])?;
        transaction.execute("DELETE FROM share_grants WHERE expires_at <= ?1", [now])?;
        transaction.execute("DELETE FROM share_grants WHERE share_id = ?1 AND token_hash NOT IN
            (SELECT token_hash FROM share_grants WHERE share_id = ?1 ORDER BY created_at DESC, token_hash DESC LIMIT 31)", [record.id])?;
        let count: i64 = transaction.query_row("SELECT COUNT(*) FROM share_grants", [], |row| row.get(0))?;
        if count >= 2048 { return Err(AppError::new(StatusCode::TOO_MANY_REQUESTS, "Trop de partages ouverts. Réessayez plus tard.")); }
        transaction.execute("INSERT INTO share_grants(token_hash, share_id, expires_at, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![credential, record.id, now + GRANT_SECONDS, now])?;
        transaction.commit()?;
        Ok(record)
    }).await?;
    let mut entry = files::inspect_guarded(&state, &record.user, &record.path, &guard)
        .await
        .map_err(|_| unavailable())?;
    if entry.id != record.entry_id || entry.disk.is_directory {
        return Err(unavailable());
    }
    entry.disk.path = entry.disk.name.clone();
    entry.id = 0;
    entry.shared = false;
    let settings = state
        .db
        .call(|db| crate::preview_settings::read(db))
        .await?;
    let mut response = Json(
        json!({"password_required": false, "id": record.id, "entry": entry, "settings": settings}),
    )
    .into_response();
    response
        .headers_mut()
        .insert("set-cookie", cookie(&state, record.id, &token));
    Ok(response)
}

fn check_block_value(blocked_until: i64, now: i64) -> Result<()> {
    if blocked_until <= now {
        return Ok(());
    }
    Err(AppError::new(
        StatusCode::TOO_MANY_REQUESTS,
        "Trop de tentatives. Réessayez dans une minute.",
    )
    .retry_after((blocked_until - now) as u64))
}

pub async fn content(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(query): Query<ContentQuery>,
    method: Method,
    mut headers: HeaderMap,
) -> Result<Response> {
    let hash = grant_hash(&state, &headers)?;
    let guard = Arc::new(state.mutations.clone().lock_owned().await);
    let now = state.now();
    let record = state.db.call(move |db| {
        let record = db.query_row(&format!("{SELECT} AND s.id = ?1 AND EXISTS
            (SELECT 1 FROM share_grants g WHERE g.share_id = s.id AND g.token_hash = ?2 AND g.expires_at > ?3)"),
            params![id, hash, now], read).optional()?.ok_or_else(denied)?;
        active(&record, now)?;
        Ok(record)
    }).await?;
    if query.etag != record.etag {
        return Err(AppError::new(
            StatusCode::PRECONDITION_FAILED,
            "Le fichier a changé. Rouvrez le partage.",
        ));
    }
    let version =
        HeaderValue::from_str(&format!("\"{}\"", record.etag)).map_err(|_| AppError::internal())?;
    headers.insert("if-match", version);
    let permit = state
        .share_downloads
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            AppError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "Trop de téléchargements publics simultanés.",
            )
        })?;
    let media = if query.media {
        Some(crate::media::media_type(&record.path).ok_or_else(|| {
            AppError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Format non pris en charge.",
            )
        })?)
    } else {
        None
    };
    let mut response = files::download_guarded(
        &state,
        &record.user,
        &record.path,
        &headers,
        method == Method::HEAD,
        guard,
    )
    .await?;
    if let Some(media) = media {
        response
            .headers_mut()
            .insert("content-type", HeaderValue::from_static(media));
        response
            .headers_mut()
            .insert("content-disposition", HeaderValue::from_static("inline"));
    }
    let (parts, body) = response.into_parts();
    let stream = body.into_data_stream().map(move |chunk| {
        // Keep public streams bounded until completion or client disconnection.
        let _ = &permit;
        chunk
    });
    Ok(Response::from_parts(parts, Body::from_stream(stream)))
}
