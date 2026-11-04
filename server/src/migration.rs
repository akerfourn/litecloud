use std::{
    collections::HashSet,
    io::Read,
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};
use clap::Subcommand;
use serde::{Deserialize, Serialize};

use crate::{
    error::{AppError, Result},
    paths::validate_path,
    security::validate_username,
    storage::{MAX_ENTRIES, MAX_OBJECTS, disk_path},
};

#[cfg(test)]
mod tests;

#[derive(Subcommand)]
pub enum MigrationCommand {
    /// Inventorier les fichiers locaux Nextcloud sans modifier les instances.
    Inspect {
        source: PathBuf,
        mapping: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    version: u32,
    users: Vec<Account>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Account {
    source_user: String,
    username: String,
    quota: u64,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub files: u64,
    pub directories: u64,
    pub bytes: u64,
}

#[derive(Debug, Serialize)]
struct Inventory {
    #[serde(flatten)]
    account: Account,
    #[serde(flatten)]
    totals: Totals,
    quota_exceeded: bool,
}

#[derive(Debug, Serialize)]
pub struct Report {
    version: u32,
    users: Vec<Inventory>,
    pub totals: Totals,
    pub quotas_exceeded: usize,
}

pub fn execute(command: MigrationCommand) -> Result<(Report, bool)> {
    match command {
        MigrationCommand::Inspect {
            source,
            mapping,
            json,
        } => Ok((inspect(&source, &mapping)?, json)),
    }
}

fn mapping(path: &Path) -> Result<Mapping> {
    let mapping: Mapping = serde_json::from_reader(std::fs::File::open(path)?.take(1_048_577))
        .map_err(|_| AppError::bad_request("Correspondance de comptes invalide."))?;
    if mapping.version != 1 || mapping.users.is_empty() || mapping.users.len() > 1000 {
        return Err(AppError::bad_request(
            "Version ou nombre de comptes non pris en charge.",
        ));
    }
    let mut sources = HashSet::new();
    let mut targets = HashSet::new();
    for account in &mapping.users {
        validate_path(&account.source_user, false)?;
        validate_username(&account.username)?;
        if account.source_user.contains('/')
            || account.quota == 0
            || account.quota > i64::MAX as u64
            || !sources.insert(&account.source_user)
            || !targets.insert(&account.username)
        {
            return Err(AppError::bad_request(
                "Identifiant, quota ou correspondance de comptes invalide ou dupliqué.",
            ));
        }
    }
    Ok(mapping)
}

fn exists(root: &Dir, path: &str) -> Result<bool> {
    match root.symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn require_marker(root: &Dir) -> Result<()> {
    for marker in [".ncdata", ".ocdata"] {
        if exists(root, marker)? {
            let metadata = root.symlink_metadata(marker)?;
            if metadata.is_file() && !metadata.is_symlink() && metadata.len() <= 4096 {
                return Ok(());
            }
            return Err(AppError::bad_request("Marqueur Nextcloud invalide."));
        }
    }
    Err(AppError::bad_request(
        "Le dossier source doit contenir .ncdata ou .ocdata.",
    ))
}

fn refuse_encryption(root: &Dir) -> Result<()> {
    if exists(root, "files_encryption")? {
        return Err(AppError::bad_request(
            "Des clés de chiffrement Nextcloud sont présentes. Un export déchiffré est nécessaire.",
        ));
    }
    Ok(())
}

fn child_directory(root: &Dir, path: &str) -> Result<Dir> {
    let metadata = root.symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.is_symlink() {
        return Err(AppError::bad_request(
            "Un dossier de compte doit être un répertoire ordinaire.",
        ));
    }
    Ok(root.open_dir(path)?)
}

fn inspect(source: &Path, map: &Path) -> Result<Report> {
    let mapping = mapping(map)?;
    if std::fs::symlink_metadata(source)?.file_type().is_symlink() {
        return Err(AppError::bad_request(
            "La source ne doit pas être un lien symbolique.",
        ));
    }
    let root = Dir::open_ambient_dir(source, ambient_authority())?;
    require_marker(&root)?;
    refuse_encryption(&root)?;
    let mut report = Report {
        version: 1,
        users: Vec::new(),
        totals: Totals::default(),
        quotas_exceeded: 0,
    };
    for account in mapping.users {
        let home = child_directory(&root, &account.source_user)?;
        refuse_encryption(&home)?;
        let files = child_directory(&home, "files")?;
        let mut totals = Totals::default();
        let mut remaining = MAX_OBJECTS;
        scan(&files, "", &mut remaining, &mut totals)?;
        let quota_exceeded = totals.bytes > account.quota;
        report.totals.files += totals.files;
        report.totals.directories += totals.directories;
        report.totals.bytes = report
            .totals
            .bytes
            .checked_add(totals.bytes)
            .ok_or_else(|| AppError::bad_request("Volume total trop important."))?;
        if quota_exceeded {
            report.quotas_exceeded += 1;
        }
        report.users.push(Inventory {
            account,
            totals,
            quota_exceeded,
        });
    }
    Ok(report)
}

fn scan(root: &Dir, path: &str, remaining: &mut usize, totals: &mut Totals) -> Result<()> {
    for (count, item) in root.read_dir(disk_path(path))?.enumerate() {
        if count >= MAX_ENTRIES || *remaining == 0 {
            return Err(AppError::bad_request(
                "La source dépasse les limites de fichiers de LiteCloud.",
            ));
        }
        *remaining -= 1;
        let name = item?
            .file_name()
            .into_string()
            .map_err(|_| AppError::bad_request("Nom de fichier non UTF-8."))?;
        let child = if path.is_empty() {
            name
        } else {
            format!("{path}/{name}")
        };
        validate_path(&child, false)?;
        let metadata = root.symlink_metadata(&child)?;
        if metadata.is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
            return Err(AppError::bad_request(
                "Liens et fichiers spéciaux interdits dans la source.",
            ));
        }
        if metadata.is_dir() {
            totals.directories += 1;
            scan(root, &child, remaining, totals)?;
        } else {
            totals.files += 1;
            totals.bytes = totals
                .bytes
                .checked_add(metadata.len())
                .ok_or_else(|| AppError::bad_request("Volume du compte trop important."))?;
        }
    }
    Ok(())
}
