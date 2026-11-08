use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    database::User,
    error::Result,
    paths::{ancestors, parent, validate_path},
    state::AppState,
    storage::{DiskEntry, StorageArea},
};

pub(crate) mod cache;
mod worker;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod usage_tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SizeStatus {
    Ready,
    Pending,
    Stale,
}

#[derive(Debug, Serialize)]
pub struct FolderSize {
    pub path: String,
    pub size: u64,
    pub size_status: SizeStatus,
    pub etag: Option<String>,
}

fn status(size: Option<i64>, ready: bool) -> SizeStatus {
    if ready {
        return SizeStatus::Ready;
    }
    if size.is_some() {
        return SizeStatus::Stale;
    }
    SizeStatus::Pending
}

pub fn decorate(db: &Connection, uid: &str, entry: &mut DiskEntry) -> Result<SizeStatus> {
    if !entry.is_directory {
        return Ok(SizeStatus::Ready);
    }
    let cached: Option<(Option<i64>, bool)> = db
        .query_row(
            "SELECT size, ready FROM folder_sizes WHERE user_id = ?1 AND path = ?2 AND area = 'files'",
            params![uid, entry.path],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((size, ready)) = cached else {
        ensure(db, uid, &entry.path, 0)?;
        return Ok(SizeStatus::Pending);
    };
    entry.size = size.unwrap_or(0) as u64;
    Ok(status(size, ready))
}

pub async fn list(state: &AppState, user: &User, path: &str) -> Result<Vec<FolderSize>> {
    validate_path(path, true)?;
    let uid = user.id.clone();
    let path = path.to_owned();
    state
        .db
        .call(move |db| {
            Ok(db
                .prepare(
                    "SELECT f.path, f.size, f.ready, e.etag FROM folder_sizes f
             LEFT JOIN entries e ON e.user_id = f.user_id AND e.path = f.path
             WHERE f.user_id = ?1 AND f.parent = ?2 AND f.area = 'files' ORDER BY f.path LIMIT 2000",
                )?
                .query_map(params![uid, path], |row| {
                    let size: Option<i64> = row.get(1)?;
                    Ok(FolderSize {
                        path: row.get(0)?,
                        size: size.unwrap_or(0) as u64,
                        size_status: status(size, row.get(2)?),
                        etag: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
}

pub(crate) fn ensure(db: &Connection, uid: &str, path: &str, now: i64) -> Result<()> {
    ensure_area(db, uid, StorageArea::Files, path, now)
}

pub(crate) fn ensure_area(
    db: &Connection,
    uid: &str,
    area: StorageArea,
    path: &str,
    now: i64,
) -> Result<()> {
    for ancestor in ancestors(path) {
        insert(db, uid, area, &ancestor, now)?;
    }
    insert(db, uid, area, path, now)
}

fn insert(db: &Connection, uid: &str, area: StorageArea, path: &str, now: i64) -> Result<()> {
    let parent = if path.is_empty() {
        None
    } else {
        Some(parent(path))
    };
    db.execute(
        "INSERT OR IGNORE INTO folder_sizes(user_id, area, path, parent, queued_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![uid, area.name(), path, parent, now],
    )?;
    Ok(())
}

pub(crate) fn invalidate(db: &Connection, uid: &str, path: &str, now: i64) -> Result<()> {
    invalidate_area(db, uid, StorageArea::Files, path, now)
}

pub(crate) fn invalidate_area(
    db: &Connection,
    uid: &str,
    area: StorageArea,
    path: &str,
    now: i64,
) -> Result<()> {
    area.validate_path(path, true)?;
    for ancestor in ancestors(path) {
        insert(db, uid, area, &ancestor, now)?;
        db.execute(
            "UPDATE folder_sizes SET ready = 0, revision = revision + 1
             WHERE user_id = ?1 AND path = ?2 AND area = ?3",
            params![uid, ancestor, area.name()],
        )?;
    }
    db.execute(
        "UPDATE folder_sizes SET dirty = 1, queued_at = ?3, retry_after = 0
         WHERE user_id = ?1 AND path = ?2 AND area = ?4",
        params![uid, parent(path), now, area.name()],
    )?;
    Ok(())
}

pub async fn reset(state: &AppState, user: &User, path: &str) -> Result<()> {
    validate_path(path, false)?;
    let uid = user.id.clone();
    let path = path.to_owned();
    let now = state.now();
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            cache::remove(&transaction, &uid, &path)?;
            invalidate(&transaction, &uid, &path, now)?;
            transaction.commit()?;
            Ok(())
        })
        .await
}

pub fn start(state: AppState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(worker::run(state))
}
