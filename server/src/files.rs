use std::{
    sync::Arc,
    time::{Duration, UNIX_EPOCH},
};

use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use tokio::{
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
    sync::{OwnedMutexGuard, OwnedSemaphorePermit},
};
use tokio_util::io::ReaderStream;

use crate::{
    database::User,
    error::{AppError, Result},
    paths::{ancestors, name, parent, validate_path},
    state::AppState,
    storage::{DiskEntry, StagingDirectory, TrashEntry, UserStorage, disk_path},
};

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    #[serde(flatten)]
    pub disk: DiskEntry,
    pub id: i64,
    pub etag: String,
    pub size_status: crate::folder_sizes::SizeStatus,
    pub shared: bool,
}

pub(crate) type StorageGuard = Arc<OwnedMutexGuard<()>>;

pub async fn blocking<T, F>(slots: &Arc<tokio::sync::Semaphore>, operation: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    let permit = slots.clone().try_acquire_owned().map_err(|_| {
        AppError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Stockage occupé. Réessayez.",
        )
    })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        operation()
    })
    .await?
}

pub async fn inspect(state: &AppState, user: &User, path: &str) -> Result<Entry> {
    let guard = Arc::new(state.mutations.clone().lock_owned().await);
    inspect_guarded(state, user, path, &guard).await
}

pub(crate) async fn inspect_guarded(
    state: &AppState,
    user: &User,
    path: &str,
    guard: &StorageGuard,
) -> Result<Entry> {
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let path = path.to_owned();
    let read_guard = guard.clone();
    let disk = blocking(&state.filesystem, move || {
        let _guard = read_guard;
        storage.user(&uid)?.entry(&path)
    })
    .await?;
    let mut entries = register(state, user, vec![disk], guard.clone()).await?;
    entries.pop().ok_or_else(AppError::internal)
}

pub async fn list(state: &AppState, user: &User, path: &str) -> Result<Vec<Entry>> {
    let guard = Arc::new(state.mutations.clone().lock_owned().await);
    list_guarded(state, user, path, &guard).await
}

async fn list_guarded(
    state: &AppState,
    user: &User,
    path: &str,
    guard: &StorageGuard,
) -> Result<Vec<Entry>> {
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let path = path.to_owned();
    let read_guard = guard.clone();
    let entries = blocking(&state.filesystem, move || {
        let _guard = read_guard;
        storage.user(&uid)?.list(&path)
    })
    .await?;
    register(state, user, entries, guard.clone()).await
}

pub async fn properties(
    state: &AppState,
    user: &User,
    path: &str,
    include_children: bool,
) -> Result<Vec<Entry>> {
    let guard = Arc::new(state.mutations.clone().lock_owned().await);
    let root = inspect_guarded(state, user, path, &guard).await?;
    let list_children = include_children && root.disk.is_directory;
    let mut entries = vec![root];
    if list_children {
        entries.extend(list_guarded(state, user, path, &guard).await?);
    }
    Ok(entries)
}

async fn register(
    state: &AppState,
    user: &User,
    entries: Vec<DiskEntry>,
    guard: StorageGuard,
) -> Result<Vec<Entry>> {
    let uid = user.id.clone();
    let generation = state.random()?;
    let now = state.now();
    state
        .db
        .call(move |db| {
            // A cancelled HTTP future must not release the lock before this write finishes.
            let _guard = guard;
            let transaction = db.transaction()?;
            let mut result = Vec::with_capacity(entries.len());
            for mut disk in entries {
                let size_status = crate::folder_sizes::decorate(&transaction, &uid, &mut disk)?;
                let existing: Option<(i64, bool, i64, i64, String, bool)> = transaction
                    .query_row(
                        "SELECT e.id, e.is_directory, e.size, e.modified, e.etag,
                         EXISTS(SELECT 1 FROM public_shares s WHERE s.entry_id = e.id
                           AND s.user_id = e.user_id AND s.suspended = 0 AND (s.expires_at IS NULL OR s.expires_at > ?3))
                         FROM entries e WHERE e.user_id = ?1 AND e.path = ?2",
                        params![uid, disk.path, now],
                        |row| {
                            Ok((
                                row.get(0)?,
                                row.get(1)?,
                                row.get(2)?,
                                row.get(3)?,
                                row.get(4)?,
                                row.get(5)?,
                            ))
                        },
                    )
                    .optional()?;
                if let Some((id, directory, size, modified, etag, shared)) = existing
                    && directory == disk.is_directory
                    && (disk.is_directory
                        || (size as u64 == disk.size && modified == disk.modified))
                {
                    result.push(Entry {
                        disk,
                        id,
                        etag,
                        size_status,
                        shared,
                    });
                    continue;
                }
                let etag = generation.clone();
                // Directory aggregates live in folder_sizes; entries keeps filesystem metadata.
                let size = if disk.is_directory {
                    0
                } else {
                    i64::try_from(disk.size).map_err(|_| AppError::internal())?
                };
                transaction.execute(
                    "INSERT INTO entries(user_id, path, is_directory, size, modified, etag)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(user_id, path) DO UPDATE SET
                   is_directory=excluded.is_directory, size=excluded.size,
                   modified=excluded.modified, etag=excluded.etag",
                    params![uid, disk.path, disk.is_directory, size, disk.modified, etag],
                )?;
                let (id, shared) = transaction.query_row(
                    "SELECT e.id, EXISTS(SELECT 1 FROM public_shares s WHERE s.entry_id = e.id
                     AND s.user_id = e.user_id AND s.suspended = 0 AND (s.expires_at IS NULL OR s.expires_at > ?3))
                     FROM entries e WHERE e.user_id = ?1 AND e.path = ?2",
                    params![uid, disk.path, now],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?;
                result.push(Entry {
                    disk,
                    id,
                    etag,
                    size_status,
                    shared,
                });
            }
            transaction.commit()?;
            Ok(result)
        })
        .await
}

fn cached_usage(state: &AppState, user: &User) -> Result<Option<u64>> {
    let now = state.now();
    if let Some((timestamp, used)) = state
        .usage_cache
        .lock()
        .map_err(|_| AppError::internal())?
        .get(&user.id)
        .copied()
        && now - timestamp < 30
    {
        return Ok(Some(used));
    }
    Ok(None)
}

pub async fn usage(state: &AppState, user: &User) -> Result<u64> {
    if let Some(used) = crate::storage_usage::get(state, user).await?.used {
        return Ok(used);
    }
    // Compatibility endpoints require a number while the initial cache is pending.
    if let Some(used) = cached_usage(state, user)? {
        return Ok(used);
    }
    let guard = Arc::new(state.usage_scan.clone().lock_owned().await);
    if let Some(used) = cached_usage(state, user)? {
        return Ok(used);
    }
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let scan_guard = guard.clone();
    let used = blocking(&state.filesystem, move || {
        let _guard = scan_guard;
        storage.user(&uid)?.usage()
    })
    .await?;
    let mut cache = state.usage_cache.lock().map_err(|_| AppError::internal())?;
    if cache.len() >= 1024 {
        cache.clear();
    }
    cache.insert(user.id.clone(), (state.now(), used));
    drop(guard);
    Ok(used)
}

pub fn conditions(headers: &HeaderMap, entry: Option<&Entry>) -> Result<()> {
    match_condition(headers, entry)?;
    if let Some(value) = headers.get("if-none-match") {
        let value = value
            .to_str()
            .map_err(|_| AppError::bad_request("If-None-Match invalide."))?;
        if entry.is_some_and(|entry| {
            value == "*"
                || value
                    .split(',')
                    .any(|part| part.trim() == format!("\"{}\"", entry.etag))
        }) {
            return Err(AppError::new(
                StatusCode::PRECONDITION_FAILED,
                "Le fichier existe déjà.",
            ));
        }
    }
    Ok(())
}

pub(crate) fn match_condition(headers: &HeaderMap, entry: Option<&Entry>) -> Result<()> {
    if let Some(value) = headers.get("if-match") {
        let value = value
            .to_str()
            .map_err(|_| AppError::bad_request("If-Match invalide."))?;
        let matches = entry.is_some_and(|entry| {
            value == "*"
                || value
                    .split(',')
                    .any(|part| part.trim() == format!("\"{}\"", entry.etag))
        });
        if !matches {
            return Err(AppError::new(
                StatusCode::PRECONDITION_FAILED,
                "Le fichier a changé. Actualisez avant de réessayer.",
            ));
        }
    }
    Ok(())
}

pub async fn download(
    state: &AppState,
    user: &User,
    path: &str,
    headers: &HeaderMap,
    head: bool,
) -> Result<Response> {
    let guard = Arc::new(state.mutations.clone().lock_owned().await);
    download_guarded(state, user, path, headers, head, guard).await
}

pub(crate) async fn download_guarded(
    state: &AppState,
    user: &User,
    path: &str,
    headers: &HeaderMap,
    head: bool,
    guard: StorageGuard,
) -> Result<Response> {
    let permit = state.downloads.clone().try_acquire_owned().map_err(|_| {
        AppError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Trop de téléchargements simultanés.",
        )
    })?;
    let entry = inspect_guarded(state, user, path, &guard).await?;
    match_condition(headers, Some(&entry))?;
    if entry.disk.is_directory && !head {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            "Sélectionnez un fichier.",
        ));
    }
    let etag = format!("\"{}\"", entry.etag);
    if headers
        .get("if-none-match")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value
                .split(',')
                .any(|part| part.trim() == etag || part.trim() == "*")
        })
    {
        return Ok(StatusCode::NOT_MODIFIED.into_response());
    }
    if entry.disk.is_directory {
        return directory_head(&entry, &etag);
    }
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let owned_path = path.to_owned();
    let read_guard = guard.clone();
    let file = blocking(&state.filesystem, move || {
        let _guard = read_guard;
        Ok(storage.user(&uid)?.files.open(&owned_path)?.into_std())
    })
    .await?;
    drop(guard);
    let size = entry.disk.size;
    let mut range = None;
    let if_range_matches = headers
        .get("if-range")
        .is_none_or(|value| value.to_str().ok() == Some(etag.as_str()));
    if let Some(value) = headers.get("range").filter(|_| if_range_matches) {
        range = Some(parse_range(value, size)?);
    }
    let (start, length, status) = match range {
        Some((start, end)) => (start, end - start + 1, StatusCode::PARTIAL_CONTENT),
        None => (0, size, StatusCode::OK),
    };
    let body = if head {
        Body::empty()
    } else {
        download_body(file, start, length, permit).await?
    };
    let mut response = (status, body).into_response();
    let result = response.headers_mut();
    result.insert(
        "content-type",
        HeaderValue::from_static("application/octet-stream"),
    );
    result.insert(
        "content-length",
        HeaderValue::from_str(&length.to_string()).map_err(|_| AppError::internal())?,
    );
    result.insert(
        "etag",
        HeaderValue::from_str(&etag).map_err(|_| AppError::internal())?,
    );
    result.insert("accept-ranges", HeaderValue::from_static("bytes"));
    let disposition = format!(
        "attachment; filename=\"download\"; filename*=UTF-8''{}",
        percent_encoding::utf8_percent_encode(name(path), percent_encoding::NON_ALPHANUMERIC)
    );
    result.insert(
        "content-disposition",
        HeaderValue::from_str(&disposition).map_err(|_| AppError::internal())?,
    );
    let modified = UNIX_EPOCH + Duration::from_secs(entry.disk.modified.max(0) as u64);
    result.insert(
        "last-modified",
        HeaderValue::from_str(&httpdate::fmt_http_date(modified))
            .map_err(|_| AppError::internal())?,
    );
    if range.is_some() {
        result.insert(
            "content-range",
            format!("bytes {start}-{}/{size}", start + length - 1)
                .parse()
                .map_err(|_| AppError::internal())?,
        );
    }
    Ok(response)
}

fn directory_head(entry: &Entry, etag: &str) -> Result<Response> {
    let mut response = StatusCode::OK.into_response();
    let headers = response.headers_mut();
    headers.insert(
        "content-type",
        HeaderValue::from_static("httpd/unix-directory"),
    );
    headers.insert(
        "etag",
        HeaderValue::from_str(etag).map_err(|_| AppError::internal())?,
    );
    let modified = UNIX_EPOCH + Duration::from_secs(entry.disk.modified.max(0) as u64);
    headers.insert(
        "last-modified",
        HeaderValue::from_str(&httpdate::fmt_http_date(modified))
            .map_err(|_| AppError::internal())?,
    );
    Ok(response)
}

async fn download_body(
    file: std::fs::File,
    start: u64,
    length: u64,
    permit: OwnedSemaphorePermit,
) -> Result<Body> {
    let mut file = tokio::fs::File::from_std(file);
    file.seek(std::io::SeekFrom::Start(start)).await?;
    let stream = ReaderStream::new(file.take(length)).map(move |chunk| {
        let _ = &permit;
        chunk
    });
    Ok(Body::from_stream(stream))
}

fn parse_range(value: &HeaderValue, size: u64) -> Result<(u64, u64)> {
    let invalid = || {
        AppError::new(
            StatusCode::RANGE_NOT_SATISFIABLE,
            "Plage de téléchargement invalide.",
        )
    };
    let value = value
        .to_str()
        .ok()
        .and_then(|value| value.strip_prefix("bytes="))
        .ok_or_else(invalid)?;
    let (start, end) = value.split_once('-').ok_or_else(invalid)?;
    if size == 0 || value.contains(',') {
        return Err(invalid());
    }
    if start.is_empty() {
        let suffix: u64 = end.parse().map_err(|_| invalid())?;
        if suffix == 0 {
            return Err(invalid());
        }
        return Ok((size.saturating_sub(suffix), size - 1));
    }
    let start: u64 = start.parse().map_err(|_| invalid())?;
    let end: u64 = if end.is_empty() {
        size - 1
    } else {
        end.parse().map_err(|_| invalid())?
    };
    if start >= size || end < start {
        return Err(invalid());
    }
    Ok((start, end.min(size - 1)))
}

pub(crate) struct Temporary {
    state: AppState,
    user_id: String,
    pub directory: Arc<cap_std::fs::Dir>,
    pub id: String,
    slot: Option<OwnedSemaphorePermit>,
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let directory = self.directory.clone();
        let id = self.id.clone();
        let slot = self.slot.take();
        let state = self.state.clone();
        let uid = self.user_id.clone();
        tokio::spawn(async move {
            let _slot = slot;
            let removed = tokio::task::spawn_blocking(move || directory.remove_file(id)).await;
            match removed {
                Ok(Ok(())) => {}
                Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
                Ok(Err(error)) => {
                    tracing::error!(kind = ?error.kind(), "temporary upload cleanup failed")
                }
                Err(error) => tracing::error!(%error, "temporary upload cleanup task failed"),
            }
            if let Err(error) = crate::storage_usage::invalidate(
                &state,
                &uid,
                crate::storage::StorageArea::Temporary,
                "",
            )
            .await
            {
                tracing::warn!(status = %error.status, "temporary usage refresh deferred");
            }
        });
    }
}

pub async fn upload(
    state: &AppState,
    user: &User,
    path: &str,
    headers: HeaderMap,
    body: Body,
) -> Result<(Entry, bool)> {
    validate_path(path, false)?;
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let owned_path = path.to_owned();
    blocking(&state.filesystem, move || {
        let storage = storage.user(&uid)?;
        storage.check_path(&owned_path, false)?;
        storage.files.open_dir(disk_path(parent(&owned_path)))?;
        Ok(())
    })
    .await?;
    let temporary = receive(state, user, &headers, body).await?;
    finish_upload(state, user, path.to_owned(), headers, temporary).await
}

pub(crate) async fn receive(
    state: &AppState,
    user: &User,
    headers: &HeaderMap,
    body: Body,
) -> Result<Temporary> {
    let slot = state.uploads.clone().try_acquire_owned().map_err(|_| {
        AppError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Deux transferts sont déjà en cours.",
        )
    })?;
    let id = state.random()?;
    crate::storage_usage::invalidate(state, &user.id, crate::storage::StorageArea::Temporary, "")
        .await?;
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let cleanup_state = state.clone();
    let (temporary, file, used) = blocking(&state.filesystem, move || {
        let storage = storage.user(&uid)?;
        let used = storage.usage()?;
        let file = storage.create_temporary(&id)?;
        let temporary = Temporary {
            state: cleanup_state,
            user_id: uid,
            directory: Arc::new(storage.temporary),
            id,
            slot: Some(slot),
        };
        Ok((temporary, file, used))
    })
    .await?;
    let maximum = state
        .config
        .max_upload_bytes
        .min(user.quota.saturating_sub(used));
    let expected = if let Some(length) = headers.get("content-length") {
        let length = length
            .to_str()
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| AppError::bad_request("Content-Length invalide."))?;
        if length > maximum {
            return Err(AppError::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "Taille maximale ou quota dépassé.",
            ));
        }
        Some(length)
    } else {
        None
    };
    write_upload(file, body, maximum, expected).await?;
    Ok(temporary)
}

async fn write_upload(
    file: std::fs::File,
    body: Body,
    maximum: u64,
    expected: Option<u64>,
) -> Result<()> {
    let mut file = tokio::fs::File::from_std(file);
    let mut stream = body.into_data_stream();
    let mut received = 0u64;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3600);
    loop {
        let remaining = deadline
            .saturating_duration_since(tokio::time::Instant::now())
            .min(Duration::from_secs(30));
        let next = tokio::time::timeout(remaining, stream.next())
            .await
            .map_err(|_| {
                AppError::new(
                    StatusCode::REQUEST_TIMEOUT,
                    "Transfert interrompu ou trop lent.",
                )
            })?;
        let Some(chunk) = next else {
            break;
        };
        let chunk = chunk.map_err(|_| AppError::bad_request("Transfert incomplet."))?;
        received = received
            .checked_add(chunk.len() as u64)
            .ok_or_else(AppError::internal)?;
        if received > maximum {
            return Err(AppError::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "Taille maximale ou quota dépassé.",
            ));
        }
        file.write_all(&chunk).await?;
    }
    if expected.is_some_and(|length| length != received) {
        return Err(AppError::bad_request(
            "Transfert incomplet : taille reçue incorrecte.",
        ));
    }
    file.flush().await?;
    file.sync_all().await?;
    Ok(())
}

async fn finish_upload(
    state: &AppState,
    user: &User,
    path: String,
    headers: HeaderMap,
    temporary: Temporary,
) -> Result<(Entry, bool)> {
    let state = state.clone();
    let user = user.clone();
    tokio::spawn(async move {
        let guard = Arc::new(state.mutations.clone().lock_owned().await);
        let authorized = crate::auth::authenticate(&state, &headers).await?;
        if authorized.user.id != user.id {
            return Err(AppError::unauthorized());
        }
        let user = authorized.user;
        let existing = match inspect_guarded(&state, &user, &path, &guard).await {
            Ok(entry) => Some(entry),
            Err(error) if error.status == StatusCode::NOT_FOUND => None,
            Err(error) => return Err(error),
        };
        conditions(&headers, existing.as_ref())?;
        if existing
            .as_ref()
            .is_some_and(|entry| entry.disk.is_directory)
        {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "Un dossier porte déjà ce nom.",
            ));
        }
        let storage = state.storage.clone();
        let uid = user.id.clone();
        let final_path = path.clone();
        let archive_id = state.random()?;
        let now = state.now();
        let quota = user.quota;
        let replace = existing.is_some();
        let mtime = requested_mtime(&headers)?;
        // Persist sync invalidation before publishing bytes, including across a crash.
        touch(&state, &user, &path, true).await?;
        if replace {
            crate::storage_usage::invalidate(
                &state,
                &user.id,
                crate::storage::StorageArea::Trash,
                "",
            )
            .await?;
        }
        blocking(&state.filesystem, move || {
            let storage = storage.user(&uid)?;
            storage.check_path(&final_path, false)?;
            storage.ensure_capacity(&final_path)?;
            if storage.usage()? > quota {
                return Err(AppError::new(
                    StatusCode::INSUFFICIENT_STORAGE,
                    "Quota dépassé.",
                ));
            }
            if replace {
                storage.archive(&final_path, &archive_id, now, true)?;
            }
            if let Some(mtime) = mtime {
                let file = temporary
                    .directory
                    .open_with(
                        &temporary.id,
                        cap_std::fs::OpenOptions::new().read(true).write(true),
                    )?
                    .into_std();
                file.set_modified(UNIX_EPOCH + Duration::from_secs(mtime))?;
                file.sync_all()?;
            }
            temporary
                .directory
                .rename(&temporary.id, &storage.files, &final_path)?;
            storage.sync_parent(&final_path)?;
            Ok(())
        })
        .await?;
        touch(&state, &user, &path, true).await?;
        Ok((
            inspect_guarded(&state, &user, &path, &guard).await?,
            !replace,
        ))
    })
    .await?
}

pub fn requested_mtime(headers: &HeaderMap) -> Result<Option<u64>> {
    headers
        .get("x-oc-mtime")
        .map(|value| {
            value
                .to_str()
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .filter(|value| *value <= 253_402_300_799)
                .ok_or_else(|| AppError::bad_request("Date de modification invalide."))
        })
        .transpose()
}

pub async fn touch(state: &AppState, user: &User, path: &str, include_file: bool) -> Result<()> {
    state
        .usage_cache
        .lock()
        .map_err(|_| AppError::internal())?
        .remove(&user.id);
    let paths = ancestors(path);
    let subtree = if include_file {
        Some(path.to_owned())
    } else {
        None
    };
    let uid = user.id.clone();
    let generation = state.random()?;
    let now = state.now();
    let changed_path = path.to_owned();
    state
        .db
        .call(move |db| {
            let transaction = db.transaction()?;
            crate::folder_sizes::invalidate(&transaction, &uid, &changed_path, now)?;
            for path in paths {
                transaction.execute(
                    "UPDATE entries SET etag = ?1 WHERE user_id = ?2 AND path = ?3",
                    params![generation, uid, path],
                )?;
            }
            if let Some(path) = subtree {
                transaction.execute(
                    "UPDATE entries SET etag = ?1 WHERE user_id = ?2
                     AND (path = ?3 OR substr(path, 1, length(?3) + 1) = ?3 || '/')",
                    params![generation, uid, path],
                )?;
            }
            transaction.commit()?;
            Ok(())
        })
        .await
}

#[derive(Clone)]
pub enum Mutation {
    Directory(String),
    Trash(String),
    Restore(String),
    Purge(String),
    Move {
        from: String,
        to: String,
        overwrite: bool,
    },
    Copy {
        from: String,
        to: String,
        overwrite: bool,
    },
}

pub async fn mutate(
    state: &AppState,
    user: &User,
    mutation: Mutation,
    headers: HeaderMap,
) -> Result<String> {
    let slot = state
        .pending_mutations
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            AppError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "Trop d'opérations en attente.",
            )
        })?;
    let state = state.clone();
    let user = user.clone();
    tokio::spawn(async move {
        let _slot = slot;
        let guard = Arc::new(state.mutations.clone().lock_owned().await);
        let authorized = crate::auth::authenticate(&state, &headers).await?;
        if authorized.user.id != user.id {
            return Err(AppError::unauthorized());
        }
        let user = authorized.user;
        let source = match &mutation {
            Mutation::Directory(path) | Mutation::Trash(path) => Some(path),
            Mutation::Move { from, .. } | Mutation::Copy { from, .. } => Some(from),
            Mutation::Restore(_) | Mutation::Purge(_) => None,
        };
        if let Some(source) = source {
            validate_path(source, false)?;
            let existing = match inspect_guarded(&state, &user, source, &guard).await {
                Ok(entry) => Some(entry),
                Err(error) if error.status == StatusCode::NOT_FOUND => None,
                Err(error) => return Err(error),
            };
            conditions(&headers, existing.as_ref())?;
            if existing.is_none() && !matches!(mutation, Mutation::Directory(_)) {
                return Err(AppError::new(
                    StatusCode::NOT_FOUND,
                    "Fichier ou dossier introuvable.",
                ));
            }
        }
        if let Mutation::Move {
            to,
            overwrite: false,
            ..
        }
        | Mutation::Copy {
            to,
            overwrite: false,
            ..
        } = &mutation
        {
            validate_path(to, false)?;
            match inspect_guarded(&state, &user, to, &guard).await {
                Ok(_) => return Err(AppError::new(StatusCode::CONFLICT, "Ce nom existe déjà.")),
                Err(error) if error.status == StatusCode::NOT_FOUND => {}
                Err(error) => return Err(error),
            }
        }
        let previous = source.cloned();
        if let Mutation::Restore(id) = &mutation {
            let storage = state.storage.clone();
            let uid = user.id.clone();
            let id = id.clone();
            let restored = blocking(&state.filesystem, move || {
                Ok(storage.user(&uid)?.trash_entry(&id)?.path)
            })
            .await?;
            crate::folder_sizes::reset(&state, &user, &restored).await?;
            touch(&state, &user, &restored, true).await?;
        }
        if let Some(source) = &previous {
            touch(&state, &user, source, true).await?;
        }
        if let Mutation::Move { to, .. } | Mutation::Copy { to, .. } = &mutation {
            crate::folder_sizes::reset(&state, &user, to).await?;
            touch(&state, &user, to, true).await?;
        }
        if let Mutation::Directory(path) = &mutation {
            crate::folder_sizes::reset(&state, &user, path).await?;
        }
        let clear_index = matches!(
            mutation,
            Mutation::Trash(_) | Mutation::Restore(_) | Mutation::Copy { .. }
        );
        let move_paths = match &mutation {
            Mutation::Move { from, to, .. } => Some((from.clone(), to.clone())),
            _ => None,
        };
        if matches!(
            &mutation,
            Mutation::Trash(_)
                | Mutation::Restore(_)
                | Mutation::Purge(_)
                | Mutation::Move {
                    overwrite: true,
                    ..
                }
                | Mutation::Copy {
                    overwrite: true,
                    ..
                }
        ) {
            crate::storage_usage::invalidate(
                &state,
                &user.id,
                crate::storage::StorageArea::Trash,
                "",
            )
            .await?;
        }
        if matches!(&mutation, Mutation::Copy { .. }) {
            crate::storage_usage::invalidate(
                &state,
                &user.id,
                crate::storage::StorageArea::Temporary,
                "",
            )
            .await?;
        }
        let storage = state.storage.clone();
        let uid = user.id.clone();
        let quota = user.quota;
        let id = state.random()?;
        let cached_archive_id = id.clone();
        let suspended_shares = crate::shares::prepare_mutation(&state, &user, &mutation).await?;
        let cached_transfer = match &mutation {
            Mutation::Trash(from) => Some((
                crate::storage::StorageArea::Files,
                from.clone(),
                crate::storage::StorageArea::Trash,
            )),
            Mutation::Restore(from) => Some((
                crate::storage::StorageArea::Trash,
                from.clone(),
                crate::storage::StorageArea::Files,
            )),
            _ => None,
        };
        let now = state.now();
        let path = blocking(&state.filesystem, move || {
            apply_mutation(storage.user(&uid)?, mutation, &id, now, quota)
        })
        .await?;
        if let Some((from_area, from, to_area)) = cached_transfer {
            let uid = user.id.clone();
            let to = if to_area == crate::storage::StorageArea::Trash {
                cached_archive_id
            } else {
                path.clone()
            };
            state
                .db
                .call(move |db| {
                    let transaction = db.transaction()?;
                    crate::folder_sizes::cache::relocated(
                        &transaction,
                        &uid,
                        from_area,
                        &from,
                        to_area,
                        &to,
                    )?;
                    transaction.commit()?;
                    Ok(())
                })
                .await?;
        }
        if clear_index {
            let uid = user.id.clone();
            let indexed_path = path.clone();
            state
                .db
                .call(move |db| {
                    db.execute(
                        "DELETE FROM entries WHERE user_id = ?1
                     AND (path = ?2 OR substr(path, 1, length(?2) + 1) = ?2 || '/')",
                        params![uid, indexed_path],
                    )?;
                    Ok(())
                })
                .await?;
        }
        if let Some((from, to)) = move_paths {
            let uid = user.id.clone();
            state
                .db
                .call(move |db| {
                    let transaction = db.transaction()?;
                    transaction.execute(
                        "DELETE FROM entries WHERE user_id = ?1
                     AND (path = ?2 OR substr(path, 1, length(?2) + 1) = ?2 || '/')",
                        params![uid, to],
                    )?;
                    transaction.execute(
                        "UPDATE entries SET path = ?1 || substr(path, length(?2) + 1)
                     WHERE user_id = ?3
                     AND (path = ?2 OR substr(path, 1, length(?2) + 1) = ?2 || '/')",
                        params![to, from, uid],
                    )?;
                    crate::folder_sizes::cache::moved(&transaction, &uid, &from, &to)?;
                    transaction.commit()?;
                    Ok(())
                })
                .await?;
        }
        if let Some(previous) = previous {
            touch(&state, &user, &previous, true).await?;
        }
        touch(&state, &user, &path, true).await?;
        crate::shares::finish_mutation(&state, &user, suspended_shares).await?;
        Ok(path)
    })
    .await?
}

fn apply_mutation(
    storage: UserStorage,
    mutation: Mutation,
    id: &str,
    now: i64,
    quota: u64,
) -> Result<String> {
    match mutation {
        Mutation::Directory(path) => {
            if storage.inventory()?.1 >= crate::storage::MAX_OBJECTS {
                return Err(AppError::new(
                    StatusCode::INSUFFICIENT_STORAGE,
                    "Limite de fichiers atteinte.",
                ));
            }
            storage.check_path(&path, false)?;
            storage.ensure_capacity(&path)?;
            storage.files.create_dir(&path)?;
            storage.sync_parent(&path)?;
            Ok(path)
        }
        Mutation::Trash(path) => {
            storage.archive(&path, id, now, false)?;
            Ok(path)
        }
        Mutation::Restore(id) => storage.restore(&id),
        Mutation::Purge(id) => storage.purge(&id),
        Mutation::Move {
            from,
            to,
            overwrite,
        } => {
            validate_move(&storage, &from, &to, overwrite)?;
            if storage.files.try_exists(&to)? {
                storage.archive(&to, id, now, false)?;
            }
            storage.files.rename(&from, &storage.files, &to)?;
            storage.sync_parent(&from)?;
            storage.sync_parent(&to)?;
            Ok(to)
        }
        Mutation::Copy {
            from,
            to,
            overwrite,
        } => {
            validate_move(&storage, &from, &to, overwrite)?;
            let mut remaining = crate::storage::MAX_OBJECTS;
            let required = tree_size(&storage.files, &from, 0, &mut remaining)?;
            let (used, objects) = storage.inventory()?;
            let additional = crate::storage::MAX_OBJECTS - remaining;
            if used.saturating_add(required) > quota
                || objects + additional + 2 > crate::storage::MAX_OBJECTS
            {
                return Err(AppError::new(
                    StatusCode::INSUFFICIENT_STORAGE,
                    "Quota dépassé.",
                ));
            }
            let staging = StagingDirectory::create(&storage.temporary, id)?;
            let prepared = staging.open()?;
            copy_tree(&storage.files, &from, &prepared, "content", 0)?;
            if storage.files.try_exists(&to)? {
                storage.archive(&to, id, now, false)?;
            }
            prepared.rename("content", &storage.files, &to)?;
            #[cfg(unix)]
            prepared.open(".")?.sync_all()?;
            storage.sync_parent(&to)?;
            Ok(to)
        }
    }
}

fn validate_move(storage: &UserStorage, from: &str, to: &str, overwrite: bool) -> Result<()> {
    storage.check_path(from, false)?;
    storage.check_path(to, false)?;
    storage.ensure_capacity(to)?;
    if from == to || to.starts_with(&format!("{from}/")) || from.starts_with(&format!("{to}/")) {
        return Err(AppError::bad_request(
            "Déplacement ou copie dans la même arborescence invalide.",
        ));
    }
    storage.files.open_dir(disk_path(parent(to)))?;
    let mut budget = crate::storage::MAX_OBJECTS;
    validate_tree_paths(&storage.files, from, to, &mut budget)?;
    let source = file_identity(&storage.files, from)?;
    let source_is_directory = storage.files.metadata(from)?.is_dir();
    if source_is_directory {
        for ancestor in ancestors(to) {
            if source == file_identity(&storage.files, disk_path(&ancestor))? {
                return Err(AppError::bad_request(
                    "La destination est dans le dossier source.",
                ));
            }
        }
    }
    if storage.files.try_exists(to)? {
        let target = file_identity(&storage.files, to)?;
        if source == target {
            return Err(AppError::bad_request(
                "La source et la destination sont le même objet.",
            ));
        }
        if storage.files.metadata(to)?.is_dir() {
            for ancestor in ancestors(from) {
                if target == file_identity(&storage.files, disk_path(&ancestor))? {
                    return Err(AppError::bad_request("La destination contient la source."));
                }
            }
        }
    }
    if !overwrite && storage.files.try_exists(to)? {
        return Err(AppError::new(
            StatusCode::PRECONDITION_FAILED,
            "La destination existe déjà.",
        ));
    }
    Ok(())
}

fn file_identity(directory: &cap_std::fs::Dir, path: &str) -> Result<same_file::Handle> {
    let file = if directory.metadata(path)?.is_dir() {
        directory.open_dir(path)?.into_std_file()
    } else {
        directory.open(path)?.into_std()
    };
    Ok(same_file::Handle::from_file(file)?)
}

fn validate_tree_paths(
    directory: &cap_std::fs::Dir,
    source: &str,
    target: &str,
    remaining: &mut usize,
) -> Result<()> {
    validate_path(target, false)?;
    if *remaining == 0 {
        return Err(AppError::new(
            StatusCode::INSUFFICIENT_STORAGE,
            "Arborescence trop grande.",
        ));
    }
    *remaining -= 1;
    let metadata = directory.symlink_metadata(source)?;
    if metadata.is_symlink() {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "Lien symbolique interdit.",
        ));
    }
    if metadata.is_file() {
        return Ok(());
    }
    if !metadata.is_dir() {
        return Err(AppError::bad_request("Fichier spécial interdit."));
    }
    let child = directory.open_dir(source)?;
    for item in child.entries()? {
        let name = item?
            .file_name()
            .into_string()
            .map_err(|_| AppError::bad_request("Nom non UTF-8."))?;
        validate_tree_paths(&child, &name, &format!("{target}/{name}"), remaining)?;
    }
    Ok(())
}

fn tree_size(
    directory: &cap_std::fs::Dir,
    path: &str,
    depth: usize,
    remaining: &mut usize,
) -> Result<u64> {
    if *remaining == 0 {
        return Err(AppError::new(
            StatusCode::INSUFFICIENT_STORAGE,
            "Trop de fichiers dans la copie.",
        ));
    }
    *remaining -= 1;
    if depth > 32 {
        return Err(AppError::bad_request("Arborescence trop profonde."));
    }
    let metadata = directory.symlink_metadata(path)?;
    if metadata.is_symlink() {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "Lien symbolique interdit.",
        ));
    }
    if metadata.is_file() {
        return Ok(metadata.len());
    }
    if !metadata.is_dir() {
        return Err(AppError::bad_request("Type de fichier interdit."));
    }
    let child = directory.open_dir(path)?;
    let mut total = 0u64;
    for item in child.entries()? {
        total = total
            .checked_add(tree_size(
                &child,
                item?
                    .file_name()
                    .to_str()
                    .ok_or_else(|| AppError::bad_request("Nom non UTF-8."))?,
                depth + 1,
                remaining,
            )?)
            .ok_or_else(AppError::internal)?;
    }
    Ok(total)
}

fn copy_tree(
    source: &cap_std::fs::Dir,
    from: &str,
    target: &cap_std::fs::Dir,
    to: &str,
    depth: usize,
) -> Result<()> {
    if depth > 32 {
        return Err(AppError::bad_request("Arborescence trop profonde."));
    }
    let metadata = source.symlink_metadata(from)?;
    if metadata.is_symlink() {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "Lien symbolique interdit.",
        ));
    }
    if metadata.is_file() {
        source.copy(from, target, to)?;
        target
            .open_with(to, cap_std::fs::OpenOptions::new().read(true).write(true))?
            .sync_all()?;
        return Ok(());
    }
    if !metadata.is_dir() {
        return Err(AppError::bad_request("Type de fichier interdit."));
    }
    target.create_dir(to)?;
    let source = source.open_dir(from)?;
    let target = target.open_dir(to)?;
    for item in source.entries()? {
        let filename = item?
            .file_name()
            .into_string()
            .map_err(|_| AppError::bad_request("Nom non UTF-8."))?;
        copy_tree(&source, &filename, &target, &filename, depth + 1)?;
    }
    #[cfg(unix)]
    target.open(".")?.sync_all()?;
    Ok(())
}

pub async fn trash(state: &AppState, user: &User) -> Result<Vec<TrashEntry>> {
    let guard = state.mutations.clone().lock_owned().await;
    let storage = state.storage.clone();
    let uid = user.id.clone();
    blocking(&state.filesystem, move || {
        let _guard = guard;
        storage.user(&uid)?.trash_list()
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::{Mutation, apply_mutation, blocking, register};
    use std::sync::{Arc, mpsc};
    use tokio::sync::{Notify, Semaphore};

    #[tokio::test]
    async fn test_disk_budget_should_remain_reserved_when_request_is_cancelled() {
        let slots = Arc::new(Semaphore::new(1));
        let worker_slots = slots.clone();
        let started = Arc::new(Notify::new());
        let worker_started = started.clone();
        let (release, wait) = mpsc::channel();
        let request = tokio::spawn(async move {
            blocking(&worker_slots, move || {
                worker_started.notify_one();
                wait.recv().expect("controlled fixture release");
                Ok(())
            })
            .await
        });
        started.notified().await;
        request.abort();
        assert!(request.await.expect_err("cancelled request").is_cancelled());
        let rejected = blocking(&slots, || Ok(())).await;
        release.send(()).expect("release fixture work");

        assert_eq!(
            rejected.expect_err("budget remains reserved").status,
            axum::http::StatusCode::SERVICE_UNAVAILABLE
        );
        let _permit = slots.acquire().await.expect("budget released after work");
    }

    #[tokio::test]
    async fn test_metadata_should_keep_its_lock_when_request_is_cancelled_during_registration() {
        let (_directory, state, user) = crate::test_support::instance().await;
        let storage = state.storage.user(&user.id).expect("storage");
        storage
            .files
            .write("notes.txt", b"fixture")
            .expect("fixture file");
        let entry = storage.entry("notes.txt").expect("disk metadata");
        let started = Arc::new(Notify::new());
        let worker_started = started.clone();
        let (release, wait) = mpsc::channel();
        let database = state.db.clone();
        let blocker = tokio::spawn(async move {
            database
                .call(move |_| {
                    worker_started.notify_one();
                    wait.recv().expect("controlled database release");
                    Ok(())
                })
                .await
        });
        started.notified().await;
        let guard = Arc::new(state.mutations.clone().lock_owned().await);
        let mut request = Box::pin(register(&state, &user, vec![entry], guard));
        assert!(futures_util::poll!(request.as_mut()).is_pending());
        drop(request);
        let remains_locked = state.mutations.try_lock().is_err();
        release.send(()).expect("release database");
        blocker.await.expect("blocker task").expect("blocker work");

        assert!(
            remains_locked,
            "an unobserved index write must finish before another mutation starts"
        );
        let _guard = state.mutations.lock().await;
        let count: i64 = state
            .db
            .call(move |db| {
                Ok(db.query_row(
                    "SELECT COUNT(*) FROM entries WHERE user_id = ?1 AND path = 'notes.txt'",
                    [user.id],
                    |row| row.get(0),
                )?)
            })
            .await
            .expect("registered metadata");
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn test_copy_should_remove_staging_when_archiving_the_destination_fails() {
        let (_directory, state, user) = crate::test_support::instance().await;
        let storage = state.storage.user(&user.id).expect("storage");
        storage
            .files
            .write("source.txt", b"source")
            .expect("source");
        storage
            .files
            .write("target.txt", b"target")
            .expect("target");
        let id = state.random().expect("archive id");
        let manifest = format!("{id}.json");
        storage
            .trash
            .write(&manifest, b"reserved fixture metadata")
            .expect("collision fixture");

        let result = apply_mutation(
            storage,
            Mutation::Copy {
                from: "source.txt".to_owned(),
                to: "target.txt".to_owned(),
                overwrite: true,
            },
            &id,
            state.now(),
            user.quota,
        );

        assert_eq!(
            result.expect_err("archive collision").status,
            axum::http::StatusCode::CONFLICT
        );
        let storage = state.storage.user(&user.id).expect("storage after failure");
        assert_eq!(
            storage.files.read("source.txt").expect("source remains"),
            b"source"
        );
        assert_eq!(
            storage.files.read("target.txt").expect("target remains"),
            b"target"
        );
        assert_eq!(
            storage
                .temporary
                .entries()
                .expect("staging directory")
                .count(),
            0
        );
        assert_eq!(
            storage.trash.read(manifest).expect("reserved manifest"),
            b"reserved fixture metadata"
        );
        assert!(!storage.trash.try_exists(id).expect("no published archive"));
    }
}
