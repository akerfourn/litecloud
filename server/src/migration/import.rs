use std::{io::Write, path::Path};

use cap_std::fs::{Dir, Metadata};
use rusqlite::{Connection, params};

use super::{
    Inventory, Report, Totals, child_directory, credentials, inspect, modified_seconds, scan,
};
use crate::{
    database,
    error::{AppError, Result},
    offline::{
        self, NewDirectory,
        files::{self, Modified},
    },
    security::Secrets,
    storage::{MAX_OBJECTS, valid_id},
};

pub(super) fn run(
    source: &Path,
    map: &Path,
    accounts: &Path,
    destination: &Path,
    dry_run: bool,
    secrets: &Secrets,
) -> Result<Report> {
    let mut report = inspect(source, map)?;
    if report.quotas_exceeded != 0 {
        return Err(AppError::bad_request(
            "Les quotas choisis ne permettent pas de reprendre tous les fichiers.",
        ));
    }
    if report.totals.files + report.totals.directories > offline::MAX_NODES as u64 {
        return Err(AppError::bad_request("Trop d'objets pour cette migration."));
    }
    let mut hashes = credentials::load(
        accounts,
        report
            .users
            .iter()
            .map(|user| user.account.source_user.as_str()),
    )?;
    offline::validate_destination(destination, source)?;
    report.operation = "import-dry-run".to_owned();
    if dry_run {
        return Ok(report);
    }
    let source_root = offline::open_directory(source)?;
    let mut target = NewDirectory::create(destination, source)?;
    let lock = offline::lock(target.directory())?;
    let mut pending = offline::new_file(target.directory(), ".migration-pending")?;
    pending.write_all(b"LiteCloud migration in progress\n")?;
    pending.sync_all()?;
    drop(pending);
    offline::sync(target.directory())?;
    offline::private_directory(target.directory(), "users")?;
    let mut connection = database::open_connection(&target.path.join("litecloud.sqlite3"))?;
    let identity = same_file::Handle::from_file(target.directory().try_clone()?.into_std_file())?;
    let transaction = connection.transaction()?;
    let importer = AccountImporter {
        source: &source_root,
        target: target.directory(),
        secrets,
        forbidden: &identity,
        connection: &transaction,
    };
    for planned in &report.users {
        let hash = hashes
            .remove(&planned.account.source_user)
            .ok_or_else(AppError::internal)?;
        importer.copy(planned, &hash)?;
    }
    offline::sync(&target.directory().open_dir("users")?)?;
    transaction.commit()?;
    connection.close().map_err(|(_, error)| error)?;
    target.directory().remove_file(".migration-pending")?;
    target.commit()?;
    drop(lock);
    report.operation = "import".to_owned();
    Ok(report)
}

struct AccountImporter<'a> {
    source: &'a Dir,
    target: &'a Dir,
    secrets: &'a Secrets,
    forbidden: &'a same_file::Handle,
    connection: &'a Connection,
}

impl AccountImporter<'_> {
    fn copy(&self, planned: &Inventory, hash: &str) -> Result<()> {
        let account = &planned.account;
        let target = self.target;
        let connection = self.connection;
        let id = (self.secrets.random)()?;
        let generation = (self.secrets.random)()?;
        if !valid_id(&id) {
            return Err(AppError::internal());
        }
        let home = child_directory(self.source, &account.source_user)?;
        super::refuse_encryption(&home)?;
        let source_files = child_directory(&home, "files")?;
        let root = format!("users/{id}");
        for directory in ["files", "temporary", "trash", "chunks"] {
            offline::private_directory(target, &format!("{root}/{directory}"))?;
        }
        let destination = target.open_dir(format!("{root}/files"))?;
        connection.execute(
            "INSERT INTO users(id, username, password_hash, quota, enabled, created_at)
        VALUES (?1, ?2, ?3, ?4, 0, ?5)",
            params![
                id,
                account.username,
                hash,
                account.quota as i64,
                (self.secrets.now)()
            ],
        )?;
        let mut upsert = connection.prepare(
            "INSERT INTO entries(user_id, path, is_directory, size, modified, etag)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        upsert.execute(params![
            id,
            "",
            true,
            0i64,
            (self.secrets.now)(),
            generation
        ])?;
        let mut remaining = MAX_OBJECTS;
        let mut copied = Totals::default();
        let mut remaining_bytes = planned.totals.bytes;
        scan(
            &source_files,
            "",
            &mut remaining,
            &mut copied,
            Some(self.forbidden),
            &mut |path, metadata| {
                if metadata.is_file() {
                    remaining_bytes =
                        remaining_bytes.checked_sub(metadata.len()).ok_or_else(|| {
                            AppError::bad_request("La source a changé pendant l'import.")
                        })?;
                }
                copy_entry(&source_files, &destination, path, metadata)?;
                let size = if metadata.is_dir() { 0 } else { metadata.len() };
                upsert.execute(params![
                    id,
                    path,
                    metadata.is_dir(),
                    i64::try_from(size).map_err(|_| AppError::internal())?,
                    modified_seconds(metadata)?,
                    generation
                ])?;
                Ok(())
            },
        )?;
        if copied != planned.totals {
            return Err(AppError::bad_request(
                "La source a changé pendant l'import.",
            ));
        }
        offline::sync(&destination)?;
        offline::sync(&target.open_dir(root)?)?;
        Ok(())
    }
}

fn copy_entry(source: &Dir, destination: &Dir, path: &str, metadata: &Metadata) -> Result<()> {
    let modified = Modified::from_time(metadata.modified()?.into_std())?;
    if metadata.is_dir() {
        files::directory(destination, path, modified)?;
    } else {
        let (bytes, _) = files::copy(source, destination, path, modified)?;
        let after = source.symlink_metadata(path)?;
        if bytes != metadata.len() || after.modified()? != metadata.modified()? {
            return Err(AppError::bad_request(
                "La source a changé pendant l'import.",
            ));
        }
    }
    Ok(())
}
