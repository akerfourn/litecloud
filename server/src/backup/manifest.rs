use std::{
    io::{Read, Write},
    path::Path,
};

use cap_std::fs::Dir;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::{
    files::{self, Modified},
    paths::{MAX_NODES, new_file, validate_relative},
};
use crate::error::{AppError, Result};

pub const MANIFEST: &str = "manifest.sqlite3";
pub const MAX_MANIFEST_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stats {
    pub files: u64,
    pub directories: u64,
    pub bytes: u64,
}

impl Stats {
    pub fn add(&mut self, entry: &Record) -> Result<()> {
        if entry.directory {
            self.directories += 1;
        } else {
            self.files += 1;
            self.bytes = self
                .bytes
                .checked_add(entry.size)
                .ok_or_else(AppError::internal)?;
        }
        if self.files + self.directories > MAX_NODES as u64 {
            return Err(AppError::bad_request("Trop d'objets dans la sauvegarde."));
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub version: u32,
    pub stats: Stats,
    pub manifest_sha256: String,
}

impl Snapshot {
    pub fn read(root: &Dir) -> Result<Self> {
        let metadata = root.symlink_metadata("snapshot.json")?;
        if !metadata.is_file() || metadata.is_symlink() || metadata.len() > 4096 {
            return Err(AppError::bad_request("Marqueur de sauvegarde invalide."));
        }
        let snapshot: Self = serde_json::from_reader(root.open("snapshot.json")?.take(4097))
            .map_err(|_| AppError::bad_request("Sauvegarde incomplète ou format invalide."))?;
        if snapshot.version != 1 || snapshot.manifest_sha256.len() != 64 {
            return Err(AppError::bad_request(
                "Version de sauvegarde non prise en charge.",
            ));
        }
        snapshot.check_manifest(root)?;
        Ok(snapshot)
    }

    pub fn check_manifest(&self, root: &Dir) -> Result<()> {
        let (_, hash) = files::hash(root, MANIFEST, MAX_MANIFEST_BYTES)?;
        if hash != self.manifest_sha256 {
            return Err(AppError::bad_request(
                "Le manifeste de la sauvegarde a été altéré.",
            ));
        }
        Ok(())
    }

    pub fn write(&self, root: &Dir) -> Result<()> {
        let mut file = new_file(root, "snapshot.json")?;
        file.write_all(&serde_json::to_vec_pretty(self).map_err(|_| AppError::internal())?)?;
        file.sync_all()?;
        Ok(())
    }
}

pub struct Record {
    pub directory: bool,
    pub size: u64,
    pub hash: String,
    pub modified: Modified,
}

pub fn create(path: &Path) -> Result<Connection> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.execute_batch(
        "PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA cache_size=-1024;
         CREATE TABLE entries(path TEXT PRIMARY KEY, directory INTEGER NOT NULL, size INTEGER NOT NULL,
         hash TEXT NOT NULL, modified INTEGER NOT NULL, nanos INTEGER NOT NULL) WITHOUT ROWID;
         PRAGMA user_version=1;",
    )?;
    Ok(connection)
}

pub fn open(path: &Path) -> Result<Connection> {
    let mut uri = url::Url::from_file_path(path)
        .map_err(|_| AppError::bad_request("Chemin de manifeste invalide."))?;
    uri.set_query(Some("immutable=1"));
    let connection = Connection::open_with_flags(
        uri.as_str(),
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.execute_batch("PRAGMA trusted_schema=OFF; PRAGMA cache_size=-1024;")?;
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let integrity: String = connection.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    if version != 1 || integrity != "ok" {
        return Err(AppError::bad_request("Manifeste de sauvegarde endommagé."));
    }
    Ok(connection)
}

pub fn insert(connection: &Connection, path: &str, record: &Record) -> Result<()> {
    connection.execute(
        "INSERT INTO entries(path, directory, size, hash, modified, nanos) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![path, record.directory, i64::try_from(record.size).map_err(|_| AppError::internal())?, record.hash, record.modified.seconds, record.modified.nanos],
    )?;
    Ok(())
}

pub fn record(connection: &Connection, path: &str) -> Result<Record> {
    validate_relative(path)?;
    let record = connection
        .query_row(
            "SELECT directory, size, hash, modified, nanos FROM entries WHERE path = ?1",
            [path],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, u32>(4)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| {
            AppError::bad_request("Un objet de la sauvegarde est absent du manifeste.")
        })?;
    if !matches!(record.0, 0 | 1)
        || record.1 < 0
        || (record.0 == 0 && record.2.len() != 64)
        || (record.0 == 1 && (record.1 != 0 || !record.2.is_empty()))
    {
        return Err(AppError::bad_request("Entrée de sauvegarde invalide."));
    }
    let modified = Modified {
        seconds: record.3,
        nanos: record.4,
    };
    modified.time()?;
    Ok(Record {
        directory: record.0 == 1,
        size: record.1 as u64,
        hash: record.2,
        modified,
    })
}
