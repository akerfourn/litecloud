use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    database::User,
    error::{AppError, Result},
    folder_sizes::{self, SizeStatus},
    state::AppState,
    storage::StorageArea,
};

#[derive(Debug, Serialize)]
pub struct Snapshot {
    pub used: Option<u64>,
    pub files: Option<u64>,
    pub trash: Option<u64>,
    pub transfers: Option<u64>,
    pub size_status: SizeStatus,
}

impl Snapshot {
    pub fn pending() -> Self {
        Self {
            used: None,
            files: None,
            trash: None,
            transfers: None,
            size_status: SizeStatus::Pending,
        }
    }
}

fn sum(left: Option<u64>, right: Option<u64>) -> Result<Option<u64>> {
    match (left, right) {
        (Some(left), Some(right)) => Ok(Some(
            left.checked_add(right).ok_or_else(AppError::internal)?,
        )),
        _ => Ok(None),
    }
}

fn read_roots(db: &Connection, uid: &str) -> Result<Snapshot> {
    let mut snapshot = Snapshot::pending();
    let mut temporary = None;
    let mut chunks = None;
    let mut ready = true;
    let mut statement =
        db.prepare("SELECT area, size, ready FROM folder_sizes WHERE user_id = ?1 AND path = ''")?;
    let roots = statement.query_map([uid], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<i64>>(1)?,
            row.get::<_, bool>(2)?,
        ))
    })?;
    for root in roots {
        let (area, bytes, complete) = root?;
        let bytes = bytes
            .map(u64::try_from)
            .transpose()
            .map_err(|_| AppError::internal())?;
        ready &= complete;
        match area.as_str() {
            "files" => snapshot.files = bytes,
            "trash" => snapshot.trash = bytes,
            "temporary" => temporary = bytes,
            "chunks" => chunks = bytes,
            _ => return Err(AppError::internal()),
        }
    }
    snapshot.transfers = sum(temporary, chunks)?;
    snapshot.used = sum(sum(snapshot.files, snapshot.trash)?, snapshot.transfers)?;
    if snapshot.used.is_some() {
        snapshot.size_status = if ready {
            SizeStatus::Ready
        } else {
            SizeStatus::Stale
        };
    }
    Ok(snapshot)
}

pub fn read(db: &Connection, uid: &str) -> Result<Snapshot> {
    let snapshot = read_roots(db, uid)?;
    if snapshot.size_status == SizeStatus::Ready {
        return Ok(snapshot);
    }
    let previous = db
        .query_row(
            "SELECT files, trash, transfers FROM user_storage_totals WHERE user_id = ?1",
            [uid],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((files, trash, transfers)) = previous else {
        return Ok(snapshot);
    };
    let (files, trash, transfers) = (
        Some(files as u64),
        Some(trash as u64),
        Some(transfers as u64),
    );
    Ok(Snapshot {
        used: sum(sum(files, trash)?, transfers)?,
        files,
        trash,
        transfers,
        size_status: SizeStatus::Stale,
    })
}

pub(crate) fn publish(db: &Connection, uid: &str) -> Result<()> {
    let snapshot = read_roots(db, uid)?;
    if snapshot.size_status != SizeStatus::Ready {
        return Ok(());
    }
    let (Some(files), Some(trash), Some(transfers)) =
        (snapshot.files, snapshot.trash, snapshot.transfers)
    else {
        return Err(AppError::internal());
    };
    let files = i64::try_from(files).map_err(|_| AppError::internal())?;
    let trash = i64::try_from(trash).map_err(|_| AppError::internal())?;
    let transfers = i64::try_from(transfers).map_err(|_| AppError::internal())?;
    // Publish one coherent measurement; never mix newly scanned and obsolete roots.
    db.execute(
        "INSERT INTO user_storage_totals(user_id, files, trash, transfers) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(user_id) DO UPDATE SET files = excluded.files, trash = excluded.trash,
         transfers = excluded.transfers WHERE files != excluded.files OR trash != excluded.trash
         OR transfers != excluded.transfers",
        params![uid, files, trash, transfers],
    )?;
    Ok(())
}

pub async fn get(state: &AppState, user: &User) -> Result<Snapshot> {
    let uid = user.id.clone();
    state.db.call(move |db| read(db, &uid)).await
}

pub(crate) async fn invalidate(
    state: &AppState,
    uid: &str,
    area: StorageArea,
    path: &str,
) -> Result<()> {
    state
        .usage_cache
        .lock()
        .map_err(|_| AppError::internal())?
        .remove(uid);
    let uid = uid.to_owned();
    let path = path.to_owned();
    let now = state.now();
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            folder_sizes::invalidate_area(&transaction, &uid, area, &path, now)?;
            transaction.commit()?;
            Ok(())
        })
        .await
}
