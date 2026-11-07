use super::{
    CodeProof, DisableProof, PasswordProof, authenticator, codes, crypto, password, step,
    valid_session, verify,
};
use crate::{
    auth,
    error::{AppError, Result},
    state::AppState,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use zeroize::Zeroizing;

#[derive(Serialize)]
pub struct Setup {
    secret: Zeroizing<String>,
    otpauth_url: Zeroizing<String>,
    expires_in: u64,
}

#[derive(Serialize)]
pub struct RecoveryCodes {
    recovery_codes: Vec<Zeroizing<String>>,
}

pub async fn begin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<PasswordProof>,
) -> Result<Json<Setup>> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    let hash = password(&state, identity.user.username.clone(), input.password).await?;
    let raw = crypto::random_bytes(&state.secrets)?;
    let host = url::Url::parse(&state.config.public_url).map_err(|_| AppError::internal())?;
    let account = format!(
        "{}@{}",
        identity.user.username,
        host.host_str().unwrap_or("LiteCloud").replace(':', "-")
    );
    let totp = authenticator(&raw, &account)?;
    let url = Zeroizing::new(totp.to_url().map_err(|_| AppError::internal())?);
    let secret = Zeroizing::new(totp.secret().to_base32());
    let encrypted = state
        .mfa_key
        .encrypt(&identity.user.id, &raw, &state.secrets)?;
    let now = state.now();
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            valid_session(&transaction, &identity, Some(&hash), now)?;
            let enabled: bool = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM totp_credentials WHERE user_id = ?1)",
                [&identity.user.id],
                |row| row.get(0),
            )?;
            if enabled {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "Le 2FA est déjà activé.",
                ));
            }
            transaction.execute("DELETE FROM totp_setups WHERE expires_at <= ?1", [now])?;
            transaction.execute(
                "INSERT INTO totp_setups(user_id, session_hash, secret, expires_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(user_id) DO UPDATE SET session_hash = excluded.session_hash,
                 secret = excluded.secret, expires_at = excluded.expires_at, attempts = 0",
                params![identity.user.id, identity.session, encrypted, now + 600],
            )?;
            transaction.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(Setup {
        secret,
        otpauth_url: url,
        expires_in: 600,
    }))
}

pub async fn confirm(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CodeProof>,
) -> Result<Response> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    state.limit_login()?;
    let now = state.now();
    let key = state.mfa_key.clone();
    let secrets = state.secrets.clone();
    let token = Zeroizing::new(state.random()?);
    let session_hash = crate::security::digest(&token);
    let codes = state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            valid_session(&transaction, &identity, None, now)?;
            let encrypted: Option<String> = transaction
                .query_row(
                    "SELECT secret FROM totp_setups WHERE user_id = ?1 AND session_hash = ?2
                     AND expires_at > ?3 AND attempts < 5",
                    params![identity.user.id, identity.session, now],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(encrypted) = encrypted else {
                return Err(AppError::bad_request(
                    "Configuration expirée ou trop de tentatives. Recommencez.",
                ));
            };
            transaction.execute(
                "UPDATE totp_setups SET attempts = attempts + 1 WHERE user_id = ?1",
                [&identity.user.id],
            )?;
            let raw = key.decrypt(&identity.user.id, &encrypted)?;
            let Some(counter) = step(&raw, &input.code, now)? else {
                transaction.commit()?;
                return Ok(None);
            };
            transaction.execute(
                "INSERT INTO totp_credentials(user_id, secret, last_step) VALUES (?1, ?2, ?3)",
                params![identity.user.id, encrypted, counter],
            )?;
            let codes = codes::create(&transaction, &identity.user.id, &secrets)?;
            auth::revoke_user_access(&transaction, &identity.user.id)?;
            transaction.execute(
                "INSERT INTO sessions(token_hash, user_id, expires_at, mfa_verified)
                 VALUES (?1, ?2, ?3, 1)",
                params![session_hash, identity.user.id, now + 86400],
            )?;
            transaction.commit()?;
            Ok(Some(codes))
        })
        .await?
        .ok_or_else(|| AppError::bad_request("Code invalide. Le 2FA n'est pas encore activé."))?;
    let mut response = Json(RecoveryCodes {
        recovery_codes: codes,
    })
    .into_response();
    response
        .headers_mut()
        .insert("set-cookie", auth::session_cookie(&state, &token, 86400));
    Ok(response)
}

pub async fn disable(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<DisableProof>,
) -> Result<Response> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    let hash = password(&state, identity.user.username.clone(), input.password).await?;
    let key = state.mfa_key.clone();
    let now = state.now();
    let check = state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            valid_session(&transaction, &identity, Some(&hash), now)?;
            let check = verify(&transaction, &key, &identity.user.id, &input.code, now)?;
            if matches!(check, super::Check::Accepted) {
                transaction.execute(
                    "DELETE FROM totp_credentials WHERE user_id = ?1",
                    [&identity.user.id],
                )?;
                transaction.execute(
                    "DELETE FROM recovery_codes WHERE user_id = ?1",
                    [&identity.user.id],
                )?;
                auth::revoke_user_access(&transaction, &identity.user.id)?;
            }
            transaction.commit()?;
            Ok(check)
        })
        .await?;
    check.require_session()?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert("set-cookie", auth::session_cookie(&state, "", 0));
    Ok(response)
}

pub async fn cancel(State(state): State<AppState>, headers: HeaderMap) -> Result<StatusCode> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    state
        .db
        .call(move |db| {
            db.execute(
                "DELETE FROM totp_setups WHERE user_id = ?1 AND session_hash = ?2",
                params![identity.user.id, identity.session],
            )?;
            Ok(())
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
