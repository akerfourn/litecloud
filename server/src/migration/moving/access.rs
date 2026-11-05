use std::{
    fs::File,
    os::unix::fs::{MetadataExt as _, PermissionsExt},
    path::Path,
};

use cap_std::fs::{Dir, Metadata, MetadataExt};
use rustix::{
    fs::{RenameFlags, fchown, fstatfs, renameat_with},
    process::{Gid, Uid, getegid, geteuid},
};
use serde::{Deserialize, Serialize};

use crate::{
    error::{AppError, Result},
    offline,
    storage::disk_path,
};

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub(super) struct Identity {
    pub device: u64,
    pub inode: u64,
}

impl Identity {
    pub fn of(metadata: &Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Attributes {
    pub uid: u32,
    pub gid: u32,
    pub mode: u32,
}

impl Attributes {
    pub fn of(metadata: &Metadata) -> Self {
        Self {
            uid: metadata.uid(),
            gid: metadata.gid(),
            mode: metadata.mode() & 0o777,
        }
    }

    pub fn private(uid: u32, gid: u32, directory: bool) -> Self {
        let mode = if directory { 0o700 } else { 0o600 };
        Self { uid, gid, mode }
    }
}

pub(super) fn owner(uid: u32, gid: u32) -> Result<()> {
    if uid == 0
        || gid == 0
        || uid == u32::MAX
        || gid == u32::MAX
        || (geteuid().as_raw() != 0 && (uid != geteuid().as_raw() || gid != getegid().as_raw()))
    {
        return Err(AppError::bad_request(
            "Choisissez un compte de service non privilégié ; root est nécessaire pour changer de propriétaire.",
        ));
    }
    Ok(())
}

pub(super) fn trusted_journal(path: &Path) -> Result<()> {
    let directory = offline::open_directory(path)?;
    let metadata = directory.dir_metadata()?;
    if metadata.uid() != geteuid().as_raw() || metadata.mode() & 0o077 != 0 {
        return Err(AppError::bad_request(
            "Le journal doit être privé et appartenir à l'utilisateur qui exécute la reprise.",
        ));
    }
    let metadata = directory.symlink_metadata("journal.sqlite3")?;
    if !metadata.is_file()
        || metadata.is_symlink()
        || metadata.nlink() != 1
        || metadata.uid() != geteuid().as_raw()
        || metadata.mode() & 0o077 != 0
    {
        return Err(AppError::bad_request("Journal de déplacement non fiable."));
    }
    Ok(())
}

pub(super) fn filesystem(directory: &Dir) -> Result<()> {
    let filesystem = fstatfs(directory).map_err(std::io::Error::from)?;
    // Local filesystems whose rename/chown operations don't copy file contents.
    if !matches!(
        filesystem.f_type as u64,
        0xef53 | 0x58465342 | 0x9123683e | 0x01021994
    ) {
        return Err(AppError::bad_request(
            "Le déplacement exige ext2/ext3/ext4, XFS, Btrfs ou tmpfs. Les couches overlay et les systèmes réseau sont refusés.",
        ));
    }
    Ok(())
}

pub(super) fn validate(metadata: &Metadata, device: u64) -> Result<()> {
    if metadata.dev() != device
        || metadata.mode() & 0o7000 != 0
        || (metadata.is_file() && metadata.nlink() != 1)
    {
        return Err(AppError::bad_request(
            "Déplacement refusé : volume différent, liens physiques ou permissions spéciales.",
        ));
    }
    if geteuid().as_raw() != 0 && metadata.uid() != geteuid().as_raw() {
        return Err(AppError::bad_request(
            "Relancez le déplacement avec root pour conserver les anciens propriétaires.",
        ));
    }
    Ok(())
}

pub(super) fn capabilities(root: &Dir, path: &str, metadata: &Metadata) -> Result<()> {
    if metadata.is_dir() {
        return Ok(());
    }
    let file = root.open(path)?.into_std();
    match rustix::fs::fgetxattr_query(&file, "security.capability") {
        Ok(_) => Err(AppError::bad_request(
            "Des attributs de sécurité privilégiés sont présents. Le déplacement est réservé aux données utilisateur ordinaires.",
        )),
        Err(rustix::io::Errno::NODATA | rustix::io::Errno::NOTSUP) => Ok(()),
        Err(error) => Err(std::io::Error::from(error).into()),
    }
}

pub(super) fn apply(root: &Dir, path: &str, attributes: &Attributes) -> Result<()> {
    let metadata = root.symlink_metadata(disk_path(path))?;
    if metadata.is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
        return Err(AppError::bad_request(
            "Objet inattendu pendant le changement de permissions.",
        ));
    }
    // Directory capabilities may use O_PATH; attribute changes require an ordinary descriptor.
    let file = root.open(disk_path(path))?.into_std();
    let opened = file.metadata()?;
    if opened.dev() != metadata.dev() || opened.ino() != metadata.ino() {
        return Err(AppError::bad_request(
            "Le stockage a changé pendant le déplacement.",
        ));
    }
    change(&file, attributes)
}

fn change(file: &File, attributes: &Attributes) -> Result<()> {
    if attributes.mode & !0o777 != 0 || attributes.uid == u32::MAX || attributes.gid == u32::MAX {
        return Err(AppError::bad_request(
            "Permissions invalides dans le journal de reprise.",
        ));
    }
    let metadata = file.metadata()?;
    if metadata.uid() != attributes.uid || metadata.gid() != attributes.gid {
        fchown(
            file,
            Some(Uid::from_raw(attributes.uid)),
            Some(Gid::from_raw(attributes.gid)),
        )
        .map_err(std::io::Error::from)?;
    }
    file.set_permissions(std::fs::Permissions::from_mode(attributes.mode))?;
    file.sync_all()?;
    Ok(())
}

pub(super) fn rename(source: &Dir, from: &str, target: &Dir, to: &str) -> Result<()> {
    renameat_with(source, from, target, to, RenameFlags::NOREPLACE)
        .map_err(|error| {
            tracing::error!(code = error.raw_os_error(), "journaled directory rename failed");
            AppError::bad_request("Déplacement arrêté sans écrasement ni copie de secours. Vérifiez les volumes, chemins et permissions, puis reprenez avec le journal.")
        })?;
    offline::sync(source)?;
    offline::sync(target)?;
    Ok(())
}

pub(super) fn identity(root: &Dir, name: &str) -> Result<Option<Identity>> {
    match root.symlink_metadata(name) {
        Ok(metadata) if metadata.is_dir() && !metadata.is_symlink() => {
            Ok(Some(Identity::of(&metadata)))
        }
        Ok(_) => Err(AppError::bad_request(
            "Un chemin du déplacement a été remplacé par un objet inattendu.",
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}
