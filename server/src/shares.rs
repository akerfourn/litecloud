use axum::http::StatusCode;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{
    database::User,
    error::{AppError, Result},
    security::{digest, hex},
    state::AppState,
};

mod lifecycle;
pub mod native;
pub mod ocs;
mod owner;
pub mod public;
pub(crate) use lifecycle::{finish_mutation, prepare_mutation};
pub use owner::{create, list, revoke, update};
#[cfg(test)]
mod tests;

const SELECT: &str = "SELECT s.id, u.id, u.username, u.quota, e.id, e.path, e.size, e.modified,
 e.etag, s.token_hash, s.token_secret, s.password_hash, s.starts_at, s.expires_at,
 s.created_at, s.revision, s.blocked_until, s.suspended
 FROM public_shares s JOIN users u ON u.id = s.user_id
 JOIN entries e ON e.id = s.entry_id AND e.user_id = s.user_id
 WHERE u.enabled = 1 AND e.is_directory = 0";

pub(super) struct Record {
    id: i64,
    user: User,
    entry_id: i64,
    path: String,
    size: u64,
    modified: i64,
    etag: String,
    token_hash: String,
    token_secret: String,
    password_hash: Option<String>,
    starts_at: Option<i64>,
    expires_at: Option<i64>,
    created_at: i64,
    revision: i64,
    blocked_until: i64,
    suspended: bool,
}

#[derive(Serialize)]
pub struct Share {
    pub id: i64,
    pub entry_id: i64,
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified: i64,
    pub password_protected: bool,
    pub starts_at: Option<i64>,
    pub expires_at: Option<i64>,
    pub created_at: i64,
    pub status: &'static str,
    pub url: String,
    #[serde(skip)]
    pub token: Zeroizing<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Create {
    pub path: String,
    pub password: Option<Zeroizing<String>>,
    pub starts_at: Option<i64>,
    pub expires_at: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    pub password: Option<Zeroizing<String>>,
    pub starts_at: Option<i64>,
    pub expires_at: Option<i64>,
}

fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Record> {
    Ok(Record {
        id: row.get(0)?,
        user: User {
            id: row.get(1)?,
            username: row.get(2)?,
            quota: row.get::<_, i64>(3)? as u64,
        },
        entry_id: row.get(4)?,
        path: row.get(5)?,
        size: row.get::<_, i64>(6)? as u64,
        modified: row.get(7)?,
        etag: row.get(8)?,
        token_hash: row.get(9)?,
        token_secret: row.get(10)?,
        password_hash: row.get(11)?,
        starts_at: row.get(12)?,
        expires_at: row.get(13)?,
        created_at: row.get(14)?,
        revision: row.get(15)?,
        blocked_until: row.get(16)?,
        suspended: row.get(17)?,
    })
}

fn missing() -> AppError {
    AppError::new(StatusCode::NOT_FOUND, "Partage introuvable.")
}

fn unavailable() -> AppError {
    AppError::new(StatusCode::GONE, "Ce partage est indisponible ou expiré.")
}

fn lookup(db: &Connection, id: i64, user: &str) -> Result<Record> {
    db.query_row(
        &format!("{SELECT} AND s.id = ?1 AND s.user_id = ?2"),
        (id, user),
        read,
    )
    .optional()?
    .ok_or_else(missing)
}

fn active(record: &Record, now: i64) -> Result<()> {
    if record.suspended
        || record.starts_at.is_some_and(|start| now < start)
        || record.expires_at.is_some_and(|end| now >= end)
    {
        return Err(unavailable());
    }
    Ok(())
}

fn validate_period(start: Option<i64>, end: Option<i64>) -> Result<()> {
    if start
        .into_iter()
        .chain(end)
        .any(|value| !(0..=253402300799).contains(&value))
        || matches!((start, end), (Some(start), Some(end)) if start >= end)
    {
        return Err(AppError::bad_request(
            "La fin du partage doit être postérieure au début.",
        ));
    }
    Ok(())
}

impl Record {
    fn view(self, state: &AppState) -> Result<Share> {
        let context = format!("{}:{}", self.user.id, self.token_hash);
        let secret = state.mfa_key.decrypt_share(&context, &self.token_secret)?;
        let token = Zeroizing::new(hex(&secret));
        if digest(&token) != self.token_hash {
            return Err(AppError::internal());
        }
        let mut status = "active";
        let now = state.now();
        if self.suspended {
            status = "suspended";
        } else if self.expires_at.is_some_and(|end| now >= end) {
            status = "expired";
        } else if self.starts_at.is_some_and(|start| now < start) {
            status = "scheduled";
        }
        Ok(Share {
            id: self.id,
            entry_id: self.entry_id,
            name: crate::paths::name(&self.path).to_owned(),
            path: self.path,
            size: self.size,
            modified: self.modified,
            password_protected: self.password_hash.is_some(),
            starts_at: self.starts_at,
            expires_at: self.expires_at,
            created_at: self.created_at,
            status,
            url: format!("{}/s#token={}", state.config.public_url, token.as_str()),
            token,
        })
    }
}
