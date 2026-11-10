use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use totp_rs::{Algorithm, Builder, Totp};
use zeroize::Zeroizing;

use crate::{
    auth,
    error::{AppError, Result},
    security::verify_password,
    state::AppState,
};

mod codes;
pub(crate) mod crypto;
mod enrollment;
mod login;
#[cfg(test)]
mod tests;

pub use enrollment::{begin, cancel, confirm, disable};
pub(crate) use login::challenge;
pub use login::complete;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordProof {
    password: Zeroizing<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeProof {
    code: Zeroizing<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisableProof {
    password: Zeroizing<String>,
    code: Zeroizing<String>,
}

#[derive(Serialize)]
pub struct Status {
    enabled: bool,
    recovery_codes_remaining: i64,
}

pub async fn status(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Status>> {
    let identity = auth::browser_identity(&state, &headers, false).await?;
    state
        .db
        .call(move |db| {
            Ok(Json(db.query_row(
                "SELECT EXISTS(SELECT 1 FROM totp_credentials WHERE user_id = ?1),
             (SELECT COUNT(*) FROM recovery_codes WHERE user_id = ?1)",
                [identity.user.id],
                |row| {
                    Ok(Status {
                        enabled: row.get(0)?,
                        recovery_codes_remaining: row.get(1)?,
                    })
                },
            )?))
        })
        .await
}

pub(crate) fn authenticator(secret: &[u8], account: &str) -> Result<Totp> {
    Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_step_duration(30)
        .with_skew(1)
        .with_secret(secret.to_vec())
        .with_issuer(Some("LiteCloud"))
        .with_account_name(account)
        .build()
        .map_err(|_| AppError::internal())
}

fn step(secret: &[u8], code: &str, now: i64) -> Result<Option<i64>> {
    if now < 0 || code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(None);
    }
    Ok(authenticator(secret, "LiteCloud")?
        .check(code, now as u64)
        .map(|step| step as i64))
}

enum Check {
    Accepted,
    Rejected,
    Throttled,
}

impl Check {
    fn require_session(self) -> Result<()> {
        if matches!(self, Self::Rejected) {
            return Err(AppError::new(
                StatusCode::FORBIDDEN,
                "Code invalide ou déjà utilisé.",
            ));
        }
        self.require()
    }

    fn require(self) -> Result<()> {
        match self {
            Self::Accepted => Ok(()),
            Self::Rejected => Err(AppError::unauthorized()),
            Self::Throttled => Err(AppError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "Trop de codes incorrects. Réessayez dans cinq minutes.",
            )
            .retry_after(300)),
        }
    }
}

fn verify(db: &Connection, key: &crypto::Key, user: &str, code: &str, now: i64) -> Result<Check> {
    let found = db
        .query_row(
            "SELECT secret, last_step, failures, blocked_until
             FROM totp_credentials WHERE user_id = ?1",
            [user],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((encrypted, last, failures, blocked)) = found else {
        return Ok(Check::Rejected);
    };
    if blocked > now {
        return Ok(Check::Throttled);
    }
    let accepted = if let Some(hash) = codes::hash(user, code) {
        db.execute(
            "DELETE FROM recovery_codes WHERE user_id = ?1 AND code_hash = ?2",
            params![user, hash],
        )? == 1
    } else {
        let secret = key.decrypt(user, &encrypted)?;
        if let Some(counter) = step(&secret, code, now)?.filter(|counter| *counter > last) {
            db.execute(
                "UPDATE totp_credentials SET last_step = ?1 WHERE user_id = ?2 AND last_step < ?1",
                params![counter, user],
            )? == 1
        } else {
            false
        }
    };
    if accepted {
        db.execute(
            "UPDATE totp_credentials SET failures = 0, blocked_until = 0 WHERE user_id = ?1",
            [user],
        )?;
        return Ok(Check::Accepted);
    }
    let failures = if blocked > 0 { 1 } else { failures + 1 };
    let blocked_until = if failures >= 5 { now + 300 } else { 0 };
    db.execute(
        "UPDATE totp_credentials SET failures = ?1, blocked_until = ?2 WHERE user_id = ?3",
        params![failures, blocked_until, user],
    )?;
    Ok(Check::Rejected)
}

pub(crate) fn confirmed_admin_action<T>(
    db: &mut Connection,
    key: &crypto::Key,
    identity: &auth::Identity,
    code: &str,
    now: i64,
    operation: impl FnOnce(&Connection) -> Result<T>,
) -> Result<T> {
    let transaction = db.transaction()?;
    crate::admin::require_admin(&transaction, identity, now)?;
    if let Err(error) = verify(&transaction, key, &identity.user.id, code, now)?.require_session() {
        // Failed attempts must survive even though the requested modification is denied.
        transaction.commit()?;
        return Err(error);
    }
    let result = operation(&transaction)?;
    transaction.commit()?;
    Ok(result)
}

pub(crate) fn confirm_recovery(
    db: &Connection,
    key: &crypto::Key,
    user: &str,
    code: &str,
    now: i64,
) -> Result<()> {
    verify(db, key, user, code, now)?.require_session()
}

async fn password(
    state: &AppState,
    username: String,
    password: Zeroizing<String>,
) -> Result<String> {
    state.limit_login()?;
    if password.len() > 1024 {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "Mot de passe incorrect.",
        ));
    }
    let permit =
        state.passwords.clone().try_acquire_owned().map_err(|_| {
            AppError::new(StatusCode::TOO_MANY_REQUESTS, "Réessayez dans un instant.")
        })?;
    let (_, hash) = state
        .db
        .user_by_name(username)
        .await?
        .ok_or_else(AppError::unauthorized)?;
    let (checked, _permit) = verify_password(password, hash.clone(), permit, None).await?;
    if !checked.valid {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "Mot de passe incorrect.",
        ));
    }
    Ok(hash)
}

fn valid_session(
    db: &Connection,
    identity: &auth::Identity,
    password_hash: Option<&str>,
    now: i64,
) -> Result<()> {
    let allowed: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM users u JOIN sessions s ON s.user_id = u.id
         WHERE u.id = ?1 AND s.token_hash = ?2 AND s.expires_at > ?3 AND u.enabled = 1
         AND (?4 IS NULL OR u.password_hash = ?4)
         AND (s.mfa_verified = 1 OR NOT EXISTS(SELECT 1 FROM totp_credentials WHERE user_id = u.id)))",
        params![identity.user.id, identity.session, now, password_hash], |row| row.get(0),
    )?;
    if !allowed {
        return Err(AppError::unauthorized());
    }
    Ok(())
}

pub(crate) fn reset(db: &mut Connection, username: &str) -> Result<()> {
    let transaction = db.transaction()?;
    let id: String = transaction
        .query_row(
            "SELECT id FROM users WHERE username = ?1",
            [username],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::bad_request("Utilisateur introuvable."))?;
    transaction.execute("DELETE FROM totp_credentials WHERE user_id = ?1", [&id])?;
    transaction.execute("DELETE FROM recovery_codes WHERE user_id = ?1", [&id])?;
    auth::revoke_user_access(&transaction, &id)?;
    transaction.commit()?;
    Ok(())
}
