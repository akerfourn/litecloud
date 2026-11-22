use axum::{
    Json,
    body::Bytes,
    extract::{RawQuery, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{
    database::User,
    error::{AppError, Result},
    language::Language,
    security::{digest, hash_password, verify_password},
    state::AppState,
};

mod poll_input;
#[cfg(test)]
mod tests;

#[derive(Clone)]
pub struct Identity {
    pub user: User,
    pub session: Option<String>,
    pub app_token: Option<String>,
}

pub fn cookie_name(state: &AppState) -> &'static str {
    if state.config.public_url.starts_with("https:") {
        "__Host-litecloud_session"
    } else {
        "litecloud_session"
    }
}

pub(crate) fn session_cookie(state: &AppState, token: &str, max_age: u64) -> HeaderValue {
    let mut value = format!(
        "{}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}",
        cookie_name(state)
    );
    if state.config.public_url.starts_with("https:") {
        value.push_str("; Secure");
    }
    HeaderValue::from_str(&value).expect("token contains only hex digits")
}

pub async fn authenticate(state: &AppState, headers: &HeaderMap) -> Result<Identity> {
    let mut authorization = headers.get_all("authorization").iter();
    if let Some(value) = authorization.next() {
        if authorization.next().is_some() {
            return Err(AppError::unauthorized());
        }
        let encoded = value
            .to_str()
            .ok()
            .and_then(|value| value.strip_prefix("Basic "))
            .filter(|value| value.len() < 2048)
            .ok_or_else(AppError::unauthorized)?;
        let decoded = Zeroizing::new(
            STANDARD
                .decode(encoded)
                .map_err(|_| AppError::unauthorized())?,
        );
        let text = std::str::from_utf8(&decoded).map_err(|_| AppError::unauthorized())?;
        let (username, token) = text.split_once(':').ok_or_else(AppError::unauthorized)?;
        if !token.starts_with("lc_app_") || token.len() != 71 {
            return Err(AppError::unauthorized());
        }
        let hash = digest(token);
        let user = state
            .db
            .credential(hash.clone(), Some(username.to_owned()), state.now())
            .await?;
        return Ok(Identity {
            user,
            session: None,
            app_token: Some(hash),
        });
    }
    let prefix = format!("{}=", cookie_name(state));
    let mut token = None;
    for header in headers.get_all("cookie") {
        let cookies = header.to_str().map_err(|_| AppError::unauthorized())?;
        for cookie in cookies.split(';') {
            if let Some(value) = cookie.trim().strip_prefix(&prefix) {
                if token.is_some() {
                    return Err(AppError::unauthorized());
                }
                token = Some(value);
            }
        }
    }
    let token = token
        .filter(|token| token.len() == 64 && token.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(AppError::unauthorized)?;
    let hash = digest(token);
    let user = state.db.credential(hash.clone(), None, state.now()).await?;
    Ok(Identity {
        user,
        session: Some(hash),
        app_token: None,
    })
}

pub fn check_browser_write(state: &AppState, headers: &HeaderMap) -> Result<()> {
    let origin = headers.get("origin").and_then(|value| value.to_str().ok());
    let marker = headers
        .get("x-litecloud-request")
        .and_then(|value| value.to_str().ok());
    if origin != Some(state.config.public_url.as_str()) || marker != Some("1") {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "Origine de la requête refusée.",
        ));
    }
    Ok(())
}

pub async fn browser_identity(
    state: &AppState,
    headers: &HeaderMap,
    write: bool,
) -> Result<Identity> {
    if write {
        check_browser_write(state, headers)?;
    }
    let identity = authenticate(state, headers).await?;
    if identity.session.is_none() {
        return Err(AppError::unauthorized());
    }
    Ok(identity)
}

// Call inside the transaction granting access: credentials may be revoked while work is queued.
pub(crate) fn require_current_identity(
    db: &rusqlite::Connection,
    identity: &Identity,
    now: i64,
) -> Result<()> {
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

#[derive(Deserialize)]
pub struct Login {
    username: String,
    password: String,
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<Login>,
) -> Result<Response> {
    check_browser_write(&state, &headers)?;
    state.limit_login()?;
    let permit = state.passwords.clone().try_acquire_owned().map_err(|_| {
        AppError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "Une connexion est en cours. Réessayez.",
        )
    })?;
    let password = Zeroizing::new(input.password);
    if input.username.len() > 64 || password.len() > 1024 {
        return Err(AppError::unauthorized());
    }
    let found = state.db.user_by_name(input.username).await?;
    let hash = found
        .as_ref()
        .map(|(_, hash)| hash.clone())
        .unwrap_or_else(|| state.dummy_hash.to_string());
    let (checked, _permit) = verify_password(password, hash, permit, Some(state.random()?)).await?;
    let (user, verified_hash) = found
        .filter(|_| checked.valid)
        .ok_or_else(AppError::unauthorized)?;
    let token = Zeroizing::new(state.random()?);
    let hash = digest(&token);
    let id = user.id.clone();
    let now = state.now();
    let requires_mfa = state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            let still_valid: bool = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM users
             WHERE id = ?1 AND password_hash = ?2 AND enabled = 1)",
                params![id, verified_hash],
                |row| row.get(0),
            )?;
            if !still_valid {
                return Err(AppError::unauthorized());
            }
            if let Some(replacement) = checked.replacement {
                transaction.execute(
                    "UPDATE users SET password_hash = ?1 WHERE id = ?2",
                    params![replacement, id],
                )?;
            }
            let has_totp: bool = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM totp_credentials WHERE user_id = ?1)",
                [&id],
                |row| row.get(0),
            )?;
            if has_totp {
                crate::mfa::challenge(&transaction, &id, &hash, now)?;
                transaction.commit()?;
                return Ok(true);
            }
            transaction.execute("DELETE FROM sessions WHERE expires_at <= ?1", [now])?;
            transaction.execute(
                "DELETE FROM sessions WHERE user_id = ?1 AND token_hash NOT IN
             (SELECT token_hash FROM sessions WHERE user_id = ?1
              ORDER BY expires_at DESC LIMIT 7)",
                [&id],
            )?;
            transaction.execute(
                "INSERT INTO sessions(token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
                params![hash, id, now + 86400],
            )?;
            transaction.commit()?;
            Ok(false)
        })
        .await?;
    if requires_mfa {
        return Ok(
            Json(serde_json::json!({"two_factor_required": true, "challenge": &**token}))
                .into_response(),
        );
    }
    session_response(&state, user, &token).await
}

pub(crate) async fn session_response(
    state: &AppState,
    user: User,
    token: &str,
) -> Result<Response> {
    let identity = Identity {
        user,
        session: Some(digest(token)),
        app_token: None,
    };
    let mut response = Json(session_user(state, &identity).await?).into_response();
    response
        .headers_mut()
        .insert("set-cookie", session_cookie(state, token, 86400));
    Ok(response)
}

#[derive(Serialize)]
pub struct SessionUser {
    #[serde(flatten)]
    user: User,
    is_admin: bool,
    two_factor_enabled: bool,
    can_admin: bool,
    preferred_language: Option<Language>,
}

pub async fn session_user(state: &AppState, identity: &Identity) -> Result<SessionUser> {
    let identity = identity.clone();
    state
        .db
        .call(move |db| {
            let (is_admin, enabled, verified, preference): (bool, bool, bool, Option<String>) = db
                .query_row(
                    "SELECT u.is_admin,
                     EXISTS(SELECT 1 FROM totp_credentials WHERE user_id = u.id), s.mfa_verified,
                     u.preferred_language
                     FROM users u JOIN sessions s ON s.user_id = u.id
                     WHERE u.id = ?1 AND s.token_hash = ?2",
                    params![identity.user.id, identity.session],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()?
                .ok_or_else(AppError::unauthorized)?;
            let preferred_language = preference
                .map(|code| Language::from_code(&code).ok_or_else(AppError::internal))
                .transpose()?;
            Ok(SessionUser {
                user: identity.user,
                is_admin,
                two_factor_enabled: enabled,
                can_admin: is_admin && enabled && verified,
                preferred_language,
            })
        })
        .await
}

pub async fn me(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<SessionUser>> {
    let identity = browser_identity(&state, &headers, false).await?;
    Ok(Json(session_user(&state, &identity).await?))
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Result<Response> {
    let identity = browser_identity(&state, &headers, true).await?;
    let hash = identity.session.expect("browser session");
    state
        .db
        .call(move |db| {
            db.execute("DELETE FROM sessions WHERE token_hash = ?1", [hash])?;
            Ok(())
        })
        .await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert("set-cookie", session_cookie(&state, "", 0));
    Ok(response)
}

#[derive(Deserialize)]
pub struct PasswordChange {
    current_password: String,
    new_password: String,
}

pub async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<PasswordChange>,
) -> Result<Response> {
    let identity = browser_identity(&state, &headers, true).await?;
    state.limit_login()?;
    let permit =
        state.passwords.clone().try_acquire_owned().map_err(|_| {
            AppError::new(StatusCode::TOO_MANY_REQUESTS, "Réessayez dans un instant.")
        })?;
    let current = Zeroizing::new(input.current_password);
    let new = Zeroizing::new(input.new_password);
    if current.len() > 1024 {
        return Err(AppError::unauthorized());
    }
    let (_, old_hash) = state
        .db
        .user_by_name(identity.user.username)
        .await?
        .ok_or_else(AppError::unauthorized)?;
    let (checked, permit) = verify_password(current, old_hash.clone(), permit, None).await?;
    if !checked.valid {
        return Err(AppError::unauthorized());
    }
    let salt = state.random()?;
    let hash = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        hash_password(&new, &salt)
    })
    .await??;
    replace_password(&state, identity.user.id, Some(old_hash), hash).await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert("set-cookie", session_cookie(&state, "", 0));
    Ok(response)
}

pub async fn replace_password(
    state: &AppState,
    id: String,
    previous: Option<String>,
    hash: String,
) -> Result<()> {
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            let count = transaction.execute(
                "UPDATE users SET password_hash = ?1
             WHERE id = ?2 AND (?3 IS NULL OR password_hash = ?3)",
                params![hash, id, previous],
            )?;
            if count != 1 {
                return Err(AppError::unauthorized());
            }
            revoke_user_access(&transaction, &id)?;
            transaction.commit()?;
            Ok(())
        })
        .await
}

pub(crate) fn revoke_user_access(db: &rusqlite::Connection, id: &str) -> Result<()> {
    db.execute("DELETE FROM public_shares WHERE user_id = ?1", [id])?;
    db.execute(
        "DELETE FROM account_links WHERE user_id = ?1 OR issuer_id = ?1",
        [id],
    )?;
    db.execute("DELETE FROM sessions WHERE user_id = ?1", [id])?;
    db.execute("DELETE FROM app_tokens WHERE user_id = ?1", [id])?;
    db.execute("DELETE FROM login_flows WHERE user_id = ?1", [id])?;
    db.execute("DELETE FROM login_challenges WHERE user_id = ?1", [id])?;
    db.execute("DELETE FROM totp_setups WHERE user_id = ?1", [id])?;
    Ok(())
}

#[derive(Serialize)]
pub struct AppToken {
    id: i64,
    name: String,
    created_at: i64,
}
#[derive(Deserialize)]
pub struct TokenInput {
    pub name: String,
}

pub async fn tokens(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AppToken>>> {
    let user = browser_identity(&state, &headers, false).await?.user;
    let tokens = state
        .db
        .call(move |db| {
            let mut statement = db.prepare(
                "SELECT id, name, created_at FROM app_tokens WHERE user_id = ?1 ORDER BY id",
            )?;
            let rows = statement.query_map([user.id], |row| {
                Ok(AppToken {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    created_at: row.get(2)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await?;
    Ok(Json(tokens))
}

async fn create_app_token(
    state: &AppState,
    identity: &Identity,
    name: String,
) -> Result<(i64, Zeroizing<String>)> {
    if identity.session.is_none() {
        return Err(AppError::unauthorized());
    }
    if name.is_empty() || name.len() > 100 || name.chars().any(char::is_control) {
        return Err(AppError::bad_request("Nom d'appareil invalide."));
    }
    let token = Zeroizing::new(format!("lc_app_{}", state.random()?));
    let hash = digest(&token);
    let actor = identity.clone();
    let clock = state.secrets.now.clone();
    let id = state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            let now = clock();
            require_current_identity(&transaction, &actor, now)?;
            let user_id = &actor.user.id;
            let count: i64 = transaction.query_row(
                "SELECT COUNT(*) FROM app_tokens WHERE user_id = ?1",
                [user_id],
                |row| row.get(0),
            )?;
            if count >= 20 {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "Limite de 20 appareils atteinte.",
                ));
            }
            transaction.execute(
                "INSERT INTO app_tokens(token_hash, user_id, name, created_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![hash, user_id, name, now],
            )?;
            let id = transaction.last_insert_rowid();
            transaction.commit()?;
            Ok(id)
        })
        .await?;
    Ok((id, token))
}

pub async fn new_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<TokenInput>,
) -> Result<Json<serde_json::Value>> {
    let identity = browser_identity(&state, &headers, true).await?;
    let (id, token) = create_app_token(&state, &identity, input.name).await?;
    Ok(Json(serde_json::json!({"id": id, "token": &**token})))
}

pub async fn revoke_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<StatusCode> {
    let user = browser_identity(&state, &headers, true).await?.user;
    state
        .db
        .call(move |db| {
            db.execute(
                "DELETE FROM app_tokens WHERE user_id = ?1 AND id = ?2",
                params![user.id, id],
            )?;
            Ok(())
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn begin_flow(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>> {
    state.limit_login()?;
    let poll = Zeroizing::new(state.random()?);
    let browser = Zeroizing::new(state.random()?);
    let poll_hash = digest(&poll);
    let browser_hash = digest(&browser);
    let client_name: String = headers
        .get("user-agent")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("Client Nextcloud")
        .chars()
        .filter(|character| !character.is_control())
        .take(120)
        .collect();
    let now = state.now();
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            transaction.execute("DELETE FROM login_flows WHERE expires_at <= ?1", [now])?;
            let count: i64 =
                transaction.query_row("SELECT COUNT(*) FROM login_flows", [], |row| row.get(0))?;
            if count >= 100 {
                return Err(AppError::new(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Trop de connexions en attente.",
                ));
            }
            transaction.execute(
                "INSERT INTO login_flows(poll_hash, browser_hash, client_name, expires_at) VALUES (?1, ?2, ?3, ?4)",
                params![poll_hash, browser_hash, client_name, now + 1200],
            )?;
            transaction.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(serde_json::json!({
        "poll": {
            "token": &**poll,
            "endpoint": format!("{}/index.php/login/v2/poll", state.config.public_url)
        },
        "login": format!("{}/#flow={}", state.config.public_url, &**browser)
    })))
}

#[derive(Deserialize)]
pub struct FlowApproval {
    flow: String,
}

pub async fn flow_info(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<FlowApproval>,
) -> Result<Json<serde_json::Value>> {
    browser_identity(&state, &headers, true).await?;
    let hash = digest(&input.flow);
    let now = state.now();
    state
        .db
        .call(move |db| {
            let name: Option<String> = db
                .query_row(
                    "SELECT client_name FROM login_flows
             WHERE browser_hash = ?1 AND user_id IS NULL AND expires_at > ?2",
                    params![hash, now],
                    |row| row.get(0),
                )
                .optional()?;
            let name = name.ok_or_else(|| {
                AppError::new(StatusCode::NOT_FOUND, "Demande expirée ou déjà utilisée.")
            })?;
            Ok(Json(serde_json::json!({"name": name})))
        })
        .await
}

pub async fn approve_flow(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<FlowApproval>,
) -> Result<StatusCode> {
    let identity = browser_identity(&state, &headers, true).await?;
    authorize_flow(&state, &identity, &input.flow).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn authorize_flow(state: &AppState, identity: &Identity, flow: &str) -> Result<()> {
    if identity.session.is_none() {
        return Err(AppError::unauthorized());
    }
    let hash = digest(flow);
    let actor = identity.clone();
    let clock = state.secrets.now.clone();
    let count = state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            let now = clock();
            require_current_identity(&transaction, &actor, now)?;
            let count = transaction.execute(
                "UPDATE login_flows SET user_id = ?1, expires_at = ?2
             WHERE browser_hash = ?3 AND user_id IS NULL AND expires_at > ?4",
                params![actor.user.id, now + 300, hash, now],
            )?;
            transaction.commit()?;
            Ok(count)
        })
        .await?;
    if count != 1 {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "Demande de connexion expirée ou déjà utilisée.",
        ));
    }
    Ok(())
}

pub async fn poll_flow(
    State(state): State<AppState>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>> {
    let poll_token = poll_input::token(query.as_deref(), &headers, &body)?;
    let poll_hash = digest(&poll_token);
    let now = state.now();
    let token = Zeroizing::new(format!("lc_app_{}", state.random()?));
    let token_hash = digest(&token);
    let user = state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            let user = transaction
                .query_row(
                    "SELECT u.id, u.username, u.quota FROM users u
             JOIN login_flows f ON f.user_id = u.id
             WHERE f.poll_hash = ?1 AND f.expires_at > ?2 AND u.enabled = 1",
                    params![poll_hash, now],
                    crate::database::read_user,
                )
                .optional()?
                .ok_or_else(|| {
                    AppError::new(StatusCode::NOT_FOUND, "Connexion en attente ou expirée.")
                })?;
            let count: i64 = transaction.query_row(
                "SELECT COUNT(*) FROM app_tokens WHERE user_id = ?1",
                [&user.id],
                |row| row.get(0),
            )?;
            if count >= 20 {
                return Err(AppError::new(
                    StatusCode::CONFLICT,
                    "Limite d'appareils atteinte.",
                ));
            }
            let client_name: String = transaction.query_row(
                "SELECT client_name FROM login_flows WHERE poll_hash = ?1",
                [&poll_hash],
                |row| row.get(0),
            )?;
            transaction.execute(
            "INSERT INTO app_tokens(token_hash, user_id, name, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![token_hash, user.id, client_name, now],
        )?;
            transaction.execute("DELETE FROM login_flows WHERE poll_hash = ?1", [poll_hash])?;
            transaction.commit()?;
            Ok(user)
        })
        .await?;
    Ok(Json(
        serde_json::json!({"server": state.config.public_url, "loginName": user.username, "appPassword": &**token}),
    ))
}
