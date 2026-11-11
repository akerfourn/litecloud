use axum::{
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::Response,
};
use serde::Deserialize;

use crate::{
    auth,
    error::{AppError, Result},
    files,
    state::AppState,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaQuery {
    path: String,
    etag: String,
}

pub(crate) fn media_type(path: &str) -> Option<&'static str> {
    let name = path.rsplit('/').next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    if stem.is_empty() {
        return None;
    }
    let extension = extension.to_ascii_lowercase();
    match extension.as_str() {
        "mp4" | "m4v" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        "mov" => Some("video/quicktime"),
        "ogv" => Some("video/ogg"),
        "mkv" => Some("video/x-matroska"),
        "avi" => Some("video/x-msvideo"),
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "ogg" | "oga" | "opus" => Some("audio/ogg"),
        "flac" => Some("audio/flac"),
        "m4a" => Some("audio/mp4"),
        "aac" => Some("audio/aac"),
        "weba" => Some("audio/webm"),
        _ => None,
    }
}

pub async fn get(
    State(state): State<AppState>,
    mut headers: HeaderMap,
    Query(query): Query<MediaQuery>,
) -> Result<Response> {
    let user = auth::browser_identity(&state, &headers, false).await?.user;
    let content_type = media_type(&query.path).ok_or_else(|| {
        AppError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Ce fichier n'est pas un média pris en charge.",
        )
    })?;
    // Native media elements cannot set If-Match: pin every range through the URL.
    if query.etag.is_empty()
        || query.etag.len() > 128
        || !query.etag.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(AppError::bad_request("Version du média invalide."));
    }
    let etag = HeaderValue::from_str(&format!("\"{}\"", query.etag))
        .map_err(|_| AppError::bad_request("Version du média invalide."))?;
    headers.insert("if-match", etag);
    let mut response = files::download(&state, &user, &query.path, &headers, false).await?;
    response
        .headers_mut()
        .insert("content-type", HeaderValue::from_static(content_type));
    response
        .headers_mut()
        .insert("content-disposition", HeaderValue::from_static("inline"));
    Ok(response)
}
