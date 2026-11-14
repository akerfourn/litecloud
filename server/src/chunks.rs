use std::{
    collections::VecDeque,
    io::{Read, Write},
    sync::Arc,
};

use axum::{
    body::{Body, Bytes},
    extract::Request,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use cap_std::fs::{Dir, OpenOptions};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncReadExt;

use crate::{
    database::User,
    dav,
    error::{AppError, Result},
    files,
    state::AppState,
};

pub(crate) const MAX_CHUNKS: usize = 10_000;

#[derive(Serialize, Deserialize)]
struct UploadMetadata {
    destination: String,
    updated_at: i64,
}

fn parse_path(raw: &str, user: &User) -> Result<(String, String)> {
    let decoded = percent_encoding::percent_decode_str(raw)
        .decode_utf8()
        .map_err(|_| AppError::bad_request("Chemin invalide."))?;
    let prefix = format!("/remote.php/dav/uploads/{}/", user.username);
    let rest = decoded
        .strip_prefix(&prefix)
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "Téléversement introuvable."))?;
    let rest = rest.trim_end_matches('/');
    let (id, part) = rest.split_once('/').unwrap_or((rest, ""));
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
        || part.contains('/')
    {
        return Err(AppError::bad_request(
            "Identifiant de téléversement invalide.",
        ));
    }
    Ok((id.to_owned(), part.to_owned()))
}

fn metadata(directory: &Dir, now: i64) -> Result<UploadMetadata> {
    let metadata: UploadMetadata =
        serde_json::from_reader(directory.open(".upload.json")?.take(4096))
            .map_err(|_| AppError::bad_request("Métadonnées de téléversement invalides."))?;
    if now - metadata.updated_at > 86400 {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "Téléversement expiré.",
        ));
    }
    Ok(metadata)
}

fn write_metadata(directory: &Dir, metadata: &UploadMetadata) -> Result<()> {
    let mut file = directory.open_with(
        ".upload.json.new",
        OpenOptions::new().write(true).create(true).truncate(true),
    )?;
    file.write_all(&serde_json::to_vec(metadata).map_err(|_| AppError::internal())?)?;
    file.sync_all()?;
    directory.rename(".upload.json.new", directory, ".upload.json")?;
    Ok(())
}

pub async fn handle(state: &AppState, user: &User, request: Request) -> Result<Response> {
    let (id, part) = parse_path(request.uri().path(), user)?;
    let method = request.method().as_str().to_owned();
    let (parts, body) = request.into_parts();
    if let Some(value) = parts.headers.get("oc-total-length") {
        let total = value
            .to_str()
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .ok_or_else(|| AppError::bad_request("OC-Total-Length invalide."))?;
        if total > state.config.max_upload_bytes.min(user.quota) {
            return Err(AppError::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "Taille maximale ou quota dépassé.",
            ));
        }
    }
    let destination = if matches!(method.as_str(), "MKCOL" | "PUT" | "MOVE") {
        Some(dav::destination(state, &parts.headers, user)?)
    } else {
        None
    };
    match method.as_str() {
        "MKCOL" if part.is_empty() => {
            create(state, user, id, destination.expect("destination"), body).await
        }
        "PUT" if numeric_part(&part).is_some() => {
            put(
                state,
                user,
                id,
                part,
                destination.expect("destination"),
                parts.headers,
                body,
            )
            .await
        }
        "MOVE" if part == ".file" => {
            assemble(
                state,
                user,
                id,
                destination.expect("destination"),
                parts.headers,
            )
            .await
        }
        "DELETE" if part.is_empty() => remove(state, user, id).await,
        "DELETE" if numeric_part(&part).is_some() => remove_part(state, user, id, part).await,
        "PROPFIND" => list(state, user, id, &parts.headers).await,
        _ => Err(AppError::new(
            StatusCode::METHOD_NOT_ALLOWED,
            "Opération de téléversement non prise en charge.",
        )),
    }
}

async fn create(
    state: &AppState,
    user: &User,
    id: String,
    destination: String,
    body: Body,
) -> Result<Response> {
    let bytes = axum::body::to_bytes(body, 1)
        .await
        .map_err(|_| AppError::bad_request("MKCOL avec contenu interdit."))?;
    if !bytes.is_empty() {
        return Err(AppError::bad_request("MKCOL avec contenu interdit."));
    }
    crate::paths::validate_path(&destination, false)?;
    let guard = state.mutations.clone().lock_owned().await;
    crate::storage_usage::invalidate(state, &user.id, crate::storage::StorageArea::Chunks, "")
        .await?;
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let now = state.now();
    files::blocking(&state.filesystem, move || {
        let _guard = guard;
        let storage = storage.user(&uid)?;
        for item in storage.chunks.entries()? {
            let item = item?;
            let directory = storage.chunks.open_dir(item.file_name())?;
            if metadata(&directory, now).is_err() {
                storage.chunks.remove_dir_all(item.file_name())?;
            }
        }
        if storage.chunks.entries()?.count() >= 16 {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "Trop de téléversements incomplets.",
            ));
        }
        storage.chunks.create_dir(&id)?;
        write_metadata(
            &storage.chunks.open_dir(id)?,
            &UploadMetadata {
                destination,
                updated_at: now,
            },
        )
    })
    .await?;
    Ok(StatusCode::CREATED.into_response())
}

fn numeric_part(part: &str) -> Option<u32> {
    if part.is_empty() || part.len() > 20 || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse::<u32>()
        .ok()
        .filter(|number| (1..=MAX_CHUNKS as u32).contains(number))
}

async fn put(
    state: &AppState,
    user: &User,
    id: String,
    part: String,
    destination: String,
    headers: HeaderMap,
    body: Body,
) -> Result<Response> {
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let check_id = id.clone();
    let check_destination = destination.clone();
    let now = state.now();
    files::blocking(&state.filesystem, move || {
        let storage = storage.user(&uid)?;
        let directory = storage.chunks.open_dir(check_id)?;
        if metadata(&directory, now)?.destination != check_destination {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "La destination a changé.",
            ));
        }
        Ok(())
    })
    .await?;
    let temporary = files::receive(state, user, &headers, body).await?;
    let guard = state.mutations.clone().lock_owned().await;
    crate::storage_usage::invalidate(
        state,
        &user.id,
        crate::storage::StorageArea::Chunks,
        &format!("{id}/{part}"),
    )
    .await?;
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let quota = user.quota;
    files::blocking(&state.filesystem, move || {
        let _guard = guard;
        let storage = storage.user(&uid)?;
        if storage.usage()? > quota {
            return Err(AppError::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "Quota dépassé.",
            ));
        }
        let directory = storage.chunks.open_dir(id)?;
        if metadata(&directory, now)?.destination != destination {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "La destination a changé.",
            ));
        }
        temporary
            .directory
            .rename(&temporary.id, &directory, part)?;
        write_metadata(
            &directory,
            &UploadMetadata {
                destination,
                updated_at: now,
            },
        )
    })
    .await?;
    Ok(StatusCode::CREATED.into_response())
}

async fn assemble(
    state: &AppState,
    user: &User,
    id: String,
    destination: String,
    mut headers: HeaderMap,
) -> Result<Response> {
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let check_id = id.clone();
    let expected_destination = destination.clone();
    let now = state.now();
    let (directory, names, total) = files::blocking(&state.filesystem, move || {
        let directory = storage.user(&uid)?.chunks.open_dir(check_id)?;
        if metadata(&directory, now)?.destination != expected_destination {
            return Err(AppError::new(
                StatusCode::CONFLICT,
                "La destination a changé.",
            ));
        }
        let mut names = Vec::new();
        let mut total = 0u64;
        for item in directory.entries()? {
            let name = item?
                .file_name()
                .into_string()
                .map_err(|_| AppError::bad_request("Nom de fragment invalide."))?;
            if name.starts_with('.') {
                continue;
            }
            let number = numeric_part(&name)
                .ok_or_else(|| AppError::bad_request("Numéro de fragment invalide."))?;
            if names.len() >= MAX_CHUNKS {
                return Err(AppError::bad_request("Trop de fragments."));
            }
            total = total
                .checked_add(directory.metadata(&name)?.len())
                .ok_or_else(AppError::internal)?;
            names.push((number, name));
        }
        names.sort();
        if names.first().is_none_or(|(number, _)| *number != 1)
            || names.windows(2).any(|pair| pair[1].0 != pair[0].0 + 1)
        {
            return Err(AppError::bad_request("Fragments manquants ou dupliqués."));
        }
        Ok((
            Arc::new(directory),
            VecDeque::from(names.into_iter().map(|(_, name)| name).collect::<Vec<_>>()),
            total,
        ))
    })
    .await?;
    if headers.get("oc-total-length").is_some_and(|expected| {
        expected
            .to_str()
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            != Some(total)
    }) {
        return Err(AppError::bad_request(
            "Taille totale des fragments incorrecte.",
        ));
    }
    headers.insert(
        "content-length",
        total
            .to_string()
            .parse()
            .map_err(|_| AppError::internal())?,
    );
    let stream = futures_util::stream::try_unfold(
        (
            directory,
            names,
            None::<tokio::fs::File>,
            state.filesystem.clone(),
        ),
        |(directory, mut names, mut current, filesystem)| async move {
            loop {
                if current.is_none() {
                    let Some(name) = names.pop_front() else {
                        return Ok::<_, AppError>(None);
                    };
                    let dir = directory.clone();
                    current = Some(tokio::fs::File::from_std(
                        files::blocking(&filesystem, move || Ok(dir.open(name)?.into_std()))
                            .await?,
                    ));
                }
                let mut buffer = vec![0u8; 65536];
                let length = current
                    .as_mut()
                    .expect("current chunk")
                    .read(&mut buffer)
                    .await?;
                if length == 0 {
                    current = None;
                    continue;
                }
                buffer.truncate(length);
                return Ok(Some((
                    Bytes::from(buffer),
                    (directory, names, current, filesystem),
                )));
            }
        },
    );
    let (entry, created) = files::upload(
        state,
        user,
        &destination,
        headers,
        Body::from_stream(stream),
    )
    .await?;
    remove(state, user, id).await?;
    Ok((
        if created {
            StatusCode::CREATED
        } else {
            StatusCode::NO_CONTENT
        },
        [
            ("etag", format!("\"{}\"", entry.etag)),
            ("oc-fileid", entry.id.to_string()),
            ("x-oc-mtime", "accepted".to_owned()),
        ],
    )
        .into_response())
}

async fn remove(state: &AppState, user: &User, id: String) -> Result<Response> {
    let guard = state.mutations.clone().lock_owned().await;
    crate::storage_usage::invalidate(state, &user.id, crate::storage::StorageArea::Chunks, &id)
        .await?;
    let storage = state.storage.clone();
    let uid = user.id.clone();
    files::blocking(&state.filesystem, move || {
        let _guard = guard;
        storage.user(&uid)?.chunks.remove_dir_all(id)?;
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn remove_part(state: &AppState, user: &User, id: String, part: String) -> Result<Response> {
    let guard = state.mutations.clone().lock_owned().await;
    crate::storage_usage::invalidate(
        state,
        &user.id,
        crate::storage::StorageArea::Chunks,
        &format!("{id}/{part}"),
    )
    .await?;
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let now = state.now();
    files::blocking(&state.filesystem, move || {
        let _guard = guard;
        let directory = storage.user(&uid)?.chunks.open_dir(id)?;
        let mut record = metadata(&directory, now)?;
        directory.remove_file(part)?;
        record.updated_at = now;
        write_metadata(&directory, &record)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn list(state: &AppState, user: &User, id: String, headers: &HeaderMap) -> Result<Response> {
    if !matches!(
        headers.get("depth").and_then(|value| value.to_str().ok()),
        Some("0" | "1")
    ) {
        return Err(AppError::new(StatusCode::FORBIDDEN, "Depth 0 ou 1 requis."));
    }
    let storage = state.storage.clone();
    let uid = user.id.clone();
    let directory_id = id.clone();
    let now = state.now();
    let parts = files::blocking(&state.filesystem, move || {
        let directory = storage.user(&uid)?.chunks.open_dir(directory_id)?;
        metadata(&directory, now)?;
        let mut result = Vec::new();
        for item in directory.entries()? {
            let name = item?.file_name().to_string_lossy().into_owned();
            if numeric_part(&name).is_some() {
                result.push((name.clone(), directory.metadata(name)?.len()));
            }
            if result.len() > MAX_CHUNKS {
                return Err(AppError::bad_request("Trop de fragments."));
            }
        }
        Ok(result)
    })
    .await?;
    let base = format!("/remote.php/dav/uploads/{}/{id}/", user.username);
    let mut xml = format!(
        "<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\"><d:response><d:href>{}</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        dav::escape(&base)
    );
    if headers.get("depth").is_some_and(|value| value == "1") {
        for (name, size) in parts {
            xml.push_str(&format!("<d:response><d:href>{}{name}</d:href><d:propstat><d:prop><d:resourcetype/><d:getcontentlength>{size}</d:getcontentlength></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>", dav::escape(&base)));
        }
    }
    xml.push_str("</d:multistatus>");
    Ok(dav::xml(xml, StatusCode::MULTI_STATUS))
}
