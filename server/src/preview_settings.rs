use axum::{Json, extract::State, http::HeaderMap};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::{
    admin, auth,
    error::{AppError, Result},
    state::AppState,
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewSettings {
    image_auto_bytes: u64,
    pdf_auto_bytes: u64,
    text_auto_bytes: u64,
}

pub(crate) fn read(db: &Connection) -> Result<PreviewSettings> {
    Ok(db.query_row(
        "SELECT image_auto_bytes, pdf_auto_bytes, text_auto_bytes FROM preview_settings WHERE id = 1",
        [], |row| Ok(PreviewSettings {
            image_auto_bytes: row.get::<_, i64>(0)? as u64,
            pdf_auto_bytes: row.get::<_, i64>(1)? as u64,
            text_auto_bytes: row.get::<_, i64>(2)? as u64,
        }),
    )?)
}

pub async fn get(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<PreviewSettings>> {
    auth::browser_identity(&state, &headers, false).await?;
    Ok(Json(state.db.call(|db| read(db)).await?))
}

pub async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<PreviewSettings>,
) -> Result<Json<PreviewSettings>> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    if input.image_auto_bytes > 100 * 1024 * 1024
        || input.pdf_auto_bytes > 100 * 1024 * 1024
        || input.text_auto_bytes > 4 * 1024 * 1024
    {
        return Err(AppError::bad_request(
            "Seuil d'aperçu automatique invalide.",
        ));
    }
    let now = state.now();
    let code = admin::confirmation_code(&headers)?;
    let key = state.mfa_key.clone();
    state
        .db
        .call(move |db| {
            crate::mfa::confirmed_admin_action(db, &key, &identity, &code, now, |transaction| {
                transaction.execute(
                    "UPDATE preview_settings SET image_auto_bytes = ?1, pdf_auto_bytes = ?2,
             text_auto_bytes = ?3 WHERE id = 1",
                    params![
                        input.image_auto_bytes as i64,
                        input.pdf_auto_bytes as i64,
                        input.text_auto_bytes as i64
                    ],
                )?;
                Ok(Json(input))
            })
        })
        .await
}
