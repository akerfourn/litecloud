use std::sync::Arc;

use axum::http::{HeaderMap, StatusCode};
use rusqlite::params;
use tokio::sync::OwnedSemaphorePermit;
use zeroize::Zeroizing;

use super::{Create, Record, SELECT, Share, Update, lookup, missing, read, validate_period};
use crate::{
    auth::Identity,
    error::{AppError, Result},
    files,
    security::{digest, hash_password, hex},
    state::AppState,
};

pub(super) fn check_actor(db: &rusqlite::Connection, identity: &Identity, now: i64) -> Result<()> {
    let valid: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM users u WHERE u.id = ?1 AND u.enabled = 1 AND
         ((?2 IS NOT NULL AND EXISTS(SELECT 1 FROM sessions s WHERE s.user_id = u.id
           AND s.token_hash = ?2 AND s.expires_at > ?3 AND (s.mfa_verified = 1 OR NOT EXISTS
             (SELECT 1 FROM totp_credentials WHERE user_id = u.id))))
          OR (?4 IS NOT NULL AND EXISTS(SELECT 1 FROM app_tokens t WHERE t.user_id = u.id AND t.token_hash = ?4))))",
        params![identity.user.id, identity.session, now, identity.app_token], |row| row.get(0))?;
    if !valid {
        return Err(AppError::unauthorized());
    }
    Ok(())
}

async fn password_hash(
    state: &AppState,
    password: Option<Zeroizing<String>>,
) -> Result<(Option<String>, Option<OwnedSemaphorePermit>)> {
    let Some(password) = password.filter(|value| !value.is_empty()) else {
        return Ok((None, None));
    };
    crate::security::validate_password(&password)?;
    let permit =
        state.passwords.clone().try_acquire_owned().map_err(|_| {
            AppError::new(StatusCode::TOO_MANY_REQUESTS, "Réessayez dans un instant.")
        })?;
    let salt = state.random()?;
    tokio::task::spawn_blocking(move || Ok((Some(hash_password(&password, &salt)?), Some(permit))))
        .await?
}

pub async fn list(
    state: &AppState,
    identity: &Identity,
    path: Option<String>,
) -> Result<Vec<Share>> {
    let uid = identity.user.id.clone();
    let actor = identity.clone();
    let clock = state.secrets.now.clone();
    let records = state.db.call(move |db| {
        check_actor(db, &actor, clock())?;
        let mut statement = db.prepare(&format!(
            "{SELECT} AND s.user_id = ?1 AND (?2 IS NULL OR e.path = ?2) ORDER BY s.created_at DESC, s.id DESC"))?;
        Ok(statement.query_map(params![uid, path], read)?.collect::<rusqlite::Result<Vec<Record>>>()?)
    }).await?;
    records
        .into_iter()
        .map(|record| record.view(state))
        .collect()
}

pub async fn create(
    state: &AppState,
    identity: &Identity,
    input: Create,
    headers: &HeaderMap,
) -> Result<Share> {
    let user = &identity.user;
    validate_period(input.starts_at, input.expires_at)?;
    crate::paths::validate_path(&input.path, false)?;
    let (hash, permit) = password_hash(state, input.password).await?;
    let guard = Arc::new(state.mutations.clone().lock_owned().await);
    let entry = files::inspect_guarded(state, user, &input.path, &guard).await?;
    if entry.disk.is_directory {
        return Err(AppError::bad_request(
            "Le partage public est disponible pour les fichiers uniquement.",
        ));
    }
    files::match_condition(headers, Some(&entry))?;
    let secret = crate::mfa::crypto::random_bytes(&state.secrets)?;
    let token_hash = digest(&hex(&secret));
    let uid = user.id.clone();
    let context = format!("{uid}:{token_hash}");
    let encrypted = state
        .mfa_key
        .encrypt_share(&context, &secret, &state.secrets)?;
    let actor = identity.clone();
    let clock = state.secrets.now.clone();
    let record = state.db.call(move |db| {
        let _guard = guard;
        let _permit = permit;
        let transaction = db.transaction()?;
        let now = clock();
        check_actor(&transaction, &actor, now)?;
        let count: i64 = transaction.query_row("SELECT COUNT(*) FROM public_shares WHERE user_id = ?1", [&uid], |row| row.get(0))?;
        if count >= 1000 { return Err(AppError::bad_request("Limite de 1 000 liens de partage atteinte.")); }
        transaction.execute(
            "INSERT INTO public_shares(user_id, entry_id, token_hash, token_secret, password_hash, starts_at, expires_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![uid, entry.id, token_hash, encrypted, hash, input.starts_at, input.expires_at, now])?;
        let record = lookup(&transaction, transaction.last_insert_rowid(), &uid)?;
        transaction.commit()?;
        Ok(record)
    }).await?;
    record.view(state)
}

pub async fn update(
    state: &AppState,
    identity: &Identity,
    id: i64,
    input: Update,
) -> Result<Share> {
    validate_period(input.starts_at, input.expires_at)?;
    let uid = identity.user.id.clone();
    let checked = uid.clone();
    state.db.call(move |db| lookup(db, id, &checked)).await?;
    let change_password = input.password.is_some();
    let (hash, permit) = password_hash(state, input.password).await?;
    let guard = state.mutations.clone().lock_owned().await;
    let actor = identity.clone();
    let clock = state.secrets.now.clone();
    let record = state.db.call(move |db| {
        let _guard = guard;
        let _permit = permit;
        let transaction = db.transaction()?;
        check_actor(&transaction, &actor, clock())?;
        lookup(&transaction, id, &uid)?;
        transaction.execute(
            "UPDATE public_shares SET starts_at = ?1, expires_at = ?2,
             password_hash = CASE WHEN ?3 THEN ?4 ELSE password_hash END,
             revision = revision + 1, failed_attempts = 0, blocked_until = 0 WHERE id = ?5 AND user_id = ?6",
            params![input.starts_at, input.expires_at, change_password, hash, id, uid])?;
        transaction.execute("DELETE FROM share_grants WHERE share_id = ?1", [id])?;
        let record = lookup(&transaction, id, &uid)?;
        transaction.commit()?;
        Ok(record)
    }).await?;
    record.view(state)
}

pub async fn revoke(state: &AppState, identity: &Identity, id: i64) -> Result<()> {
    let uid = identity.user.id.clone();
    let actor = identity.clone();
    let clock = state.secrets.now.clone();
    let guard = state.mutations.clone().lock_owned().await;
    state
        .db
        .call(move |db| {
            let _guard = guard;
            let transaction = db.transaction()?;
            check_actor(&transaction, &actor, clock())?;
            if transaction.execute(
                "DELETE FROM public_shares WHERE id = ?1 AND user_id = ?2",
                params![id, uid],
            )? == 0
            {
                return Err(missing());
            }
            transaction.commit()?;
            Ok(())
        })
        .await
}
