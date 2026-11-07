use axum::http::StatusCode;
use rusqlite::{OptionalExtension, Transaction, params};
use serde::Serialize;

use crate::{
    database::{User, read_user},
    error::{AppError, Result},
    state::AppState,
    storage::{DiskEntry, MAX_ENTRIES, MAX_OBJECTS, UserStorage, disk_path},
};

#[cfg(test)]
mod tests;

#[derive(Debug, Serialize)]
pub struct ReindexReport {
    pub dry_run: bool,
    pub entries: usize,
    pub removed: usize,
}

pub async fn reindex(state: &AppState, username: String, dry_run: bool) -> Result<ReindexReport> {
    let guard = state.mutations.clone().lock_owned().await;
    let user = state
        .db
        .call(move |db| {
            db.query_row(
                "SELECT id, username, quota FROM users WHERE username = ?1",
                [username],
                read_user,
            )
            .optional()?
            .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "Utilisateur introuvable."))
        })
        .await?;
    let slot = state.filesystem.clone().try_acquire_owned().map_err(|_| {
        AppError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Stockage occupé. Réessayez.",
        )
    })?;
    let uid = user.id.clone();
    let storage = state.storage.clone();
    let generation = state.random()?;
    let now = state.now();
    let report = state
        .db
        .call(move |db| {
            let _guard = guard;
            let _slot = slot;
            let storage = storage.user(&user.id)?;
            let transaction = db.transaction()?;
            let entries = rebuild(&transaction, &storage, &user, &generation)?;
            let removed = transaction.execute(
                "DELETE FROM entries WHERE user_id = ?1
             AND path NOT IN (SELECT path FROM temp.reindex_seen)",
                [&user.id],
            )?;
            transaction.execute("DELETE FROM temp.reindex_seen", [])?;
            crate::folder_sizes::cache::reset_user(&transaction, &user.id, now)?;
            if dry_run {
                transaction.rollback()?;
            } else {
                transaction.commit()?;
            }
            Ok(ReindexReport {
                dry_run,
                entries,
                removed,
            })
        })
        .await?;
    if !dry_run {
        state
            .usage_cache
            .lock()
            .map_err(|_| AppError::internal())?
            .remove(&uid);
    }
    Ok(report)
}

fn rebuild(
    transaction: &Transaction<'_>,
    storage: &UserStorage,
    user: &User,
    generation: &str,
) -> Result<usize> {
    transaction.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS reindex_seen (
           path TEXT PRIMARY KEY
         ) WITHOUT ROWID;
         DELETE FROM temp.reindex_seen;",
    )?;
    let mut upsert = transaction.prepare(
        "INSERT INTO entries(user_id, path, is_directory, size, modified, etag)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(user_id, path) DO UPDATE SET
           is_directory=excluded.is_directory, size=excluded.size,
           modified=excluded.modified, etag=excluded.etag",
    )?;
    let mut seen = transaction.prepare("INSERT INTO temp.reindex_seen(path) VALUES (?1)")?;
    let mut remaining = MAX_OBJECTS;
    walk(storage, "", &mut remaining, &mut |entry| {
        let size = i64::try_from(entry.size).map_err(|_| AppError::internal())?;
        upsert.execute(params![
            user.id,
            entry.path,
            entry.is_directory,
            size,
            entry.modified,
            generation
        ])?;
        seen.execute([entry.path])?;
        Ok(())
    })?;
    Ok(MAX_OBJECTS - remaining)
}

fn walk(
    storage: &UserStorage,
    path: &str,
    remaining: &mut usize,
    visit: &mut impl FnMut(DiskEntry) -> Result<()>,
) -> Result<()> {
    if !path.is_empty() {
        if *remaining == 0 {
            return Err(AppError::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "Limite de fichiers atteinte.",
            ));
        }
        *remaining -= 1;
    }
    let entry = storage.entry(path)?;
    let is_directory = entry.is_directory;
    visit(entry)?;
    if !is_directory {
        return Ok(());
    }
    for (count, item) in storage.files.read_dir(disk_path(path))?.enumerate() {
        if count >= MAX_ENTRIES {
            return Err(AppError::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "Trop de fichiers dans ce dossier.",
            ));
        }
        let name = item?
            .file_name()
            .into_string()
            .map_err(|_| AppError::bad_request("Nom de fichier non UTF-8."))?;
        let child = if path.is_empty() {
            name
        } else {
            format!("{path}/{name}")
        };
        walk(storage, &child, remaining, visit)?;
    }
    Ok(())
}
