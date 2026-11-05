use std::{
    io::{Read, Write},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use cap_std::fs::Dir;
use sha2::{Digest, Sha256};

use super::{new_file, private_directory};
use crate::{
    error::{AppError, Result},
    security::hex,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modified {
    pub seconds: i64,
    pub nanos: u32,
}

impl Modified {
    pub fn from_time(time: SystemTime) -> Result<Self> {
        match time.duration_since(UNIX_EPOCH) {
            Ok(duration) => Ok(Self {
                seconds: i64::try_from(duration.as_secs()).map_err(|_| AppError::internal())?,
                nanos: duration.subsec_nanos(),
            }),
            Err(error) => {
                let duration = error.duration();
                let seconds =
                    i64::try_from(duration.as_secs()).map_err(|_| AppError::internal())?;
                if duration.subsec_nanos() == 0 {
                    return Ok(Self {
                        seconds: -seconds,
                        nanos: 0,
                    });
                }
                Ok(Self {
                    seconds: -seconds - 1,
                    nanos: 1_000_000_000 - duration.subsec_nanos(),
                })
            }
        }
    }

    pub fn time(self) -> Result<SystemTime> {
        if self.nanos >= 1_000_000_000 {
            return Err(AppError::bad_request("Date de sauvegarde invalide."));
        }
        let time = if self.seconds >= 0 {
            UNIX_EPOCH.checked_add(Duration::from_secs(self.seconds as u64))
        } else {
            UNIX_EPOCH.checked_sub(Duration::from_secs(self.seconds.unsigned_abs()))
        };
        time.and_then(|time| time.checked_add(Duration::from_nanos(u64::from(self.nanos))))
            .ok_or_else(|| AppError::bad_request("Date de sauvegarde invalide."))
    }
}

pub fn directory(destination: &Dir, path: &str, modified: Modified) -> Result<()> {
    private_directory(destination, path)?;
    #[cfg(unix)]
    {
        let file = destination.open(path)?.into_std();
        file.set_modified(modified.time()?)?;
        file.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = modified;
    Ok(())
}

pub fn copy(
    source: &Dir,
    destination: &Dir,
    path: &str,
    modified: Modified,
) -> Result<(u64, String)> {
    if let Some((parent, _)) = path.rsplit_once('/') {
        private_directory(destination, parent)?;
    }
    let mut input = source.open(path)?.into_std();
    let before = input.metadata()?;
    let mut output = new_file(destination, path)?;
    let mut digest = Sha256::new();
    let mut bytes = 0u64;
    let mut buffer = [0u8; 65536];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        bytes = bytes
            .checked_add(count as u64)
            .ok_or_else(AppError::internal)?;
        if bytes > before.len() {
            return Err(AppError::bad_request(
                "La source a changé pendant la sauvegarde.",
            ));
        }
        digest.update(&buffer[..count]);
        output.write_all(&buffer[..count])?;
    }
    let after = input.metadata()?;
    if bytes != before.len()
        || before.modified()? != after.modified()?
        || before.len() != after.len()
    {
        return Err(AppError::bad_request(
            "La source a changé pendant la sauvegarde.",
        ));
    }
    output.set_modified(modified.time()?)?;
    output.sync_all()?;
    Ok((bytes, hex(&digest.finalize())))
}

pub fn hash(root: &Dir, path: &str, maximum: u64) -> Result<(u64, String)> {
    let metadata = root.symlink_metadata(path)?;
    if !metadata.is_file() || metadata.is_symlink() || metadata.len() > maximum {
        return Err(AppError::bad_request(
            "Fichier de sauvegarde invalide ou trop volumineux.",
        ));
    }
    let mut input = root.open(path)?;
    let mut digest = Sha256::new();
    let mut bytes = 0u64;
    let mut buffer = [0u8; 65536];
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        bytes = bytes
            .checked_add(count as u64)
            .ok_or_else(AppError::internal)?;
        if bytes > maximum {
            return Err(AppError::bad_request(
                "Fichier de sauvegarde trop volumineux.",
            ));
        }
        digest.update(&buffer[..count]);
    }
    Ok((bytes, hex(&digest.finalize())))
}
