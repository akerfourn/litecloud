use std::path::{Path, PathBuf};

use cap_std::fs::{Dir, Metadata};
use clap::Subcommand;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::error::{AppError, Result};
use crate::offline::{self as paths, files};
use files::Modified;
use manifest::{MANIFEST, MAX_MANIFEST_BYTES, Record, Snapshot, Stats};
use paths::{LockedData, MAX_NODES, NewDirectory, open_directory};

mod manifest;
#[cfg(test)]
mod tests;

#[derive(Subcommand)]
pub enum BackupCommand {
    /// Copier le stockage à l'arrêt vers un nouveau répertoire privé.
    Create {
        output: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Vérifier en lecture seule tous les contenus d'une sauvegarde.
    Verify {
        snapshot: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Restaurer vers un stockage neuf en révoquant les anciens accès.
    Restore {
        snapshot: PathBuf,
        destination: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Serialize)]
pub struct Report {
    #[serde(flatten)]
    pub stats: Stats,
    pub revoked_accesses: u64,
}

pub fn execute(command: BackupCommand) -> Result<(Report, bool)> {
    match command {
        BackupCommand::Create { output, json } => {
            let source = std::env::var_os("LITECLOUD_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("data"));
            Ok((create(&source, &output)?, json))
        }
        BackupCommand::Verify { snapshot, json } => Ok((
            Report {
                stats: verify(&snapshot)?.stats,
                revoked_accesses: 0,
            },
            json,
        )),
        BackupCommand::Restore {
            snapshot,
            destination,
            json,
        } => Ok((restore(&snapshot, &destination)?, json)),
    }
}

fn require_dataset(directory: &Dir) -> Result<()> {
    let database = directory.symlink_metadata("litecloud.sqlite3")?;
    let users = directory.symlink_metadata("users")?;
    if !database.is_file() || database.is_symlink() || !users.is_dir() || users.is_symlink() {
        return Err(AppError::bad_request(
            "Le dossier ne contient pas un stockage LiteCloud valide.",
        ));
    }
    Ok(())
}

fn create(source: &Path, output: &Path) -> Result<Report> {
    let source = LockedData::open(source)?;
    require_dataset(&source.directory)?;
    let mut target = NewDirectory::create(output, &source.path)?;
    paths::private_directory(target.directory(), "data")?;
    let payload = target.directory().open_dir("data")?;
    drop(paths::new_file(target.directory(), MANIFEST)?);
    let mut ledger = manifest::create(&target.path.join(MANIFEST))?;
    let transaction = ledger.transaction()?;
    let mut stats = Stats::default();
    let mut remaining = MAX_NODES;
    let target_identity =
        same_file::Handle::from_file(target.directory().try_clone()?.into_std_file())?;
    paths::walk(
        &source.directory,
        "",
        &mut remaining,
        Some(&target_identity),
        &mut |path, metadata| {
            let modified = Modified::from_time(metadata.modified()?.into_std())?;
            let record = if metadata.is_dir() {
                files::directory(&payload, path, modified)?;
                Record {
                    directory: true,
                    size: 0,
                    hash: String::new(),
                    modified,
                }
            } else {
                let (size, hash) = files::copy(&source.directory, &payload, path, modified)?;
                Record {
                    directory: false,
                    size,
                    hash,
                    modified,
                }
            };
            manifest::insert(&transaction, path, &record)?;
            stats.add(&record)
        },
    )?;
    transaction.commit()?;
    ledger.close().map_err(|(_, error)| error)?;
    paths::sync(&payload)?;
    let (_, manifest_sha256) = files::hash(target.directory(), MANIFEST, MAX_MANIFEST_BYTES)?;
    Snapshot {
        version: 1,
        stats,
        manifest_sha256,
    }
    .write(target.directory())?;
    target.commit()?;
    Ok(Report {
        stats,
        revoked_accesses: 0,
    })
}

struct Verified {
    root: Dir,
    payload: Dir,
    ledger: Connection,
    snapshot: Snapshot,
    stats: Stats,
}

fn verify(path: &Path) -> Result<Verified> {
    let canonical = path.canonicalize()?;
    let root = open_directory(path)?;
    for item in root.entries()? {
        let name = item?.file_name();
        if name != "data" && name != MANIFEST && name != "snapshot.json" {
            return Err(AppError::bad_request(
                "Objet inattendu dans le répertoire de sauvegarde.",
            ));
        }
    }
    let snapshot = Snapshot::read(&root)?;
    let metadata = root.symlink_metadata("data")?;
    if !metadata.is_dir() || metadata.is_symlink() {
        return Err(AppError::bad_request("Contenu de sauvegarde invalide."));
    }
    let payload = root.open_dir("data")?;
    require_dataset(&payload)?;
    let ledger = manifest::open(&canonical.join(MANIFEST))?;
    let nodes: i64 = ledger.query_row("SELECT COUNT(*) FROM entries", [], |row| row.get(0))?;
    if nodes < 0
        || nodes as u64
            != snapshot
                .stats
                .files
                .saturating_add(snapshot.stats.directories)
        || nodes > MAX_NODES as i64
    {
        return Err(AppError::bad_request(
            "Inventaire de sauvegarde incohérent.",
        ));
    }
    let mut stats = Stats::default();
    let mut remaining = MAX_NODES;
    paths::walk(&payload, "", &mut remaining, None, &mut |path, metadata| {
        let record = manifest::record(&ledger, path)?;
        verify_record(&payload, path, metadata, &record)?;
        stats.add(&record)
    })?;
    if stats != snapshot.stats {
        return Err(AppError::bad_request(
            "La sauvegarde contient des objets manquants ou inattendus.",
        ));
    }
    Ok(Verified {
        root,
        payload,
        ledger,
        snapshot,
        stats,
    })
}

fn verify_record(root: &Dir, path: &str, metadata: &Metadata, record: &Record) -> Result<()> {
    if metadata.is_dir() != record.directory || (!record.directory && metadata.len() != record.size)
    {
        return Err(AppError::bad_request(
            "Un objet de la sauvegarde a été altéré.",
        ));
    }
    if !record.directory {
        let (size, hash) = files::hash(root, path, record.size)?;
        if size != record.size || hash != record.hash {
            return Err(AppError::bad_request(
                "Le contenu de la sauvegarde a été altéré.",
            ));
        }
    }
    Ok(())
}

fn restore(source: &Path, destination: &Path) -> Result<Report> {
    let verified = verify(source)?;
    restore_verified(verified, source, destination)
}

fn restore_verified(verified: Verified, source: &Path, destination: &Path) -> Result<Report> {
    let mut target = NewDirectory::create(destination, source)?;
    let _lock = paths::lock(target.directory())?;
    let mut remaining = MAX_NODES;
    let mut copied = Stats::default();
    let target_identity =
        same_file::Handle::from_file(target.directory().try_clone()?.into_std_file())?;
    paths::walk(
        &verified.payload,
        "",
        &mut remaining,
        Some(&target_identity),
        &mut |path, metadata| {
            let record = manifest::record(&verified.ledger, path)?;
            if metadata.is_dir() != record.directory {
                return Err(AppError::bad_request(
                    "La sauvegarde a changé pendant la restauration.",
                ));
            }
            if record.directory {
                files::directory(target.directory(), path, record.modified)?;
            } else {
                let (size, hash) =
                    files::copy(&verified.payload, target.directory(), path, record.modified)?;
                if size != record.size || hash != record.hash {
                    return Err(AppError::bad_request(
                        "La sauvegarde a changé pendant la restauration.",
                    ));
                }
            }
            copied.add(&record)
        },
    )?;
    if copied != verified.stats {
        return Err(AppError::bad_request(
            "La sauvegarde a changé pendant la restauration.",
        ));
    }
    verified.snapshot.check_manifest(&verified.root)?;
    let revoked_accesses = revoke_restored_access(&target.path.join("litecloud.sqlite3"))?;
    target.commit()?;
    Ok(Report {
        stats: verified.stats,
        revoked_accesses,
    })
}

fn revoke_restored_access(path: &Path) -> Result<u64> {
    let mut connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;",
    )?;
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let integrity: String = connection.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    let broken_references = connection.prepare("PRAGMA foreign_key_check")?.exists([])?;
    if !(1..=crate::database::SCHEMA_VERSION).contains(&version)
        || integrity != "ok"
        || broken_references
    {
        return Err(AppError::bad_request(
            "La base sauvegardée est endommagée ou incompatible.",
        ));
    }
    if version >= 3 {
        validate_mfa_key(path, &connection)?;
    }
    let transaction = connection.transaction()?;
    let sessions = transaction.execute("DELETE FROM sessions", [])?;
    let tokens = transaction.execute("DELETE FROM app_tokens", [])?;
    let flows = transaction.execute("DELETE FROM login_flows", [])?;
    let links = if version >= 7 {
        transaction.execute("DELETE FROM account_links", [])?
    } else {
        0
    };
    let shares = if version >= 8 {
        transaction.execute("DELETE FROM public_shares", [])?
    } else {
        0
    };
    if version >= 3 {
        transaction.execute("DELETE FROM login_challenges", [])?;
        transaction.execute("DELETE FROM totp_setups", [])?;
    }
    transaction.commit()?;
    connection.close().map_err(|(_, error)| error)?;
    Ok((sessions + tokens + flows + links + shares) as u64)
}

fn validate_mfa_key(database: &Path, connection: &Connection) -> Result<()> {
    let root = database.parent().ok_or_else(AppError::internal)?;
    let mut active: bool =
        connection.query_row("SELECT EXISTS(SELECT 1 FROM totp_credentials)", [], |row| {
            row.get(0)
        })?;
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version >= 8 {
        active |=
            connection.query_row("SELECT EXISTS(SELECT 1 FROM public_shares)", [], |row| {
                row.get::<_, bool>(0)
            })?;
    }
    if !active && !root.join(".mfa-key").try_exists()? {
        return Ok(());
    }
    let key = crate::mfa::crypto::Key::load(root, &crate::security::Secrets::default(), true)?;
    let mut statement = connection.prepare("SELECT user_id, secret FROM totp_credentials")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    for row in rows {
        let (user, secret) = row?;
        key.decrypt(&user, &secret)?;
    }
    if version >= 8 {
        let mut statement =
            connection.prepare("SELECT user_id, token_hash, token_secret FROM public_shares")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (owner, hash, secret) = row?;
            let decrypted = key.decrypt_share(&format!("{owner}:{hash}"), &secret)?;
            if crate::security::digest(&crate::security::hex(&decrypted)) != hash {
                return Err(AppError::internal());
            }
        }
    }
    Ok(())
}
