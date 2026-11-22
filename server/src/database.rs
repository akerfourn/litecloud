use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use tokio::sync::Semaphore;

use crate::error::{AppError, Result};

pub(crate) const SCHEMA_VERSION: i64 = 9;

#[derive(Clone)]
pub struct Database {
    connection: Arc<Mutex<Connection>>,
    slots: Arc<Semaphore>,
}

#[derive(Clone, Debug, Serialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub quota: u64,
}

pub fn read_user(row: &rusqlite::Row<'_>) -> rusqlite::Result<User> {
    Ok(User {
        id: row.get(0)?,
        username: row.get(1)?,
        quota: row.get::<_, i64>(2)? as u64,
    })
}

impl Database {
    pub fn has_encrypted_mfa(&self) -> Result<bool> {
        let db = self.connection.lock().map_err(|_| AppError::internal())?;
        Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM totp_credentials) OR EXISTS(SELECT 1 FROM totp_setups)
             OR EXISTS(SELECT 1 FROM public_shares)",
            [],
            |row| row.get(0),
        )?)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let connection = open_connection(path)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            slots: Arc::new(Semaphore::new(16)),
        })
    }

    pub async fn call<T, F>(&self, operation: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> Result<T> + Send + 'static,
    {
        let permit = self.slots.clone().try_acquire_owned().map_err(|_| {
            AppError::new(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "Serveur occupé, réessayez.",
            )
        })?;
        let connection = self.connection.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let mut connection = connection.lock().map_err(|_| AppError::internal())?;
            operation(&mut connection)
        })
        .await?
    }

    pub async fn user_by_name(&self, username: String) -> Result<Option<(User, String)>> {
        self.call(move |db| {
            Ok(db
                .query_row(
                    "SELECT id, username, quota, password_hash FROM users
                 WHERE username = ?1 AND enabled = 1",
                    [username],
                    |row| Ok((read_user(row)?, row.get(3)?)),
                )
                .optional()?)
        })
        .await
    }

    pub async fn credential(
        &self,
        hash: String,
        username: Option<String>,
        now: i64,
    ) -> Result<User> {
        self.call(move |db| {
            let user = if let Some(username) = username {
                db.query_row(
                    "SELECT u.id, u.username, u.quota FROM users u
                     JOIN app_tokens t ON t.user_id = u.id
                     WHERE t.token_hash = ?1 AND u.username = ?2 AND u.enabled = 1",
                    params![hash, username],
                    read_user,
                )
                .optional()?
            } else {
                db.query_row(
                    "SELECT u.id, u.username, u.quota FROM users u
                     JOIN sessions s ON s.user_id = u.id
                     WHERE s.token_hash = ?1 AND s.expires_at > ?2 AND u.enabled = 1
                       AND (s.mfa_verified = 1 OR NOT EXISTS
                         (SELECT 1 FROM totp_credentials WHERE user_id = u.id))",
                    params![hash, now],
                    read_user,
                )
                .optional()?
            };
            user.ok_or_else(AppError::unauthorized)
        })
        .await
    }

    pub async fn users(&self) -> Result<Vec<User>> {
        self.call(|db| {
            Ok(db
                .prepare("SELECT id, username, quota FROM users ORDER BY username")?
                .query_map([], read_user)?
                .collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
    }
}

pub fn open_connection(path: &Path) -> Result<Connection> {
    let mut connection = Connection::open(path)?;
    connection.busy_timeout(Duration::from_secs(2))?;
    connection.execute_batch(
        "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=FULL;
             PRAGMA foreign_keys=ON;
             PRAGMA trusted_schema=OFF;
             PRAGMA cache_size=-1024;",
    )?;
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version == 0 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("../migrations/001_initial.sql"))?;
        transaction.commit()?;
    } else if version > SCHEMA_VERSION {
        return Err(AppError::bad_request(
            "Version de base SQLite non prise en charge.",
        ));
    }
    if version < 2 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("../migrations/002_client_name.sql"))?;
        transaction.commit()?;
    }
    if version < 3 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("../migrations/003_mfa_admin.sql"))?;
        transaction.commit()?;
    }
    if version < 4 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("../migrations/004_folder_sizes.sql"))?;
        transaction.commit()?;
    }
    if version < 5 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("../migrations/005_preview_settings.sql"))?;
        transaction.commit()?;
    }
    if version < 6 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("../migrations/006_storage_usage.sql"))?;
        transaction.commit()?;
    }
    if version < 7 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("../migrations/007_account_links.sql"))?;
        transaction.commit()?;
    }
    if version < 8 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("../migrations/008_public_shares.sql"))?;
        transaction.commit()?;
    }
    if version < 9 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(include_str!("../migrations/009_languages.sql"))?;
        transaction.commit()?;
    }
    // Opening storage removes abandoned temporary uploads before the worker starts.
    connection.execute(
        "UPDATE folder_sizes SET ready = 0, dirty = 1, revision = revision + 1,
         retry_after = 0 WHERE area = 'temporary' AND path = ''",
        [],
    )?;
    Ok(connection)
}
