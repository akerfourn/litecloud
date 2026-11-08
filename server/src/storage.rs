use std::{
    io::{Read, Write},
    path::Path,
    sync::Arc,
    time::UNIX_EPOCH,
};

use axum::http::StatusCode;
use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use serde::{Deserialize, Serialize};

use crate::{
    error::{AppError, Result},
    paths::{name, parent, validate_path},
};

pub const MAX_ENTRIES: usize = 2000;
pub const MAX_OBJECTS: usize = 100_000;

#[derive(Clone)]
pub struct Storage {
    users: Arc<Dir>,
}

pub struct UserStorage {
    pub files: Dir,
    pub temporary: Dir,
    pub trash: Dir,
    pub chunks: Dir,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StorageArea {
    Files,
    Trash,
    Temporary,
    Chunks,
}

impl StorageArea {
    pub const ALL: [Self; 4] = [Self::Files, Self::Trash, Self::Temporary, Self::Chunks];

    pub fn name(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Trash => "trash",
            Self::Temporary => "temporary",
            Self::Chunks => "chunks",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|area| area.name() == value)
    }

    pub fn validate_path(self, path: &str, root: bool) -> Result<()> {
        // Internal areas add a storage ID in front of an otherwise valid user tree.
        if self != Self::Files
            && let Some((id, child)) = path.split_once('/')
        {
            validate_path(id, false)?;
            return validate_path(child, false);
        }
        validate_path(path, root)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DiskEntry {
    pub path: String,
    pub name: String,
    pub is_directory: bool,
    pub size: u64,
    pub modified: i64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct TrashEntry {
    pub id: String,
    pub path: String,
    pub deleted_at: i64,
}

pub(crate) struct StagingDirectory<'a> {
    parent: &'a Dir,
    id: &'a str,
}

impl<'a> StagingDirectory<'a> {
    pub fn create(parent: &'a Dir, id: &'a str) -> Result<Self> {
        if !valid_id(id) {
            return Err(AppError::internal());
        }
        parent.create_dir(id)?;
        Ok(Self { parent, id })
    }

    pub fn open(&self) -> Result<Dir> {
        Ok(self.parent.open_dir(self.id)?)
    }
}

impl Drop for StagingDirectory<'_> {
    fn drop(&mut self) {
        if let Err(error) = self.parent.remove_dir_all(self.id)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::error!(kind = ?error.kind(), "staging cleanup failed");
        }
    }
}

struct PendingManifest<'a> {
    directory: &'a Dir,
    payload: &'a str,
    path: String,
    published: bool,
}

impl Drop for PendingManifest<'_> {
    fn drop(&mut self) {
        if self.published {
            return;
        }
        match self.directory.try_exists(self.payload) {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => {
                tracing::error!(kind = ?error.kind(), "cannot verify archive publication; retaining manifest");
                return;
            }
        }
        if let Err(error) = self.directory.remove_file(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::error!(kind = ?error.kind(), "archive manifest cleanup failed");
        }
    }
}

impl Storage {
    pub fn open(data_dir: &Path) -> Result<Self> {
        let data = Dir::open_ambient_dir(data_dir, ambient_authority())?;
        data.create_dir_all("users")?;
        let storage = Self {
            users: Arc::new(data.open_dir("users")?),
        };
        storage.cleanup_temporary()?;
        Ok(storage)
    }

    fn cleanup_temporary(&self) -> Result<()> {
        for user in self.users.entries()? {
            let user = user?;
            let name = user.file_name().to_string_lossy().into_owned();
            if !valid_id(&name) {
                continue;
            }
            let storage = self.user(&name)?;
            for entry in storage.temporary.entries()? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if !valid_id(&name) {
                    return Err(AppError::bad_request("Fichier temporaire non reconnu."));
                }
                let metadata = storage.temporary.symlink_metadata(&name)?;
                if metadata.is_dir() && !metadata.is_symlink() {
                    storage.temporary.remove_dir_all(&name)?;
                } else {
                    storage.temporary.remove_file(&name)?;
                }
            }
        }
        Ok(())
    }

    pub fn provision(&self, id: &str) -> Result<()> {
        self.users.create_dir(id)?;
        let directory = self.users.open_dir(id)?;
        for name in ["files", "temporary", "trash", "chunks"] {
            directory.create_dir(name)?;
        }
        Ok(())
    }

    pub fn user(&self, id: &str) -> Result<UserStorage> {
        if !valid_id(id) {
            return Err(AppError::internal());
        }
        let directory = self.users.open_dir(id)?;
        Ok(UserStorage {
            files: directory.open_dir("files")?,
            temporary: directory.open_dir("temporary")?,
            trash: directory.open_dir("trash")?,
            chunks: directory.open_dir("chunks")?,
        })
    }
}

impl UserStorage {
    pub fn ensure_capacity(&self, path: &str) -> Result<()> {
        self.check_path(path, false)?;
        if self.files.try_exists(path)? {
            return Ok(());
        }
        let mut count = 0usize;
        for entry in self.files.read_dir(disk_path(parent(path)))? {
            entry?;
            count += 1;
            if count >= MAX_ENTRIES {
                return Err(AppError::new(
                    StatusCode::INSUFFICIENT_STORAGE,
                    "Ce dossier contient déjà 2000 éléments.",
                ));
            }
        }
        Ok(())
    }

    pub fn sync_parent(&self, path: &str) -> Result<()> {
        #[cfg(unix)]
        {
            self.files.open(disk_path(parent(path)))?.sync_all()?;
            self.trash.open(".")?.sync_all()?;
            self.temporary.open(".")?.sync_all()?;
        }
        #[cfg(not(unix))]
        let _ = path;
        Ok(())
    }
    pub fn check_path(&self, path: &str, root: bool) -> Result<()> {
        self.check_area_path(StorageArea::Files, path, root)
    }

    pub(crate) fn directory(&self, area: StorageArea) -> &Dir {
        match area {
            StorageArea::Files => &self.files,
            StorageArea::Trash => &self.trash,
            StorageArea::Temporary => &self.temporary,
            StorageArea::Chunks => &self.chunks,
        }
    }

    fn check_area_path(&self, area: StorageArea, path: &str, root: bool) -> Result<()> {
        area.validate_path(path, root)?;
        let directory = self.directory(area);
        let mut current = String::new();
        for component in path.split('/').filter(|part| !part.is_empty()) {
            if !current.is_empty() {
                current.push('/');
            }
            current.push_str(component);
            match directory.symlink_metadata(&current) {
                Ok(metadata) if metadata.is_symlink() => {
                    return Err(AppError::new(
                        StatusCode::FORBIDDEN,
                        "Les liens symboliques ne sont pas pris en charge.",
                    ));
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    pub fn entry(&self, path: &str) -> Result<DiskEntry> {
        self.area_entry(StorageArea::Files, path)
    }

    pub(crate) fn area_entry(&self, area: StorageArea, path: &str) -> Result<DiskEntry> {
        self.check_area_path(area, path, true)?;
        let metadata = self.directory(area).metadata(disk_path(path))?;
        if !metadata.is_file() && !metadata.is_dir() {
            return Err(AppError::new(
                StatusCode::FORBIDDEN,
                "Type de fichier non pris en charge.",
            ));
        }
        let modified = metadata
            .modified()?
            .into_std()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let size = if metadata.is_dir() { 0 } else { metadata.len() };
        Ok(DiskEntry {
            path: path.to_owned(),
            name: name(path).to_owned(),
            is_directory: metadata.is_dir(),
            size,
            modified,
        })
    }

    pub fn list(&self, path: &str) -> Result<Vec<DiskEntry>> {
        if !self.entry(path)?.is_directory {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "Ce chemin n'est pas un dossier.",
            ));
        }
        let mut entries = Vec::new();
        for item in self.files.read_dir(disk_path(path))? {
            if entries.len() >= MAX_ENTRIES {
                return Err(AppError::new(
                    StatusCode::INSUFFICIENT_STORAGE,
                    "Trop de fichiers dans ce dossier (2000 maximum par réponse).",
                ));
            }
            let filename = item?
                .file_name()
                .into_string()
                .map_err(|_| AppError::bad_request("Nom de fichier non UTF-8."))?;
            let child = if path.is_empty() {
                filename
            } else {
                format!("{path}/{filename}")
            };
            entries.push(self.entry(&child)?);
        }
        entries.sort_by(|left, right| {
            right
                .is_directory
                .cmp(&left.is_directory)
                .then(left.name.cmp(&right.name))
        });
        Ok(entries)
    }

    pub fn usage(&self) -> Result<u64> {
        Ok(self.inventory()?.0)
    }

    pub fn inventory(&self) -> Result<(u64, usize)> {
        let mut remaining = MAX_OBJECTS;
        let files = directory_size(&self.files, 0, &mut remaining)?;
        let trash = directory_size(&self.trash, 0, &mut remaining)?;
        let temporary = directory_size(&self.temporary, 0, &mut remaining)?;
        let chunks = directory_size(&self.chunks, 0, &mut remaining)?;
        let bytes = files
            .checked_add(trash)
            .and_then(|size| size.checked_add(temporary))
            .and_then(|size| size.checked_add(chunks))
            .ok_or_else(AppError::internal)?;
        Ok((bytes, MAX_OBJECTS - remaining))
    }

    pub fn create_temporary(&self, id: &str) -> Result<std::fs::File> {
        Ok(self
            .temporary
            .open_with(id, OpenOptions::new().write(true).create_new(true))?
            .into_std())
    }

    pub fn archive(&self, path: &str, id: &str, now: i64, copy: bool) -> Result<TrashEntry> {
        self.check_path(path, false)?;
        if !valid_id(id) {
            return Err(AppError::internal());
        }
        if self.trash.try_exists(id)? {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "Identifiant d'archive déjà utilisé.",
            ));
        }
        let mut count = 0usize;
        for item in self.trash.entries()? {
            if item?.file_name().to_string_lossy().ends_with(".json") {
                count += 1;
            }
            if count >= MAX_ENTRIES {
                return Err(AppError::new(
                    StatusCode::INSUFFICIENT_STORAGE,
                    "La corbeille est pleine. Videz-la pour continuer.",
                ));
            }
        }
        let entry = TrashEntry {
            id: id.to_owned(),
            path: path.to_owned(),
            deleted_at: now,
        };
        let staging = if copy {
            let staging = StagingDirectory::create(&self.temporary, id)?;
            let directory = staging.open()?;
            self.files.copy(path, &directory, "content")?;
            directory
                .open_with("content", OpenOptions::new().read(true).write(true))?
                .sync_all()?;
            Some(staging)
        } else {
            None
        };
        let bytes = serde_json::to_vec(&entry).map_err(|_| AppError::internal())?;
        let manifest_path = format!("{id}.json");
        let mut metadata = self.trash.open_with(
            &manifest_path,
            OpenOptions::new().write(true).create_new(true),
        )?;
        let mut manifest = PendingManifest {
            directory: &self.trash,
            payload: id,
            path: manifest_path,
            published: false,
        };
        let written = metadata
            .write_all(&bytes)
            .and_then(|()| metadata.sync_all());
        drop(metadata);
        written?;
        // Persist the manifest's directory entry before removing any live source.
        #[cfg(unix)]
        self.trash.open(".")?.sync_all()?;
        if let Some(staging) = &staging {
            staging.open()?.rename("content", &self.trash, id)?;
        } else {
            self.files.rename(path, &self.trash, id)?;
        }
        // Once bytes are published, retain their manifest even if directory sync fails.
        manifest.published = true;
        #[cfg(unix)]
        if let Some(staging) = &staging {
            staging.open()?.open(".")?.sync_all()?;
        }
        self.sync_parent(path)?;
        Ok(entry)
    }

    pub fn trash_list(&self) -> Result<Vec<TrashEntry>> {
        let mut result = Vec::new();
        for item in self.trash.entries()? {
            let item = item?;
            let filename = item.file_name().to_string_lossy().into_owned();
            if !filename.ends_with(".json") {
                continue;
            }
            if result.len() >= MAX_ENTRIES {
                return Err(AppError::new(
                    StatusCode::INSUFFICIENT_STORAGE,
                    "La corbeille contient trop d'entrées.",
                ));
            }
            let id = filename
                .strip_suffix(".json")
                .ok_or_else(AppError::internal)?;
            if valid_id(id) && self.trash.try_exists(id)? {
                result.push(self.trash_entry(id)?);
            }
        }
        result.sort_by_key(|entry| std::cmp::Reverse(entry.deleted_at));
        Ok(result)
    }

    pub fn trash_entry(&self, id: &str) -> Result<TrashEntry> {
        if !valid_id(id) {
            return Err(AppError::bad_request("Identifiant de corbeille invalide."));
        }
        let entry: TrashEntry =
            serde_json::from_reader(self.trash.open(format!("{id}.json"))?.take(4096))
                .map_err(|_| AppError::internal())?;
        if entry.id != id {
            return Err(AppError::internal());
        }
        validate_path(&entry.path, false)?;
        Ok(entry)
    }

    pub fn restore(&self, id: &str) -> Result<String> {
        let entry = self.trash_entry(id)?;
        self.check_path(&entry.path, false)?;
        if self.files.try_exists(&entry.path)? {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "Le chemin d'origine existe déjà.",
            ));
        }
        self.ensure_capacity(&entry.path)?;
        self.files.open_dir(disk_path(parent(&entry.path)))?;
        self.trash.rename(id, &self.files, &entry.path)?;
        self.trash.remove_file(format!("{id}.json"))?;
        self.sync_parent(&entry.path)?;
        Ok(entry.path)
    }

    pub fn purge(&self, id: &str) -> Result<String> {
        let entry = self.trash_entry(id)?;
        let metadata = self.trash.symlink_metadata(id)?;
        if metadata.is_symlink() {
            return Err(AppError::new(
                StatusCode::FORBIDDEN,
                "Lien symbolique interdit.",
            ));
        }
        if metadata.is_dir() {
            self.trash.remove_dir_all(id)?;
        } else {
            self.trash.remove_file(id)?;
        }
        self.trash.remove_file(format!("{id}.json"))?;
        #[cfg(unix)]
        self.trash.open(".")?.sync_all()?;
        Ok(entry.path)
    }
}

pub fn disk_path(path: &str) -> &str {
    if path.is_empty() { "." } else { path }
}
pub fn valid_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn directory_size(directory: &Dir, depth: usize, remaining: &mut usize) -> Result<u64> {
    if depth > 32 {
        return Err(AppError::bad_request("Arborescence trop profonde."));
    }
    let mut size = 0u64;
    for item in directory.entries()? {
        if *remaining == 0 {
            return Err(AppError::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "Limite de 100000 objets atteinte.",
            ));
        }
        *remaining -= 1;
        let item = item?;
        let metadata = match directory.symlink_metadata(item.file_name()) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        if metadata.is_symlink() {
            return Err(AppError::new(
                StatusCode::FORBIDDEN,
                "Lien symbolique interdit dans le stockage.",
            ));
        }
        let bytes = if metadata.is_dir() {
            directory_size(&directory.open_dir(item.file_name())?, depth + 1, remaining)?
        } else if metadata.is_file() {
            metadata.len()
        } else {
            return Err(AppError::bad_request("Fichier spécial interdit."));
        };
        size = size.checked_add(bytes).ok_or_else(AppError::internal)?;
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::PendingManifest;

    #[tokio::test]
    async fn test_archive_should_preserve_its_manifest_when_publication_result_is_uncertain() {
        let (_directory, state, user) = crate::test_support::instance().await;
        let storage = state.storage.user(&user.id).expect("storage");
        let id = state.random().expect("archive id");
        let manifest = format!("{id}.json");
        storage
            .trash
            .write(&manifest, b"fixture metadata")
            .expect("manifest");
        storage
            .trash
            .write(&id, b"complete archive bytes")
            .expect("published bytes");
        drop(PendingManifest {
            directory: &storage.trash,
            payload: &id,
            path: manifest.clone(),
            published: false,
        });
        assert_eq!(
            storage.trash.read(&manifest).expect("manifest retained"),
            b"fixture metadata"
        );
        assert_eq!(
            storage.trash.read(&id).expect("payload retained"),
            b"complete archive bytes"
        );

        storage
            .trash
            .remove_file(&id)
            .expect("simulate unpublished payload");
        drop(PendingManifest {
            directory: &storage.trash,
            payload: &id,
            path: manifest.clone(),
            published: false,
        });
        assert!(
            !storage
                .trash
                .try_exists(manifest)
                .expect("incomplete metadata removed")
        );
    }
}
