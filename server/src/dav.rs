use std::time::{Duration, UNIX_EPOCH};

use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

use crate::{
    auth::{authenticate, check_browser_write},
    database::User,
    error::{AppError, Result},
    files::{self, Entry, Mutation},
    paths::validate_path,
    state::AppState,
};

const DAV: &str = "DAV:";
const OC: &str = "http://owncloud.org/ns";
const NC: &str = "http://nextcloud.org/ns";

pub fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn xml(body: String, status: StatusCode) -> Response {
    (
        status,
        [("content-type", "application/xml; charset=utf-8")],
        body,
    )
        .into_response()
}

pub fn href(user: &User, path: &str, directory: bool) -> String {
    let mut result = format!("/remote.php/dav/files/{}/", user.username);
    result.push_str(
        &path
            .split('/')
            .map(|part| utf8_percent_encode(part, NON_ALPHANUMERIC).to_string())
            .collect::<Vec<_>>()
            .join("/"),
    );
    if directory && !result.ends_with('/') {
        result.push('/');
    }
    result
}

pub fn file_path(raw: &str, user: &User) -> Result<String> {
    if raw.contains('\\') {
        return Err(AppError::bad_request(
            "Antislash non encodé dans une URL WebDAV.",
        ));
    }
    let decoded = percent_decode_str(raw)
        .decode_utf8()
        .map_err(|_| AppError::bad_request("Chemin non UTF-8."))?;
    let path = if matches!(
        decoded.as_ref(),
        "/remote.php/dav" | "/remote.php/dav/" | "/remote.php/dav/files" | "/remote.php/dav/files/"
    ) {
        ""
    } else if let Some(rest) = decoded.strip_prefix("/remote.php/dav/files/") {
        let (username, path) = rest.split_once('/').unwrap_or((rest, ""));
        if username != user.username {
            return Err(AppError::new(
                StatusCode::NOT_FOUND,
                "Ressource introuvable.",
            ));
        }
        path
    } else if let Some(path) = decoded.strip_prefix("/remote.php/webdav") {
        if !path.is_empty() && !path.starts_with('/') {
            return Err(AppError::bad_request("Chemin WebDAV invalide."));
        }
        path.strip_prefix('/').unwrap_or(path)
    } else {
        return Err(AppError::new(
            StatusCode::NOT_FOUND,
            "Ressource WebDAV inconnue.",
        ));
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    validate_path(path, true)?;
    Ok(path.to_owned())
}

pub fn destination(state: &AppState, headers: &HeaderMap, user: &User) -> Result<String> {
    let raw = headers
        .get("destination")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| AppError::bad_request("Destination manquante."))?;
    if raw.contains('\\') {
        return Err(AppError::bad_request(
            "Antislash non encodé dans une URL WebDAV.",
        ));
    }
    let origin = url::Url::parse(&state.config.public_url).map_err(|_| AppError::internal())?;
    let url = origin
        .join(raw)
        .map_err(|_| AppError::bad_request("Destination invalide."))?;
    if url.scheme() != origin.scheme()
        || url.origin() != origin.origin()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "Destination externe interdite.",
        ));
    }
    file_path(url.path(), user)
}

pub async fn handle(State(state): State<AppState>, request: Request) -> Result<Response> {
    let method = request.method().as_str().to_owned();
    if method == "OPTIONS" {
        return Ok((
            StatusCode::NO_CONTENT,
            [
                ("dav", "1"),
                (
                    "allow",
                    "OPTIONS, PROPFIND, PROPPATCH, GET, HEAD, PUT, MKCOL, DELETE, MOVE, COPY",
                ),
            ],
        )
            .into_response());
    }
    let identity = authenticate(&state, request.headers()).await?;
    if identity.session.is_some() && !matches!(method.as_str(), "GET" | "HEAD" | "PROPFIND") {
        check_browser_write(&state, request.headers())?;
    }
    let raw_path = request.uri().path();
    if raw_path.starts_with("/remote.php/dav/uploads/") {
        return crate::chunks::handle(&state, &identity.user, request).await;
    }
    let path = file_path(raw_path, &identity.user)?;
    let (parts, body) = request.into_parts();
    match method.as_str() {
        "GET" | "HEAD" => {
            files::download(
                &state,
                &identity.user,
                &path,
                &parts.headers,
                method == "HEAD",
            )
            .await
        }
        "PROPFIND" => propfind(&state, &identity.user, &path, &parts.headers, body).await,
        "PROPPATCH" => proppatch(&state, &identity.user, &path, body).await,
        "PUT" => {
            let (entry, created) =
                files::upload(&state, &identity.user, &path, parts.headers.clone(), body).await?;
            let mut response = if created {
                StatusCode::CREATED
            } else {
                StatusCode::NO_CONTENT
            }
            .into_response();
            response.headers_mut().insert(
                "etag",
                format!("\"{}\"", entry.etag)
                    .parse()
                    .map_err(|_| AppError::internal())?,
            );
            response.headers_mut().insert(
                "oc-fileid",
                entry
                    .id
                    .to_string()
                    .parse()
                    .map_err(|_| AppError::internal())?,
            );
            if parts.headers.contains_key("x-oc-mtime") {
                response
                    .headers_mut()
                    .insert("x-oc-mtime", "accepted".parse().expect("constant header"));
            }
            Ok(response)
        }
        "MKCOL" => {
            if !to_bytes(body, 1)
                .await
                .map_err(|_| {
                    AppError::new(
                        StatusCode::UNSUPPORTED_MEDIA_TYPE,
                        "MKCOL avec contenu non pris en charge.",
                    )
                })?
                .is_empty()
            {
                return Err(AppError::new(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "MKCOL avec contenu non pris en charge.",
                ));
            }
            files::mutate(
                &state,
                &identity.user,
                Mutation::Directory(path),
                parts.headers,
            )
            .await?;
            Ok(StatusCode::CREATED.into_response())
        }
        "DELETE" => {
            files::mutate(&state, &identity.user, Mutation::Trash(path), parts.headers).await?;
            Ok(StatusCode::NO_CONTENT.into_response())
        }
        "MOVE" | "COPY" => {
            let to = destination(&state, &parts.headers, &identity.user)?;
            let overwrite = match parts
                .headers
                .get("overwrite")
                .and_then(|value| value.to_str().ok())
            {
                None | Some("T") => true,
                Some("F") => false,
                _ => return Err(AppError::bad_request("Overwrite invalide.")),
            };
            let mutation = if method == "MOVE" {
                Mutation::Move {
                    from: path,
                    to,
                    overwrite,
                }
            } else {
                Mutation::Copy {
                    from: path,
                    to,
                    overwrite,
                }
            };
            files::mutate(&state, &identity.user, mutation, parts.headers).await?;
            Ok(StatusCode::CREATED.into_response())
        }
        _ => Err(AppError::new(
            StatusCode::METHOD_NOT_ALLOWED,
            "Méthode WebDAV non prise en charge.",
        )),
    }
}

#[derive(Clone)]
struct Property {
    namespace: String,
    name: String,
}

fn parse_properties(bytes: &[u8], root_name: &str) -> Result<(Vec<Property>, bool)> {
    if bytes.is_empty() && root_name == "propfind" {
        return Ok((default_properties(), false));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| AppError::bad_request("XML non UTF-8."))?;
    let document = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 2048,
            ..Default::default()
        },
    )
    .map_err(|_| AppError::bad_request("Document XML invalide."))?;
    let root = document.root_element();
    if root.tag_name().name() != root_name || root.tag_name().namespace() != Some(DAV) {
        return Err(AppError::bad_request("Requête WebDAV XML invalide."));
    }
    if root
        .children()
        .any(|node| node.has_tag_name((DAV, "allprop")))
    {
        return Ok((default_properties(), false));
    }
    if root
        .children()
        .any(|node| node.has_tag_name((DAV, "propname")))
    {
        return Ok((default_properties(), true));
    }
    let mut properties = Vec::new();
    for prop in root
        .descendants()
        .filter(|node| node.has_tag_name((DAV, "prop")))
    {
        for node in prop.children().filter(|node| node.is_element()) {
            if node.tag_name().name().len() > 64
                || node.tag_name().namespace().unwrap_or("").len() > 256
            {
                return Err(AppError::bad_request("Propriété XML trop longue."));
            }
            if properties.len() >= 64 {
                return Err(AppError::bad_request("Trop de propriétés demandées."));
            }
            properties.push(Property {
                namespace: node.tag_name().namespace().unwrap_or("").to_owned(),
                name: node.tag_name().name().to_owned(),
            });
        }
    }
    if properties.is_empty() {
        return Err(AppError::bad_request("Aucune propriété demandée."));
    }
    Ok((properties, false))
}

fn default_properties() -> Vec<Property> {
    [
        (DAV, "displayname"),
        (DAV, "resourcetype"),
        (DAV, "getcontentlength"),
        (DAV, "getcontenttype"),
        (DAV, "getetag"),
        (DAV, "getlastmodified"),
        (OC, "fileid"),
        (OC, "id"),
        (OC, "permissions"),
        (OC, "size"),
        (OC, "favorite"),
        (OC, "share-types"),
        (NC, "has-preview"),
    ]
    .into_iter()
    .map(|(namespace, name)| Property {
        namespace: namespace.to_owned(),
        name: name.to_owned(),
    })
    .collect()
}

fn property_value(property: &Property, entry: &Entry, user: &User, used: u64) -> Option<String> {
    let value = match (property.namespace.as_str(), property.name.as_str()) {
        (DAV, "displayname") => escape(&entry.disk.name),
        (DAV, "resourcetype") if entry.disk.is_directory => "<d:collection/>".to_owned(),
        (DAV, "resourcetype" | "supported-report-set") => String::new(),
        (DAV, "getcontentlength") if entry.disk.is_directory => "0".to_owned(),
        (OC, "size") if entry.size_status == crate::folder_sizes::SizeStatus::Pending => {
            "-1".to_owned()
        }
        (DAV, "getcontentlength") | (OC, "size") => entry.disk.size.to_string(),
        (DAV, "getcontenttype") if entry.disk.is_directory => "httpd/unix-directory".to_owned(),
        (DAV, "getcontenttype") => mime_guess::from_path(&entry.disk.name)
            .first_or_octet_stream()
            .to_string(),
        (DAV, "getetag") => escape(&format!("\"{}\"", entry.etag)),
        (DAV, "getlastmodified") => httpdate::fmt_http_date(
            UNIX_EPOCH + Duration::from_secs(entry.disk.modified.max(0) as u64),
        ),
        (DAV, "quota-used-bytes") => used.to_string(),
        (DAV, "quota-available-bytes") => user.quota.saturating_sub(used).to_string(),
        (OC, "fileid" | "id") => entry.id.to_string(),
        (OC, "permissions") if entry.disk.is_directory => "DNVCK".to_owned(),
        (OC, "permissions") if entry.shared => "SRDNVW".to_owned(),
        (OC, "permissions") => "RDNVW".to_owned(),
        (OC, "favorite") | (NC, "is-encrypted") => "0".to_owned(),
        (OC, "owner-id" | "owner-display-name") => escape(&user.username),
        (NC, "has-preview") => "false".to_owned(),
        (OC, "share-types") if entry.shared => "<p:share-type>3</p:share-type>".to_owned(),
        (OC, "share-types") => String::new(),
        _ => return None,
    };
    Some(value)
}

fn element(property: &Property, contents: &str) -> String {
    if property.namespace.is_empty() {
        return format!("<{}>{contents}</{}>", property.name, property.name);
    }
    format!(
        "<p:{} xmlns:p=\"{}\">{contents}</p:{}>",
        property.name,
        escape(&property.namespace),
        property.name
    )
}

pub async fn propfind(
    state: &AppState,
    user: &User,
    path: &str,
    headers: &HeaderMap,
    body: Body,
) -> Result<Response> {
    let _slot = state.metadata.clone().try_acquire_owned().map_err(|_| {
        AppError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "Trop de listes simultanées.",
        )
    })?;
    let depth = headers
        .get("depth")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("infinity");
    if !matches!(depth, "0" | "1") {
        return Ok(xml(
            "<?xml version=\"1.0\"?><d:error xmlns:d=\"DAV:\"><d:propfind-finite-depth/></d:error>"
                .to_owned(),
            StatusCode::FORBIDDEN,
        ));
    }
    let bytes = to_bytes(body, 65536)
        .await
        .map_err(|_| AppError::new(StatusCode::PAYLOAD_TOO_LARGE, "XML trop volumineux."))?;
    let (properties, names_only) = parse_properties(&bytes, "propfind")?;
    let entries = files::properties(state, user, path, depth == "1").await?;
    let used = if properties
        .iter()
        .any(|property| property.namespace == DAV && property.name.starts_with("quota-"))
    {
        files::usage(state, user).await?
    } else {
        0
    };
    let mut result =
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><d:multistatus xmlns:d=\"DAV:\">".to_owned();
    for entry in entries {
        let mut supported = String::new();
        let mut missing = String::new();
        for property in &properties {
            if let Some(value) = property_value(property, &entry, user, used) {
                supported.push_str(&element(property, if names_only { "" } else { &value }));
            } else {
                missing.push_str(&element(property, ""));
            }
        }
        result.push_str(&format!(
            "<d:response><d:href>{}</d:href>",
            escape(&href(user, &entry.disk.path, entry.disk.is_directory))
        ));
        if !supported.is_empty() {
            result.push_str(&format!("<d:propstat><d:prop>{supported}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>"));
        }
        if !missing.is_empty() {
            result.push_str(&format!("<d:propstat><d:prop>{missing}</d:prop><d:status>HTTP/1.1 404 Not Found</d:status></d:propstat>"));
        }
        result.push_str("</d:response>");
        if result.len() > 4 * 1024 * 1024 {
            return Err(AppError::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "Réponse WebDAV trop volumineuse.",
            ));
        }
    }
    result.push_str("</d:multistatus>");
    Ok(xml(result, StatusCode::MULTI_STATUS))
}

async fn proppatch(state: &AppState, user: &User, path: &str, body: Body) -> Result<Response> {
    files::inspect(state, user, path).await?;
    let bytes = to_bytes(body, 65536)
        .await
        .map_err(|_| AppError::new(StatusCode::PAYLOAD_TOO_LARGE, "XML trop volumineux."))?;
    let (properties, _) = parse_properties(&bytes, "propertyupdate")?;
    let values = properties
        .iter()
        .map(|property| element(property, ""))
        .collect::<String>();
    Ok(xml(
        format!(
            "<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\"><d:response><d:href>{}</d:href><d:propstat><d:prop>{values}</d:prop><d:status>HTTP/1.1 403 Forbidden</d:status></d:propstat></d:response></d:multistatus>",
            escape(&href(user, path, false))
        ),
        StatusCode::MULTI_STATUS,
    ))
}
