use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};

use super::{ensure, invalidate};
use crate::{
    error::{AppError, Result},
    paths::parent,
    storage::MAX_OBJECTS,
};

#[derive(Clone, Debug)]
pub(super) struct Job {
    pub id: i64,
    pub uid: String,
    pub path: String,
    pub revision: i64,
}

pub(super) fn seed(db: &Connection, now: i64) -> Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO folder_sizes(user_id, path, parent, queued_at)
         SELECT id, '', NULL, ?1 FROM users WHERE enabled = 1",
        [now],
    )?;
    Ok(())
}

pub(super) fn next(db: &Connection, now: i64) -> Result<Option<Job>> {
    Ok(db
        .query_row(
            "SELECT f.id, f.user_id, f.path, f.revision FROM folder_sizes f
         JOIN users u ON u.id = f.user_id
         WHERE f.dirty = 1 AND f.retry_after <= ?1 AND u.enabled = 1
         ORDER BY f.queued_at, f.id LIMIT 1",
            [now],
            |row| {
                Ok(Job {
                    id: row.get(0)?,
                    uid: row.get(1)?,
                    path: row.get(2)?,
                    revision: row.get(3)?,
                })
            },
        )
        .optional()?)
}

pub(super) fn current(db: &Connection, job: &Job) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM folder_sizes f JOIN users u ON u.id = f.user_id
         WHERE f.id = ?1 AND f.user_id = ?2 AND f.path = ?3 AND f.revision = ?4
           AND f.dirty = 1 AND u.enabled = 1)",
        params![job.id, job.uid, job.path, job.revision],
        |row| row.get(0),
    )?)
}

pub(super) fn defer(db: &Connection, job: &Job, now: i64) -> Result<()> {
    db.execute(
        "UPDATE folder_sizes SET retry_after = ?3 WHERE id = ?1 AND revision = ?2",
        params![job.id, job.revision, now.saturating_add(300)],
    )?;
    Ok(())
}

pub(crate) fn remove(db: &Connection, uid: &str, path: &str) -> Result<()> {
    db.execute(
        "DELETE FROM folder_sizes WHERE user_id = ?1
         AND (?2 = '' OR path = ?2 OR substr(path, 1, length(?2) + 1) = ?2 || '/')",
        params![uid, path],
    )?;
    Ok(())
}

pub(crate) fn reset_user(db: &Connection, uid: &str, now: i64) -> Result<()> {
    remove(db, uid, "")?;
    ensure(db, uid, "", now)
}

pub(crate) fn moved(db: &Connection, uid: &str, from: &str, to: &str) -> Result<()> {
    // The destination cache is removed before publishing the filesystem rename.
    db.execute(
        "UPDATE folder_sizes SET
           parent = CASE WHEN path = ?2 THEN ?4 ELSE ?3 || substr(parent, length(?2) + 1) END,
           path = ?3 || substr(path, length(?2) + 1), revision = revision + 1
         WHERE user_id = ?1
           AND (path = ?2 OR substr(path, 1, length(?2) + 1) = ?2 || '/')",
        params![uid, from, to, parent(to)],
    )?;
    Ok(())
}

pub(super) fn publish(
    db: &mut Connection,
    job: &Job,
    direct_size: i64,
    children: &[String],
    generation: &str,
    now: i64,
) -> Result<()> {
    let transaction = db.transaction()?;
    if !current(&transaction, job)? {
        return Ok(());
    }
    let existing = child_paths(&transaction, &job.uid, &job.path)?;
    let children_set: HashSet<_> = children.iter().collect();
    for old in &existing {
        if !children_set.contains(old) {
            remove(&transaction, &job.uid, old)?;
        }
    }
    let count: i64 = transaction.query_row(
        "SELECT COUNT(*) FROM folder_sizes WHERE user_id = ?1",
        [&job.uid],
        |row| row.get(0),
    )?;
    let existing_set: HashSet<_> = existing.iter().collect();
    let additional = children
        .iter()
        .filter(|path| !existing_set.contains(path))
        .count();
    if count + additional as i64 > MAX_OBJECTS as i64 + 1 {
        return Err(AppError::bad_request("Limite de dossiers atteinte."));
    }
    for child in children {
        super::insert(&transaction, &job.uid, child, now)?;
    }
    transaction.execute(
        "UPDATE folder_sizes SET direct_size = ?2, dirty = 0, retry_after = 0 WHERE id = ?1",
        params![job.id, direct_size],
    )?;
    aggregate(&transaction, &job.uid, &job.path, generation)?;
    transaction.commit()?;
    Ok(())
}

fn child_paths(db: &Connection, uid: &str, path: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare("SELECT path FROM folder_sizes WHERE user_id = ?1 AND parent = ?2")?
        .query_map(params![uid, path], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

fn aggregate(db: &Connection, uid: &str, path: &str, generation: &str) -> Result<()> {
    let mut paths = vec![path.to_owned()];
    let mut current = path;
    while !current.is_empty() {
        current = parent(current);
        paths.push(current.to_owned());
    }
    for path in paths {
        let previous: Option<(Option<i64>, bool, Option<i64>, bool)> = db.query_row(
            "SELECT direct_size, dirty, size, ready FROM folder_sizes WHERE user_id = ?1 AND path = ?2",
            params![uid, path],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        ).optional()?;
        let Some((Some(direct), false, previous_size, previous_ready)) = previous else {
            continue;
        };
        let (pending, child_size): (i64, i64) = db.query_row(
            "SELECT COALESCE(SUM(CASE WHEN ready = 0 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(size), 0) FROM folder_sizes WHERE user_id = ?1 AND parent = ?2",
            params![uid, path],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        if pending > 0 {
            continue;
        }
        let total = direct
            .checked_add(child_size)
            .ok_or_else(AppError::internal)?;
        db.execute(
            "UPDATE folder_sizes SET size = ?3, ready = 1 WHERE user_id = ?1 AND path = ?2",
            params![uid, path, total],
        )?;
        if previous_size != Some(total) || !previous_ready {
            db.execute("UPDATE entries SET etag = ?3 WHERE user_id = ?1 AND path = ?2 AND is_directory = 1",
                params![uid, path, generation])?;
        }
    }
    Ok(())
}

pub(super) fn missing(db: &mut Connection, job: &Job, now: i64) -> Result<()> {
    let transaction = db.transaction()?;
    if current(&transaction, job)? && !job.path.is_empty() {
        remove(&transaction, &job.uid, &job.path)?;
        invalidate(&transaction, &job.uid, &job.path, now)?;
    } else {
        defer(&transaction, job, now)?;
    }
    transaction.commit()?;
    Ok(())
}
