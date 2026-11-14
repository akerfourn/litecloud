use axum::{
    Json,
    body::Body,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::Response,
};
use serde::{Deserialize, Serialize};

use crate::{
    auth::browser_identity,
    error::Result,
    files::{self, Mutation},
    state::AppState,
};

#[derive(Default, Deserialize)]
pub struct FileQuery {
    #[serde(default)]
    pub path: String,
}

#[derive(Serialize)]
pub struct UploadLimits {
    max_file_bytes: u64,
    max_chunks: usize,
}

pub async fn upload_limits(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<UploadLimits>> {
    browser_identity(&state, &headers, false).await?;
    Ok(Json(UploadLimits {
        max_file_bytes: state.config.max_upload_bytes,
        max_chunks: crate::chunks::MAX_CHUNKS,
    }))
}

#[derive(Deserialize)]
pub struct FileInput {
    path: String,
}
#[derive(Deserialize)]
pub struct MoveInput {
    from: String,
    to: String,
    #[serde(default)]
    overwrite: bool,
}
#[derive(Deserialize)]
pub struct RestoreInput {
    id: String,
}

pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<FileQuery>,
) -> Result<Json<Vec<files::Entry>>> {
    let user = browser_identity(&state, &headers, false).await?.user;
    Ok(Json(files::list(&state, &user, &query.path).await?))
}

pub async fn get(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<FileQuery>,
) -> Result<Response> {
    let user = browser_identity(&state, &headers, false).await?.user;
    files::download(&state, &user, &query.path, &headers, false).await
}

pub async fn folder_sizes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<FileQuery>,
) -> Result<Json<Vec<crate::folder_sizes::FolderSize>>> {
    let user = browser_identity(&state, &headers, false).await?.user;
    Ok(Json(
        crate::folder_sizes::list(&state, &user, &query.path).await?,
    ))
}

pub async fn put(
    State(state): State<AppState>,
    Query(query): Query<FileQuery>,
    headers: HeaderMap,
    body: Body,
) -> Result<(StatusCode, Json<files::Entry>)> {
    let user = browser_identity(&state, &headers, true).await?.user;
    let (entry, created) = files::upload(&state, &user, &query.path, headers, body).await?;
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, Json(entry)))
}

pub async fn directory(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<FileInput>,
) -> Result<StatusCode> {
    let user = browser_identity(&state, &headers, true).await?.user;
    files::mutate(&state, &user, Mutation::Directory(input.path), headers).await?;
    Ok(StatusCode::CREATED)
}

pub async fn move_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<MoveInput>,
) -> Result<StatusCode> {
    let user = browser_identity(&state, &headers, true).await?.user;
    files::mutate(
        &state,
        &user,
        Mutation::Move {
            from: input.from,
            to: input.to,
            overwrite: input.overwrite,
        },
        headers,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn copy_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<MoveInput>,
) -> Result<StatusCode> {
    let user = browser_identity(&state, &headers, true).await?.user;
    files::mutate(
        &state,
        &user,
        Mutation::Copy {
            from: input.from,
            to: input.to,
            overwrite: input.overwrite,
        },
        headers,
    )
    .await?;
    Ok(StatusCode::CREATED)
}

pub async fn trash(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::storage::TrashEntry>>> {
    let user = browser_identity(&state, &headers, false).await?.user;
    Ok(Json(files::trash(&state, &user).await?))
}

pub async fn remove(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<FileInput>,
) -> Result<StatusCode> {
    let user = browser_identity(&state, &headers, true).await?.user;
    files::mutate(&state, &user, Mutation::Trash(input.path), headers).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn restore(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<RestoreInput>,
) -> Result<StatusCode> {
    let user = browser_identity(&state, &headers, true).await?.user;
    files::mutate(&state, &user, Mutation::Restore(input.id), headers).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct Quota {
    quota: u64,
    #[serde(flatten)]
    usage: crate::storage_usage::Snapshot,
}

pub async fn quota(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Quota>> {
    let user = browser_identity(&state, &headers, false).await?.user;
    Ok(Json(Quota {
        quota: user.quota,
        usage: crate::storage_usage::get(&state, &user).await?,
    }))
}

pub async fn purge(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<StatusCode> {
    let user = browser_identity(&state, &headers, true).await?.user;
    files::mutate(&state, &user, Mutation::Purge(id), headers).await?;
    Ok(StatusCode::NO_CONTENT)
}
