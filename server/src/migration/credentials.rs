use std::{
    collections::{HashMap, HashSet},
    io::{BufRead, BufReader, Read},
    path::Path,
};

use serde::{Deserialize, Deserializer};
use zeroize::{Zeroize, Zeroizing};

use crate::{
    error::{AppError, Result},
    security::validate_imported_hash,
};

const MAX_EXPORT_BYTES: u64 = 1_048_576;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExportedUser {
    pub uid: String,
    #[serde(default, rename = "display_name")]
    _display_name: Option<String>,
    #[serde(deserialize_with = "secret")]
    pub password_hash: Zeroizing<String>,
    #[serde(default)]
    pub quota: Option<String>,
}

fn secret<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Zeroizing<String>, D::Error> {
    String::deserialize(deserializer).map(Zeroizing::new)
}

pub(super) fn load<'a>(
    path: &Path,
    selected: impl IntoIterator<Item = &'a str>,
) -> Result<HashMap<String, Zeroizing<String>>> {
    let selected: HashSet<&str> = selected.into_iter().collect();
    let mut hashes = HashMap::new();
    for account in read(path)? {
        if selected.contains(account.uid.as_str()) {
            validate_imported_hash(&account.password_hash)?;
            hashes.insert(account.uid, account.password_hash);
        }
    }
    if hashes.len() != selected.len() {
        return Err(AppError::bad_request(
            "Un compte sélectionné est absent de l'export des empreintes.",
        ));
    }
    Ok(hashes)
}

pub(super) fn read(path: &Path) -> Result<Vec<ExportedUser>> {
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.is_symlink() || metadata.len() > MAX_EXPORT_BYTES {
        return Err(AppError::bad_request(
            "Export de comptes invalide ou trop volumineux.",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(AppError::bad_request(
                "L'export des empreintes doit être privé (chmod 600).",
            ));
        }
    }
    let mut input = BufReader::new(std::fs::File::open(path)?.take(MAX_EXPORT_BYTES + 1));
    let mut seen = HashSet::new();
    let mut accounts = Vec::new();
    let mut line = Zeroizing::new(String::new());
    let mut bytes = 0u64;
    loop {
        line.zeroize();
        let count = input.read_line(&mut line)?;
        if count == 0 {
            break;
        }
        bytes += count as u64;
        if bytes > MAX_EXPORT_BYTES || line.len() > 4096 {
            return Err(AppError::bad_request("Export de comptes trop volumineux."));
        }
        if line.trim().is_empty() {
            continue;
        }
        let account: ExportedUser = serde_json::from_str(&line).map_err(|_| {
            AppError::bad_request("L'export doit contenir un objet JSON par ligne.")
        })?;
        if account.uid.is_empty()
            || account.uid.len() > 255
            || !seen.insert(account.uid.clone())
            || seen.len() > 1000
        {
            return Err(AppError::bad_request(
                "Export de comptes ambigu ou trop volumineux.",
            ));
        }
        accounts.push(account);
    }
    Ok(accounts)
}
