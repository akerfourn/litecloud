use std::{
    collections::HashSet,
    io::Read,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use cap_std::{
    ambient_authority,
    fs::{Dir, Metadata},
};
use clap::Subcommand;
use serde::{Deserialize, Serialize};

use crate::{
    error::{AppError, Result},
    security::validate_username,
    storage::{MAX_ENTRIES, MAX_OBJECTS, disk_path},
};

mod credentials;
mod diagnostics;
mod import;
#[cfg(test)]
mod import_tests;
mod moving;
mod prepare;
#[cfg(test)]
mod prepare_tests;
#[cfg(test)]
mod tests;

#[derive(Subcommand)]
pub enum MigrationCommand {
    /// Générer un mapping privé depuis les comptes exportés et les dossiers locaux.
    Prepare(prepare::PrepareRequest),
    /// Inventorier les fichiers locaux Nextcloud sans modifier les instances.
    Inspect {
        source: PathBuf,
        mapping: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Copier les comptes et fichiers locaux vers un stockage LiteCloud neuf.
    Import {
        source: PathBuf,
        mapping: PathBuf,
        accounts: PathBuf,
        destination: PathBuf,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    /// Déplacer les fichiers sur le même volume, avec journal de reprise (Linux).
    Move(moving::MoveRequest),
    /// Reprendre un déplacement à partir de son journal privé (Linux).
    Resume {
        journal: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Rendre les fichiers à Nextcloud arrêté, sans écraser de chemin (Linux).
    Rollback {
        journal: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    version: u32,
    users: Vec<Account>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Account {
    source_user: String,
    username: String,
    quota: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub files: u64,
    pub directories: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Inventory {
    #[serde(flatten)]
    account: Account,
    #[serde(flatten)]
    totals: Totals,
    quota_exceeded: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Report {
    version: u32,
    pub operation: String,
    users: Vec<Inventory>,
    pub totals: Totals,
    pub quotas_exceeded: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preparation: Option<prepare::Preparation>,
}

pub fn execute(command: MigrationCommand) -> Result<(Report, bool)> {
    match command {
        MigrationCommand::Prepare(request) => {
            let json = request.json;
            Ok((prepare::run(request)?, json))
        }
        MigrationCommand::Inspect {
            source,
            mapping,
            json,
        } => Ok((inspect(&source, &mapping)?, json)),
        MigrationCommand::Import {
            source,
            mapping,
            accounts,
            destination,
            dry_run,
            json,
        } => {
            let secrets = crate::security::Secrets::default();
            Ok((
                import::run(
                    &source,
                    &mapping,
                    &accounts,
                    &destination,
                    dry_run,
                    &secrets,
                )?,
                json,
            ))
        }
        MigrationCommand::Move(request) => {
            let json = request.json;
            Ok((
                moving::start(request, &crate::security::Secrets::default())?,
                json,
            ))
        }
        MigrationCommand::Resume { journal, json } => Ok((moving::recover(&journal, false)?, json)),
        MigrationCommand::Rollback { journal, json } => {
            Ok((moving::recover(&journal, true)?, json))
        }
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
        diagnostics::source_path(&account.source_user, "Identifiant Nextcloud")?;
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
    let root = open_source(source)?;
    let mut report = Report {
        version: 1,
        operation: "inspect".to_owned(),
        users: Vec::new(),
        totals: Totals::default(),
        quotas_exceeded: 0,
        preparation: None,
    };
    for account in mapping.users {
        let home = child_directory(&root, &account.source_user)?;
        refuse_encryption(&home)?;
        let files = child_directory(&home, "files")?;
        let mut totals = Totals::default();
        let mut remaining = MAX_OBJECTS;
        scan(
            &files,
            "",
            &mut remaining,
            &mut totals,
            None,
            &mut |_, _| Ok(()),
        )
        .inspect_err(|_| {
            let username = &account.source_user;
            match crate::language::Language::current() {
                crate::language::Language::En => {
                    eprintln!("Inventory interrupted for Nextcloud account {username:?}.");
                }
                crate::language::Language::Fr => {
                    eprintln!("Inventaire interrompu pour le compte Nextcloud {username:?}.");
                }
            }
        })?;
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

fn open_source(source: &Path) -> Result<Dir> {
    if std::fs::symlink_metadata(source)?.file_type().is_symlink() {
        return Err(AppError::bad_request(
            "La source ne doit pas être un lien symbolique.",
        ));
    }
    let root = Dir::open_ambient_dir(source, ambient_authority())?;
    if exists(&root, moving::SOURCE_GUARD)? {
        return Err(AppError::bad_request(
            "Ce stockage appartient déjà à un déplacement journalisé. Consultez son journal avant une autre migration.",
        ));
    }
    require_marker(&root)?;
    refuse_encryption(&root)?;
    Ok(root)
}

fn scan(
    root: &Dir,
    path: &str,
    remaining: &mut usize,
    totals: &mut Totals,
    forbidden: Option<&same_file::Handle>,
    visit: &mut impl FnMut(&str, &Metadata) -> Result<()>,
) -> Result<()> {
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
        diagnostics::source_path(&child, "Chemin relatif au dossier files")?;
        let metadata = root.symlink_metadata(&child)?;
        if metadata.is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
            return Err(AppError::bad_request(
                "Liens et fichiers spéciaux interdits dans la source.",
            ));
        }
        modified_seconds(&metadata)?;
        if metadata.len() > i64::MAX as u64 {
            return Err(AppError::bad_request(
                "Fichier trop volumineux pour l'index.",
            ));
        }
        if metadata.is_dir() {
            if let Some(forbidden) = forbidden {
                let identity =
                    same_file::Handle::from_file(root.open_dir(&child)?.into_std_file())?;
                if identity == *forbidden {
                    return Err(AppError::bad_request(
                        "La destination se trouve dans la source.",
                    ));
                }
            }
            totals.directories += 1;
            scan(root, &child, remaining, totals, forbidden, visit)?;
        } else {
            totals.files += 1;
            totals.bytes = totals
                .bytes
                .checked_add(metadata.len())
                .ok_or_else(|| AppError::bad_request("Volume du compte trop important."))?;
        }
        visit(&child, &metadata)?;
    }
    Ok(())
}

fn modified_seconds(metadata: &Metadata) -> Result<i64> {
    let seconds = metadata
        .modified()?
        .into_std()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| {
            AppError::bad_request("Date de fichier antérieure à 1970 non prise en charge.")
        })?
        .as_secs();
    i64::try_from(seconds).map_err(|_| AppError::bad_request("Date de fichier trop éloignée."))
}
