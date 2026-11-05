use std::{
    fs::File,
    path::{Path, PathBuf},
};

use cap_std::{
    ambient_authority,
    fs::{Dir, DirBuilder, Metadata, OpenOptions},
};

use crate::{
    error::{AppError, Result},
    paths::validate_path,
};

pub mod files;

pub const MAX_NODES: usize = 2_000_000;

pub struct LockedData {
    pub directory: Dir,
    pub path: PathBuf,
    _lock: File,
}

impl LockedData {
    pub fn open(path: &Path) -> Result<Self> {
        let directory = open_directory(path)?;
        #[cfg(unix)]
        {
            use cap_std::fs::PermissionsExt;
            if directory.dir_metadata()?.permissions().mode() & 0o077 != 0 {
                return Err(AppError::bad_request(
                    "Le répertoire de données doit être privé (chmod 700).",
                ));
            }
        }
        let lock = lock(&directory)?;
        Ok(Self {
            directory,
            path: path.canonicalize()?,
            _lock: lock,
        })
    }
}

pub fn open_directory(path: &Path) -> Result<Dir> {
    if std::fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(AppError::bad_request(
            "Un répertoire de sauvegarde ne doit pas être un lien symbolique.",
        ));
    }
    Ok(Dir::open_ambient_dir(path, ambient_authority())?)
}

pub fn lock(directory: &Dir) -> Result<File> {
    if let Ok(metadata) = directory.symlink_metadata(".instance.lock")
        && metadata.is_symlink()
    {
        return Err(AppError::bad_request("Verrou de stockage invalide."));
    }
    let file = directory
        .open_with(
            ".instance.lock",
            OpenOptions::new().read(true).write(true).create(true),
        )?
        .into_std();
    file.try_lock().map_err(|_| {
        AppError::bad_request("Arrêtez LiteCloud avant de sauvegarder ou restaurer ce stockage.")
    })?;
    Ok(file)
}

pub fn private_directory(parent: &Dir, path: &str) -> Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use cap_std::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    parent.create_dir_with(path, &builder)?;
    Ok(())
}

pub fn new_file(parent: &Dir, path: &str) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(parent.open_with(path, &options)?.into_std())
}

pub fn sync(directory: &Dir) -> Result<()> {
    #[cfg(unix)]
    directory.open(".")?.sync_all()?;
    #[cfg(not(unix))]
    let _ = directory;
    Ok(())
}

pub struct NewDirectory {
    parent: Dir,
    name: String,
    pub path: PathBuf,
    directory: Option<Dir>,
    keep: bool,
}

impl NewDirectory {
    pub fn create(path: &Path, forbidden: &Path) -> Result<Self> {
        let (parent, parent_path, name) = prepare_destination(path, forbidden)?;
        // Reserve a fresh name before acquiring ownership of cleanup.
        let mut builder = DirBuilder::new();
        builder.recursive(false);
        #[cfg(unix)]
        {
            use cap_std::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        parent.create_dir_with(&name, &builder)?;
        let mut created = Self {
            path: parent_path.join(&name),
            parent,
            name,
            directory: None,
            keep: false,
        };
        created.directory = Some(created.parent.open_dir(&created.name)?);
        Ok(created)
    }

    pub fn directory(&self) -> &Dir {
        self.directory
            .as_ref()
            .expect("fresh directory remains open")
    }

    pub fn commit(&mut self) -> Result<()> {
        sync(self.directory())?;
        sync(&self.parent)?;
        self.keep = true;
        Ok(())
    }
}

impl Drop for NewDirectory {
    fn drop(&mut self) {
        if self.keep {
            return;
        }
        self.directory.take();
        if let Err(error) = self.parent.remove_dir_all(&self.name) {
            tracing::error!(kind = ?error.kind(), "incomplete offline destination cleanup failed");
        }
    }
}

pub fn validate_destination(path: &Path, forbidden: &Path) -> Result<()> {
    prepare_destination(path, forbidden).map(|_| ())
}

fn prepare_destination(path: &Path, forbidden: &Path) -> Result<(Dir, PathBuf, String)> {
    let absolute = std::path::absolute(path)?;
    let name = absolute
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| AppError::bad_request("Destination invalide."))?
        .to_owned();
    validate_path(&name, false)?;
    let parent_path = absolute
        .parent()
        .ok_or_else(|| AppError::bad_request("Destination invalide."))?
        .canonicalize()?;
    let forbidden_path = forbidden.canonicalize()?;
    if parent_path.starts_with(&forbidden_path) {
        return Err(AppError::bad_request(
            "La destination doit être extérieure au répertoire source.",
        ));
    }
    check_ancestors(&parent_path, &forbidden_path)?;
    let parent = open_directory(&parent_path)?;
    match parent.symlink_metadata(&name) {
        Ok(_) => {
            return Err(AppError::bad_request(
                "La destination doit être un nouveau répertoire.",
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    Ok((parent, parent_path, name))
}

fn check_ancestors(parent: &Path, forbidden: &Path) -> Result<()> {
    let forbidden = same_file::Handle::from_file(open_directory(forbidden)?.into_std_file())?;
    for ancestor in parent.ancestors() {
        let candidate = match same_file::Handle::from_path(ancestor) {
            Ok(candidate) => candidate,
            // Traversable system parents need not grant directory reads.
            // Copy traversals also reject the fresh destination by identity.
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => continue,
            Err(error) => return Err(error.into()),
        };
        if candidate == forbidden {
            return Err(AppError::bad_request(
                "La destination doit être extérieure au répertoire source.",
            ));
        }
    }
    Ok(())
}

pub fn validate_relative(path: &str) -> Result<()> {
    if path.is_empty()
        || path.len() > 2048
        || path.split('/').count() > 40
        || path == ".instance.lock"
    {
        return Err(AppError::bad_request("Chemin de sauvegarde invalide."));
    }
    for part in path.split('/') {
        validate_path(part, false)?;
    }
    Ok(())
}

pub fn walk(
    root: &Dir,
    prefix: &str,
    remaining: &mut usize,
    forbidden: Option<&same_file::Handle>,
    visit: &mut impl FnMut(&str, &Metadata) -> Result<()>,
) -> Result<()> {
    let directory = root.open_dir(crate::storage::disk_path(prefix))?;
    for item in directory.entries()? {
        let name = item?
            .file_name()
            .into_string()
            .map_err(|_| AppError::bad_request("Nom non UTF-8 dans la sauvegarde."))?;
        let path = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if path == ".instance.lock" {
            continue;
        }
        validate_relative(&path)?;
        if *remaining == 0 {
            return Err(AppError::bad_request("Trop d'objets dans la sauvegarde."));
        }
        *remaining -= 1;
        let metadata = root.symlink_metadata(&path)?;
        if metadata.is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
            return Err(AppError::bad_request(
                "Liens et fichiers spéciaux interdits dans une sauvegarde.",
            ));
        }
        if metadata.is_dir() {
            if let Some(forbidden) = forbidden {
                let identity = same_file::Handle::from_file(root.open_dir(&path)?.into_std_file())?;
                if identity == *forbidden {
                    return Err(AppError::bad_request(
                        "La destination se trouve dans le contenu source.",
                    ));
                }
            }
            walk(root, &path, remaining, forbidden, visit)?;
        }
        visit(&path, &metadata)?;
    }
    Ok(())
}
