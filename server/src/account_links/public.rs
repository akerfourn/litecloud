use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use rusqlite::params;
use serde::Deserialize;
use zeroize::Zeroizing;

use super::{Link, Purpose, invalid, lookup};
use crate::{
    auth,
    error::{AppError, Result},
    mfa,
    security::{digest, hash_password, validate_password},
    state::AppState,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TokenProof {
    token: Zeroizing<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptProof {
    token: Zeroizing<String>,
    password: Zeroizing<String>,
    code: Option<Zeroizing<String>>,
}

fn token_hash(token: &str) -> Result<String> {
    if token.len() != 64 || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    Ok(digest(token))
}

pub async fn inspect(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<TokenProof>,
) -> Result<Json<Link>> {
    auth::check_browser_write(&state, &headers)?;
    state.limit_login()?;
    let hash = token_hash(&input.token)?;
    let now = state.now();
    Ok(Json(state.db.call(move |db| lookup(db, &hash, now)).await?))
}

pub async fn accept(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AcceptProof>,
) -> Result<StatusCode> {
    auth::check_browser_write(&state, &headers)?;
    state.limit_login()?;
    validate_password(&input.password)?;
    let hash = token_hash(&input.token)?;
    let checked_hash = hash.clone();
    let now = state.now();
    state
        .db
        .call(move |db| lookup(db, &checked_hash, now))
        .await?;
    let permit =
        state.passwords.clone().try_acquire_owned().map_err(|_| {
            AppError::new(StatusCode::TOO_MANY_REQUESTS, "Réessayez dans un instant.")
        })?;
    let salt = state.random()?;
    let (password_hash, permit) = tokio::task::spawn_blocking(move || {
        let hash = hash_password(&input.password, &salt)?;
        Ok::<_, AppError>((hash, permit))
    })
    .await??;
    let id = state.random()?;
    let storage = state.storage.clone();
    let key = state.mfa_key.clone();
    let clock = state.secrets.now.clone();
    state
        .db
        .call(move |db| {
            let _permit = permit;
            let now = clock();
            let transaction = db.transaction()?;
            let link = lookup(&transaction, &hash, now)?;
            if let Some(user_id) = &link.user_id {
                if link.second_factor_required {
                    let code = input
                        .code
                        .as_ref()
                        .map(|value| value.as_str())
                        .unwrap_or("");
                    if let Err(error) =
                        mfa::confirm_recovery(&transaction, &key, user_id, code, now)
                    {
                        transaction.commit()?;
                        return Err(error);
                    }
                }
                transaction.execute(
                    "UPDATE users SET password_hash = ?1 WHERE id = ?2 AND enabled = 1",
                    params![password_hash, user_id],
                )?;
                auth::revoke_user_access(&transaction, user_id)?;
            } else {
                if link.purpose != Purpose::Invite {
                    return Err(invalid());
                }
                storage.provision(&id)?;
                transaction.execute(
                    "INSERT INTO users(id, username, password_hash, quota, created_at)
                VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, link.username, password_hash, link.quota as i64, now],
                )?;
            }
            transaction.execute("DELETE FROM account_links WHERE id = ?1", [link.id])?;
            transaction.commit()?;
            Ok(())
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
