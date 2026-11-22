use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::{
    admin, auth,
    error::{AppError, Result},
    language::Language,
    mfa,
    state::AppState,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AccountLanguage {
    #[serde(deserialize_with = "Deserialize::deserialize")]
    preferred_language: Option<Language>,
}

pub(crate) async fn update_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AccountLanguage>,
) -> Result<StatusCode> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    let now = state.now();
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            auth::require_current_identity(&transaction, &identity, now)?;
            transaction.execute(
                "UPDATE users SET preferred_language = ?1 WHERE id = ?2",
                params![
                    input.preferred_language.map(Language::code),
                    identity.user.id
                ],
            )?;
            transaction.commit()?;
            Ok(StatusCode::NO_CONTENT)
        })
        .await
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InstanceLanguage {
    default_language: Language,
}

pub(crate) fn default_language(db: &Connection) -> Result<Language> {
    let code: String = db.query_row(
        "SELECT default_language FROM instance_settings WHERE id = 1",
        [],
        |row| row.get(0),
    )?;
    Language::from_code(&code).ok_or_else(AppError::internal)
}

pub(crate) async fn update_instance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<InstanceLanguage>,
) -> Result<Json<InstanceLanguage>> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    let code = admin::confirmation_code(&headers)?;
    let now = state.now();
    let key = state.mfa_key.clone();
    state
        .db
        .call(move |db| {
            mfa::confirmed_admin_action(db, &key, &identity, &code, now, |transaction| {
                transaction.execute(
                    "UPDATE instance_settings SET default_language = ?1 WHERE id = 1",
                    [input.default_language.code()],
                )?;
                Ok(Json(input))
            })
        })
        .await
}
