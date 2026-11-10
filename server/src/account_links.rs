use axum::http::StatusCode;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};

mod admin;
mod public;
pub use admin::{create, list, revoke};
pub use public::{accept, inspect};

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Invite,
    PasswordReset,
}

impl Purpose {
    fn name(self) -> &'static str {
        match self {
            Self::Invite => "invite",
            Self::PasswordReset => "password_reset",
        }
    }
}

#[derive(Serialize)]
pub struct Link {
    id: String,
    purpose: Purpose,
    username: String,
    quota: u64,
    created_at: i64,
    expires_at: i64,
    second_factor_required: bool,
    #[serde(skip)]
    user_id: Option<String>,
}

fn invalid() -> AppError {
    AppError::new(
        StatusCode::GONE,
        "Ce lien est invalide, expiré ou déjà utilisé. Demandez un nouveau lien à l’administrateur.",
    )
}

fn lookup(db: &Connection, hash: &str, now: i64) -> Result<Link> {
    db.query_row(
        "SELECT l.id, l.purpose = 'invite', l.username, COALESCE(u.quota, l.quota),
         l.created_at, l.expires_at, l.user_id,
         EXISTS(SELECT 1 FROM totp_credentials WHERE user_id = l.user_id)
         FROM account_links l JOIN users issuer ON issuer.id = l.issuer_id
         JOIN totp_credentials protection ON protection.user_id = issuer.id
         LEFT JOIN users u ON u.id = l.user_id
         WHERE l.token_hash = ?1 AND l.expires_at > ?2 AND issuer.enabled = 1 AND issuer.is_admin = 1
         AND ((l.purpose = 'invite' AND NOT EXISTS(SELECT 1 FROM users WHERE username = l.username))
           OR (l.purpose = 'password_reset' AND u.enabled = 1 AND u.username = l.username))",
        params![hash, now],
        |row| {
            let purpose = if row.get::<_, bool>(1)? { Purpose::Invite } else { Purpose::PasswordReset };
            Ok(Link {
                id: row.get(0)?, purpose, username: row.get(2)?, quota: row.get::<_, i64>(3)? as u64,
                created_at: row.get(4)?, expires_at: row.get(5)?, user_id: row.get(6)?,
                second_factor_required: row.get(7)?,
            })
        },
    ).optional()?.ok_or_else(invalid)
}
