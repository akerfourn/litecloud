use crate::{
    auth,
    database::read_user,
    error::{AppError, Result},
    security::validate_username,
    state::AppState,
    storage_usage,
};
use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub(crate) fn confirmation_code(headers: &HeaderMap) -> Result<Zeroizing<String>> {
    let mut values = headers.get_all("x-litecloud-admin-code").iter();
    let code = values.next().and_then(|value| value.to_str().ok());
    if values.next().is_some() {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "Indiquez un seul code 2FA.",
        ));
    }
    let Some(code) =
        code.filter(|code| code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit()))
    else {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "Confirmez cette modification avec le code à 6 chiffres de votre application 2FA.",
        ));
    };
    Ok(Zeroizing::new(code.to_owned()))
}

pub(crate) fn require_admin(db: &Connection, identity: &auth::Identity, now: i64) -> Result<()> {
    let allowed: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM users u JOIN sessions s ON s.user_id = u.id
         JOIN totp_credentials t ON t.user_id = u.id WHERE u.id = ?1 AND s.token_hash = ?2
         AND u.enabled = 1 AND u.is_admin = 1 AND s.mfa_verified = 1 AND s.expires_at > ?3)",
        params![identity.user.id, identity.session, now],
        |row| row.get(0),
    )?;
    if !allowed {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "L'administration exige un compte administrateur et une connexion avec 2FA.",
        ));
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Account {
    #[serde(skip)]
    user_id: String,
    username: String,
    quota: u64,
    enabled: bool,
    is_admin: bool,
    two_factor_enabled: bool,
    usage: storage_usage::Snapshot,
}

pub async fn users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Account>>> {
    let identity = auth::browser_identity(&state, &headers, false).await?;
    let now = state.now();
    state
        .db
        .call(move |db| {
            require_admin(db, &identity, now)?;
            let mut statement = db.prepare(
                "SELECT username, quota, enabled, is_admin,
                 EXISTS(SELECT 1 FROM totp_credentials WHERE user_id = users.id), id
                 FROM users ORDER BY username LIMIT 1001",
            )?;
            let mut accounts = statement
                .query_map([], |row| {
                    Ok(Account {
                        username: row.get(0)?,
                        quota: row.get::<_, i64>(1)? as u64,
                        enabled: row.get(2)?,
                        is_admin: row.get(3)?,
                        two_factor_enabled: row.get(4)?,
                        user_id: row.get(5)?,
                        usage: storage_usage::Snapshot::pending(),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if accounts.len() > 1000 {
                return Err(AppError::bad_request(
                    "Cette interface est limitée à 1000 comptes.",
                ));
            }
            for account in &mut accounts {
                account.usage = storage_usage::read(db, &account.user_id)?;
            }
            Ok(Json(accounts))
        })
        .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quota {
    quota: u64,
}

pub async fn usage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(username): Path<String>,
) -> Result<Json<storage_usage::Snapshot>> {
    let identity = auth::browser_identity(&state, &headers, false).await?;
    validate_username(&username)?;
    let checked = identity.clone();
    let now = state.now();
    let user = state
        .db
        .call(move |db| {
            require_admin(db, &checked, now)?;
            db.query_row(
                "SELECT id, username, quota FROM users WHERE username = ?1",
                [username],
                read_user,
            )
            .optional()?
            .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "Utilisateur introuvable."))
        })
        .await?;
    let usage = storage_usage::get(&state, &user).await?;
    let now = state.now();
    state
        .db
        .call(move |db| require_admin(db, &identity, now))
        .await?;
    Ok(Json(usage))
}

pub async fn quota(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(username): Path<String>,
    Json(input): Json<Quota>,
) -> Result<StatusCode> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    validate_username(&username)?;
    if input.quota == 0 || input.quota > i64::MAX as u64 {
        return Err(AppError::bad_request("Quota invalide."));
    }
    let now = state.now();
    let code = confirmation_code(&headers)?;
    let key = state.mfa_key.clone();
    state
        .db
        .call(move |db| {
            crate::mfa::confirmed_admin_action(db, &key, &identity, &code, now, |transaction| {
                let changed = transaction.execute(
                    "UPDATE users SET quota = ?1 WHERE username = ?2",
                    params![input.quota as i64, username],
                )?;
                if changed != 1 {
                    return Err(AppError::new(
                        StatusCode::NOT_FOUND,
                        "Utilisateur introuvable.",
                    ));
                }
                Ok(())
            })
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) fn set_role(db: &mut Connection, username: &str, enabled: bool) -> Result<()> {
    let transaction = db.transaction()?;
    let id: String = transaction
        .query_row(
            "SELECT id FROM users WHERE username = ?1",
            [username],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::bad_request("Utilisateur introuvable."))?;
    transaction.execute(
        "UPDATE users SET is_admin = ?1 WHERE id = ?2",
        params![enabled, id],
    )?;
    transaction.execute(
        "DELETE FROM account_links WHERE user_id = ?1 OR issuer_id = ?1",
        [&id],
    )?;
    transaction.execute("DELETE FROM sessions WHERE user_id = ?1", [&id])?;
    transaction.execute("DELETE FROM login_challenges WHERE user_id = ?1", [&id])?;
    transaction.execute("DELETE FROM login_flows WHERE user_id = ?1", [&id])?;
    transaction.commit()?;
    Ok(())
}
