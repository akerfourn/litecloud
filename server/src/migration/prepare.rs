use std::{collections::HashSet, io::Write, path::PathBuf};

use cap_std::fs::Dir;
use clap::Args;
use serde::{Deserialize, Serialize};

use super::{Account, Mapping, Report, child_directory, credentials, exists, inspect, open_source};
use crate::{
    error::{AppError, Result},
    offline::{self, NewDirectory},
    security::{validate_imported_hash, validate_username},
    storage::MAX_ENTRIES,
};

mod quota;

#[derive(Args)]
pub struct PrepareRequest {
    pub source: PathBuf,
    pub accounts: PathBuf,
    pub destination: PathBuf,
    /// Plafond explicite pour les comptes dont le quota Nextcloud est illimité ou absent.
    #[arg(long)]
    pub fallback_quota_gib: Option<u64>,
    #[arg(long)]
    pub json: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Preparation {
    pub directory: PathBuf,
    pub source: PathBuf,
    pub skipped: Vec<SkippedAccount>,
    pub unmapped_sources: Vec<String>,
    pub fallback_quota_users: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SkippedAccount {
    pub source_user: String,
    pub reason: String,
}

pub(super) fn run(request: PrepareRequest) -> Result<Report> {
    let root = open_source(&request.source)?;
    let exports = credentials::read(&request.accounts)?;
    let fallback = quota::fallback(request.fallback_quota_gib)?;
    let mut mapping = Mapping {
        version: 1,
        users: Vec::new(),
    };
    let mut credentials = Vec::new();
    let mut preparation = Preparation {
        directory: request.destination.clone(),
        source: request.source.canonicalize()?,
        skipped: Vec::new(),
        unmapped_sources: unmapped(&root, &exports)?,
        fallback_quota_users: Vec::new(),
    };
    for account in &exports {
        super::diagnostics::source_path(&account.uid, "Identifiant Nextcloud")?;
        if account.uid.contains('/') {
            return Err(AppError::bad_request(
                "Un identifiant source contient plusieurs composants.",
            ));
        }
        if let Some(reason) = missing_files(&root, &account.uid)? {
            preparation.skipped.push(SkippedAccount {
                source_user: account.uid.clone(),
                reason: reason.to_owned(),
            });
            continue;
        }
        validate_username(&account.uid).map_err(|_| AppError::bad_request(
            "Un identifiant Nextcloud est incompatible avec LiteCloud. Utilisez un mapping manuel ; aucun nom n'a été changé.",
        ))?;
        validate_imported_hash(&account.password_hash)?;
        let (quota, replaced) = quota::resolve(account.quota.as_deref(), fallback)?;
        if replaced {
            preparation.fallback_quota_users.push(account.uid.clone());
        }
        mapping.users.push(Account {
            source_user: account.uid.clone(),
            username: account.uid.clone(),
            quota,
        });
        credentials.push(account);
    }
    if mapping.users.is_empty() {
        return Err(AppError::bad_request(
            "Aucun compte exporté ne possède un dossier files local.",
        ));
    }
    let mut output = NewDirectory::create(&request.destination, &request.source)?;
    write_json(output.directory(), "mapping.json", &mapping)?;
    write_credentials(output.directory(), &credentials)?;
    let mut report = inspect(&request.source, &output.path.join("mapping.json"))?;
    preparation.directory = output.path.clone();
    report.operation = "prepare".to_owned();
    report.preparation = Some(preparation);
    write_json(output.directory(), "report.json", &report)?;
    output.commit()?;
    Ok(report)
}

fn missing_files(root: &Dir, uid: &str) -> Result<Option<&'static str>> {
    if !exists(root, uid)? {
        return Ok(Some("Dossier de compte absent"));
    }
    let home = child_directory(root, uid)?;
    super::refuse_encryption(&home)?;
    if !exists(&home, "files")? {
        return Ok(Some("Dossier files absent"));
    }
    child_directory(&home, "files")?;
    Ok(None)
}

fn unmapped(root: &Dir, accounts: &[credentials::ExportedUser]) -> Result<Vec<String>> {
    let known: HashSet<_> = accounts
        .iter()
        .map(|account| account.uid.as_str())
        .collect();
    let mut found = Vec::new();
    for (count, item) in root.entries()?.enumerate() {
        if count >= MAX_ENTRIES {
            return Err(AppError::bad_request(
                "Trop de dossiers à la racine Nextcloud.",
            ));
        }
        let item = item?;
        let name = item
            .file_name()
            .into_string()
            .map_err(|_| AppError::bad_request("Nom de dossier non UTF-8."))?;
        if known.contains(name.as_str()) || name.starts_with("appdata_") {
            continue;
        }
        let metadata = root.symlink_metadata(&name)?;
        if metadata.is_dir() && !metadata.is_symlink() {
            let home = child_directory(root, &name)?;
            if exists(&home, "files")? {
                found.push(name);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn write_json(root: &Dir, name: &str, value: &impl Serialize) -> Result<()> {
    let mut file = offline::new_file(root, name)?;
    serde_json::to_writer_pretty(&mut file, value).map_err(|_| AppError::internal())?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}

fn write_credentials(root: &Dir, accounts: &[&credentials::ExportedUser]) -> Result<()> {
    #[derive(Serialize)]
    struct Credential<'a> {
        uid: &'a str,
        password_hash: &'a str,
    }
    let mut file = offline::new_file(root, "users.jsonl")?;
    for account in accounts {
        serde_json::to_writer(
            &mut file,
            &Credential {
                uid: &account.uid,
                password_hash: &account.password_hash,
            },
        )
        .map_err(|_| AppError::internal())?;
        file.write_all(b"\n")?;
    }
    file.sync_all()?;
    Ok(())
}
