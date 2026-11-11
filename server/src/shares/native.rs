use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;

use super::{Create, Share, Update};
use crate::{auth, error::Result, state::AppState};

#[derive(Deserialize)]
pub struct Filter {
    path: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(filter): Query<Filter>,
) -> Result<Json<Vec<Share>>> {
    let identity = auth::browser_identity(&state, &headers, false).await?;
    Ok(Json(super::list(&state, &identity, filter.path).await?))
}

pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Create>,
) -> Result<(StatusCode, Json<Share>)> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    Ok((
        StatusCode::CREATED,
        Json(super::create(&state, &identity, input, &headers).await?),
    ))
}

pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(input): Json<Update>,
) -> Result<Json<Share>> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    Ok(Json(super::update(&state, &identity, id, input).await?))
}

pub async fn revoke(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<StatusCode> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    super::revoke(&state, &identity, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
