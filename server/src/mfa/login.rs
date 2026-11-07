use crate::{
    auth,
    database::read_user,
    error::{AppError, Result},
    security::digest,
    state::AppState,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Response,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use zeroize::Zeroizing;

pub(crate) fn challenge(db: &Connection, user: &str, hash: &str, now: i64) -> Result<()> {
    db.execute(
        "DELETE FROM login_challenges WHERE expires_at <= ?1 OR user_id = ?2",
        params![now, user],
    )?;
    let count: i64 = db.query_row("SELECT COUNT(*) FROM login_challenges", [], |row| {
        row.get(0)
    })?;
    if count >= 100 {
        return Err(AppError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "Trop de connexions en attente.",
        ));
    }
    db.execute(
        "INSERT INTO login_challenges(token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
        params![hash, user, now + 300],
    )?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChallengeProof {
    challenge: Zeroizing<String>,
    code: Zeroizing<String>,
}

pub async fn complete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ChallengeProof>,
) -> Result<Response> {
    auth::check_browser_write(&state, &headers)?;
    state.limit_login()?;
    if input.challenge.len() != 64 || input.code.len() > 64 {
        return Err(AppError::unauthorized());
    }
    let hash = digest(&input.challenge);
    let token = Zeroizing::new(state.random()?);
    let session_hash = digest(&token);
    let now = state.now();
    let key = state.mfa_key.clone();
    let (check, user) = state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            let user = transaction
                .query_row(
                    "SELECT u.id, u.username, u.quota FROM users u
                     JOIN login_challenges c ON c.user_id = u.id
                     WHERE c.token_hash = ?1 AND c.expires_at > ?2
                     AND c.attempts < 5 AND u.enabled = 1",
                    params![hash, now],
                    read_user,
                )
                .optional()?;
            let Some(user) = user else {
                return Ok((super::Check::Rejected, None));
            };
            transaction.execute(
                "UPDATE login_challenges SET attempts = attempts + 1 WHERE token_hash = ?1",
                [&hash],
            )?;
            let check = super::verify(&transaction, &key, &user.id, &input.code, now)?;
            if !matches!(check, super::Check::Accepted) {
                transaction.commit()?;
                return Ok((check, None));
            }
            transaction.execute(
                "DELETE FROM login_challenges WHERE user_id = ?1",
                [&user.id],
            )?;
            transaction.execute("DELETE FROM sessions WHERE expires_at <= ?1", [now])?;
            transaction.execute(
                "DELETE FROM sessions WHERE user_id = ?1 AND token_hash NOT IN
                 (SELECT token_hash FROM sessions WHERE user_id = ?1
                  ORDER BY expires_at DESC LIMIT 7)",
                [&user.id],
            )?;
            transaction.execute(
                "INSERT INTO sessions(token_hash, user_id, expires_at, mfa_verified)
                 VALUES (?1, ?2, ?3, 1)",
                params![session_hash, user.id, now + 86400],
            )?;
            transaction.commit()?;
            Ok((check, Some(user)))
        })
        .await?;
    check.require()?;
    auth::session_response(&state, user.ok_or_else(AppError::unauthorized)?, &token).await
}
