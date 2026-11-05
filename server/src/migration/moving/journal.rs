use std::{
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

use cap_std::fs::{Dir, Metadata};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::{
    SOURCE_GUARD,
    access::{self, Attributes, Identity},
};
use crate::{
    error::{AppError, Result},
    migration::{Report, modified_seconds},
    offline::{self, LockedData},
    storage::valid_id,
};

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AccountMove {
    pub id: String,
    pub source_user: String,
    pub identity: Identity,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    pub version: u32,
    pub nonce: String,
    pub source: PathBuf,
    pub destination: PathBuf,
    pub source_identity: Identity,
    pub destination_identity: Identity,
    pub journal_identity: Identity,
    pub uid: u32,
    pub gid: u32,
    pub accounts: Vec<AccountMove>,
    pub report: Report,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct SourceGuard {
    version: u32,
    nonce: String,
    journal: PathBuf,
    journal_identity: Identity,
    destination_identity: Identity,
}

pub(super) struct Journal {
    pub root: LockedData,
    pub connection: Connection,
    pub plan: Plan,
    pub state: String,
}

pub(super) fn connection(path: &Path) -> Result<Connection> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    connection.busy_timeout(Duration::from_secs(2))?;
    connection.execute_batch(
        "PRAGMA journal_mode=DELETE;
         PRAGMA synchronous=FULL;
         PRAGMA foreign_keys=ON;
         PRAGMA trusted_schema=OFF;
         PRAGMA cache_size=-1024;",
    )?;
    Ok(connection)
}

pub(super) fn initialize(root: &Dir, path: &Path) -> Result<Connection> {
    drop(offline::new_file(root, "journal.sqlite3")?);
    let connection = connection(&path.join("journal.sqlite3"))?;
    connection.execute_batch(
        "CREATE TABLE job(id INTEGER PRIMARY KEY CHECK(id = 1), metadata TEXT NOT NULL, state TEXT NOT NULL);
         CREATE TABLE originals(
            user_id TEXT NOT NULL, path TEXT NOT NULL, directory INTEGER NOT NULL,
            device TEXT NOT NULL, inode TEXT NOT NULL, size INTEGER NOT NULL,
            modified INTEGER NOT NULL, nanos INTEGER NOT NULL,
            uid INTEGER NOT NULL, gid INTEGER NOT NULL, mode INTEGER NOT NULL,
            PRIMARY KEY(user_id, path), UNIQUE(device, inode)
         );
         PRAGMA user_version=1;"
    )?;
    Ok(connection)
}

pub(super) fn record(
    connection: &Connection,
    id: &str,
    path: &str,
    metadata: &Metadata,
) -> Result<()> {
    let identity = Identity::of(metadata);
    let attributes = Attributes::of(metadata);
    let modified = offline::files::Modified::from_time(metadata.modified()?.into_std())?;
    let size = if metadata.is_dir() { 0 } else { metadata.len() };
    connection.execute(
        "INSERT INTO originals(user_id, path, directory, device, inode, size, modified, nanos, uid, gid, mode)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![id, path, metadata.is_dir(), identity.device.to_string(), identity.inode.to_string(),
            i64::try_from(size).map_err(|_| AppError::internal())?, modified.seconds, modified.nanos,
            attributes.uid, attributes.gid, attributes.mode]
    ).map_err(|error| {
        if error.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) {
            return AppError::bad_request("Plusieurs chemins désignent le même objet physique. Aucun déplacement n'a commencé.");
        }
        error.into()
    })?;
    Ok(())
}

pub(super) fn save(connection: &Connection, plan: &Plan) -> Result<()> {
    let json = serde_json::to_string(plan).map_err(|_| AppError::internal())?;
    connection.execute(
        "INSERT INTO job(id, metadata, state) VALUES (1, ?1, 'prepared')",
        [json],
    )?;
    Ok(())
}

impl Journal {
    pub fn open(path: &Path) -> Result<Self> {
        access::trusted_journal(path)?;
        let root = LockedData::open(path)?;
        let connection = connection(&root.path.join("journal.sqlite3"))?;
        let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != 1 {
            return Err(AppError::bad_request(
                "Version de journal non prise en charge.",
            ));
        }
        let (size, state): (i64, String) = connection.query_row(
            "SELECT length(metadata), state FROM job WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        if !(0..=1_048_576).contains(&size)
            || !matches!(
                state.as_str(),
                "prepared" | "moving" | "complete" | "returning" | "returned"
            )
        {
            return Err(AppError::bad_request("Journal de déplacement invalide."));
        }
        let json: String =
            connection.query_row("SELECT metadata FROM job WHERE id = 1", [], |row| {
                row.get(0)
            })?;
        let plan: Plan = serde_json::from_str(&json)
            .map_err(|_| AppError::bad_request("Journal de déplacement invalide."))?;
        if plan.version != 1
            || !valid_id(&plan.nonce)
            || plan.journal_identity != Identity::of(&root.directory.dir_metadata()?)
            || !plan.source.is_absolute()
            || !plan.destination.is_absolute()
            || plan.accounts.is_empty()
            || plan.accounts.len() > 1000
            || plan.report.version != 1
            || plan.accounts.len() != plan.report.users.len()
        {
            return Err(AppError::bad_request(
                "Identité du journal de déplacement invalide.",
            ));
        }
        let mut ids = std::collections::HashSet::new();
        let mut users = std::collections::HashSet::new();
        for (account, inventory) in plan.accounts.iter().zip(&plan.report.users) {
            crate::paths::validate_path(&account.source_user, false)?;
            if !valid_id(&account.id)
                || account.source_user.contains('/')
                || !ids.insert(&account.id)
                || !users.insert(&account.source_user)
                || inventory.account.source_user != account.source_user
            {
                return Err(AppError::bad_request(
                    "Correspondance ambiguë dans le journal.",
                ));
            }
        }
        access::owner(plan.uid, plan.gid)?;
        Ok(Self {
            root,
            connection,
            plan,
            state,
        })
    }

    pub fn state(&mut self, state: &str) -> Result<()> {
        self.connection
            .execute("UPDATE job SET state = ?1 WHERE id = 1", [state])?;
        self.state = state.to_owned();
        Ok(())
    }

    pub fn source_guard(&self, source: &Dir) -> Result<()> {
        let expected = SourceGuard {
            version: 1,
            nonce: self.plan.nonce.clone(),
            journal: self.root.path.clone(),
            journal_identity: self.plan.journal_identity.clone(),
            destination_identity: self.plan.destination_identity.clone(),
        };
        match source.symlink_metadata(SOURCE_GUARD) {
            Ok(metadata) => {
                if !metadata.is_file() || metadata.is_symlink() || metadata.len() > 4096 {
                    return Err(AppError::bad_request(
                        "Verrou de migration Nextcloud invalide.",
                    ));
                }
                let guard: SourceGuard = serde_json::from_reader(source.open(SOURCE_GUARD)?)
                    .map_err(|_| {
                        AppError::bad_request("Verrou de migration Nextcloud invalide.")
                    })?;
                if guard != expected {
                    return Err(AppError::bad_request(
                        "La source est réservée par un autre journal de déplacement.",
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if self.state != "prepared" {
                    return Err(AppError::bad_request(
                        "Le verrou source a disparu. Vérifiez le stockage avant toute reprise.",
                    ));
                }
                // Publish a complete marker atomically; never leave a partially written JSON guard.
                let temporary = format!(".litecloud-move-{}.tmp", self.plan.nonce);
                self.clear_temporary_guard(source, &temporary)?;
                let mut file = offline::new_file(source, &temporary)?;
                serde_json::to_writer(&mut file, &expected).map_err(|_| AppError::internal())?;
                file.write_all(b"\n")?;
                file.sync_all()?;
                drop(file);
                access::rename(source, &temporary, source, SOURCE_GUARD)?;
            }
            Err(error) => return Err(error.into()),
        }
        Ok(())
    }

    fn clear_temporary_guard(&self, source: &Dir, path: &str) -> Result<()> {
        use cap_std::fs::MetadataExt;
        match source.symlink_metadata(path) {
            Ok(metadata) => {
                if !metadata.is_file()
                    || metadata.is_symlink()
                    || metadata.nlink() != 1
                    || metadata.len() > 4096
                    || metadata.mode() & 0o077 != 0
                    || metadata.uid() != rustix::process::geteuid().as_raw()
                {
                    return Err(AppError::bad_request(
                        "Marqueur temporaire inattendu. Aucun fichier n'a été écrasé.",
                    ));
                }
                source.remove_file(path)?;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        Ok(())
    }

    pub fn validate_entry(&self, id: &str, path: &str, metadata: &Metadata) -> Result<()> {
        let identity = Identity::of(metadata);
        let modified = offline::files::Modified::from_time(metadata.modified()?.into_std())?;
        let size = if metadata.is_dir() { 0 } else { metadata.len() };
        let matches: bool = self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM originals WHERE user_id = ?1 AND path = ?2 AND directory = ?3
             AND device = ?4 AND inode = ?5 AND size = ?6 AND modified = ?7 AND nanos = ?8)",
            params![id, path, metadata.is_dir(), identity.device.to_string(), identity.inode.to_string(),
                i64::try_from(size).map_err(|_| AppError::internal())?, modified.seconds, modified.nanos], |row| row.get(0)
        )?;
        if !matches {
            return Err(AppError::bad_request(
                "La source a changé depuis l'inventaire. Le stockage reste bloqué ; utilisez le journal pour revenir en arrière.",
            ));
        }
        Ok(())
    }

    pub fn original(&self, id: &str, metadata: &Metadata) -> Result<Option<Attributes>> {
        let identity = Identity::of(metadata);
        Ok(self.connection.query_row(
            "SELECT uid, gid, mode FROM originals WHERE user_id = ?1 AND directory = ?2 AND device = ?3 AND inode = ?4",
            params![id, metadata.is_dir(), identity.device.to_string(), identity.inode.to_string()],
            |row| Ok(Attributes {uid: row.get(0)?, gid: row.get(1)?, mode: row.get(2)?})
        ).optional()?)
    }

    pub fn count(&self, id: &str) -> Result<u64> {
        let count: i64 = self.connection.query_row(
            "SELECT COUNT(*) FROM originals WHERE user_id = ?1",
            [id],
            |row| row.get(0),
        )?;
        u64::try_from(count).map_err(|_| AppError::internal())
    }

    pub fn returned(&mut self, report: &Report) -> Result<()> {
        self.plan.report = report.clone();
        let json = serde_json::to_string(&self.plan).map_err(|_| AppError::internal())?;
        self.connection.execute(
            "UPDATE job SET metadata = ?1, state = 'returned' WHERE id = 1",
            [json],
        )?;
        self.state = "returned".to_owned();
        Ok(())
    }

    pub fn index(
        database: &Connection,
        id: &str,
        path: &str,
        metadata: &Metadata,
        generation: &str,
    ) -> Result<()> {
        let size = if metadata.is_dir() { 0 } else { metadata.len() };
        database.execute(
            "INSERT INTO entries(user_id, path, is_directory, size, modified, etag) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, path, metadata.is_dir(), i64::try_from(size).map_err(|_| AppError::internal())?, modified_seconds(metadata)?, generation]
        )?;
        Ok(())
    }
}
