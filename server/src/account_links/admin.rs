use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{Link, Purpose};
use crate::{
    admin, auth,
    error::{AppError, Result},
    mfa,
    security::{digest, validate_username},
    state::AppState,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewLink {
    purpose: Purpose,
    username: String,
    quota: Option<u64>,
}

#[derive(Serialize)]
pub struct IssuedLink {
    url: Zeroizing<String>,
    expires_at: i64,
}

pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<NewLink>,
) -> Result<Json<IssuedLink>> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    validate_username(&input.username)?;
    if input.purpose == Purpose::Invite
        && !input
            .quota
            .is_some_and(|quota| quota > 0 && quota <= i64::MAX as u64)
    {
        return Err(AppError::bad_request("Quota invalide."));
    }
    if input.purpose == Purpose::PasswordReset && input.quota.is_some() {
        return Err(AppError::bad_request(
            "Une réinitialisation ne modifie pas le quota.",
        ));
    }
    let code = admin::confirmation_code(&headers)?;
    let key = state.mfa_key.clone();
    let token = Zeroizing::new(state.random()?);
    let hash = digest(&token);
    let id = state.random()?;
    let now = state.now();
    let lifetime = if input.purpose == Purpose::Invite {
        7 * 86400
    } else {
        3600
    };
    let expires_at = now + lifetime;
    state.db.call(move |db| {
        mfa::confirmed_admin_action(db, &key, &identity, &code, now, |db| {
            let user: Option<(String, bool)> = db.query_row(
                "SELECT id, enabled FROM users WHERE username = ?1",
                [&input.username],
                |row| Ok((row.get(0)?, row.get(1)?)),
            ).optional()?;
            let user_id = match (input.purpose, user) {
                (Purpose::Invite, None) => None,
                (Purpose::Invite, Some(_)) => return Err(AppError::new(StatusCode::CONFLICT, "Ce compte existe déjà.")),
                (Purpose::PasswordReset, Some((id, true))) => Some(id),
                _ => return Err(AppError::bad_request("Compte introuvable ou désactivé.")),
            };
            db.execute(
                "DELETE FROM account_links WHERE expires_at <= ?1 OR (username = ?2 AND purpose = ?3)",
                params![now, input.username, input.purpose.name()],
            )?;
            let count: i64 = db.query_row("SELECT COUNT(*) FROM account_links", [], |row| row.get(0))?;
            if count >= 1000 {
                return Err(AppError::bad_request("Trop de liens en attente. Révoquez les anciens liens."));
            }
            db.execute(
                "INSERT INTO account_links(id, token_hash, purpose, username, quota, user_id, issuer_id, created_at, expires_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, hash, input.purpose.name(), input.username, input.quota.map(|quota| quota as i64), user_id, identity.user.id, now, expires_at],
            )?;
            Ok(())
        })
    }).await?;
    Ok(Json(IssuedLink {
        url: Zeroizing::new(format!(
            "{}/access#token={}",
            state.config.public_url,
            token.as_str()
        )),
        expires_at,
    }))
}

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Vec<Link>>> {
    let identity = auth::browser_identity(&state, &headers, false).await?;
    let now = state.now();
    state
        .db
        .call(move |db| {
            admin::require_admin(db, &identity, now)?;
            // Only hashes are stored. The listing cannot recover a previously displayed secret.
            let mut statement = db.prepare(
                "SELECT token_hash FROM account_links WHERE expires_at > ?1
             ORDER BY created_at DESC, id LIMIT 1000",
            )?;
            let hashes = statement
                .query_map([now], |row| row.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut links = Vec::new();
            for hash in hashes {
                match super::lookup(db, &hash, now) {
                    Ok(link) => links.push(link),
                    Err(error) if error.status == StatusCode::GONE => {}
                    Err(error) => return Err(error),
                }
            }
            Ok(Json(links))
        })
        .await
}

pub async fn revoke(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let identity = auth::browser_identity(&state, &headers, true).await?;
    let code = admin::confirmation_code(&headers)?;
    let key = state.mfa_key.clone();
    let now = state.now();
    state
        .db
        .call(move |db| {
            mfa::confirmed_admin_action(db, &key, &identity, &code, now, |db| {
                if db.execute("DELETE FROM account_links WHERE id = ?1", [id])? != 1 {
                    return Err(AppError::new(
                        StatusCode::NOT_FOUND,
                        "Ce lien n’est plus en attente.",
                    ));
                }
                Ok(())
            })
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
