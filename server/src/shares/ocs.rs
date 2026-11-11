use std::collections::BTreeMap;

use axum::{
    body::to_bytes,
    extract::Request,
    http::{Method, StatusCode},
};
use serde_json::{Value, json};
use time::{
    Date, OffsetDateTime,
    format_description::{parse_borrowed, well_known::Rfc3339},
};
use zeroize::Zeroizing;

use super::{Create, Share, Update, missing};
use crate::{
    auth::{self, Identity},
    database::User,
    error::{AppError, Result},
    state::AppState,
};

const ROOT: &str = "apps/files_sharing/api/v1/";

async fn parameters(request: Request) -> Result<BTreeMap<String, String>> {
    let mut values = BTreeMap::new();
    for (key, value) in url::form_urlencoded::parse(request.uri().query().unwrap_or("").as_bytes())
    {
        if values
            .insert(key.into_owned(), value.into_owned())
            .is_some()
        {
            return Err(AppError::bad_request("Paramètre OCS répété."));
        }
    }
    if matches!(*request.method(), Method::GET | Method::DELETE) {
        return Ok(values);
    }
    let is_json = request
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.split(';').next() == Some("application/json"));
    let body = Zeroizing::new(
        to_bytes(request.into_body(), 16384)
            .await
            .map_err(|_| AppError::bad_request("Requête OCS trop longue ou illisible."))?
            .to_vec(),
    );
    let pairs: Vec<(String, String)> = if is_json {
        let Value::Object(object) = serde_json::from_slice(&body)
            .map_err(|_| AppError::bad_request("Requête OCS invalide."))?
        else {
            return Err(AppError::bad_request("Objet OCS attendu."));
        };
        object
            .into_iter()
            .map(|(key, value)| {
                let text = match value {
                    Value::String(value) => value,
                    Value::Number(value) => value.to_string(),
                    Value::Bool(value) => value.to_string(),
                    Value::Null => String::new(),
                    _ => return Err(AppError::bad_request("Valeur OCS invalide.")),
                };
                Ok((key, text))
            })
            .collect::<Result<_>>()?
    } else {
        url::form_urlencoded::parse(&body).into_owned().collect()
    };
    for (key, value) in pairs {
        if values.insert(key, value).is_some() {
            return Err(AppError::bad_request("Paramètre OCS répété."));
        }
    }
    Ok(values)
}

fn expiration(value: &str) -> Result<Option<i64>> {
    if value.is_empty() {
        return Ok(None);
    }
    if let Ok(date) = OffsetDateTime::parse(value, &Rfc3339) {
        return Ok(Some(date.unix_timestamp()));
    }
    let format = parse_borrowed::<3>("[year]-[month]-[day]").map_err(|_| AppError::internal())?;
    let date = Date::parse(value, &format)
        .map_err(|_| AppError::bad_request("Date OCS invalide (AAAA-MM-JJ attendu)."))?;
    Ok(Some(date.midnight().assume_utc().unix_timestamp()))
}

fn expiration_text(value: Option<i64>) -> Option<String> {
    let value = OffsetDateTime::from_unix_timestamp(value?).ok()?;
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        value.year(),
        u8::from(value.month()),
        value.day(),
        value.hour(),
        value.minute(),
        value.second()
    ))
}

fn output(share: Share, user: &User) -> Value {
    let mut password = None;
    if share.password_protected {
        password = Some("redacted");
    }
    json!({
        "id": share.id.to_string(), "share_type": 3, "uid_owner": user.username,
        "displayname_owner": user.username, "uid_file_owner": user.username,
        "displayname_file_owner": user.username, "permissions": 1, "stime": share.created_at,
        "expiration": expiration_text(share.expires_at), "token": share.token.as_str(), "url": share.url,
        "path": format!("/{}", share.path), "item_type": "file", "item_source": share.entry_id,
        "file_source": share.entry_id, "file_target": format!("/{}", share.name), "mtime": share.modified,
        "mimetype": mime_guess::from_path(&share.name).first_or_octet_stream().essence_str(),
        "share_with": password, "share_with_displayname": "Lien public", "password": password,
        "mail_send": 0, "hide_download": 0, "attributes": null, "note": "", "label": "",
        "can_edit": true, "can_delete": true, "has_preview": false,
        "litecloud_starts_at": share.starts_at,
    })
}

fn validate_permissions(values: &BTreeMap<String, String>) -> Result<()> {
    if values.get("shareType").is_some_and(|value| value != "3")
        || values.get("permissions").is_some_and(|value| value != "1")
        || ["publicUpload", "hideDownload", "sendMail"]
            .iter()
            .any(|key| {
                values
                    .get(*key)
                    .is_some_and(|value| !matches!(value.as_str(), "" | "false" | "0"))
            })
        || values
            .get("shareWith")
            .is_some_and(|value| !value.is_empty())
        || values
            .get("attributes")
            .is_some_and(|value| !matches!(value.as_str(), "" | "[]" | "null"))
    {
        return Err(AppError::bad_request(
            "Seuls les liens publics en lecture seule sont pris en charge.",
        ));
    }
    Ok(())
}

pub async fn handle(
    state: &AppState,
    identity: Identity,
    request: Request,
    endpoint: &str,
) -> Result<Value> {
    if request
        .headers()
        .get("ocs-apirequest")
        .and_then(|value| value.to_str().ok())
        != Some("true")
    {
        return Err(AppError::new(
            StatusCode::FORBIDDEN,
            "En-tête OCS-APIRequest requis.",
        ));
    }
    let method = request.method().clone();
    let headers = request.headers().clone();
    if identity.session.is_some() && !matches!(method, Method::GET | Method::HEAD) {
        auth::check_browser_write(state, &headers)?;
    }
    let tail = endpoint.strip_prefix(ROOT).ok_or_else(missing)?;
    let user = identity.user.clone();
    let mut values = parameters(request).await?;
    if tail == "sharees" && method == Method::GET {
        return Ok(
            json!({"exact": {"users": [], "groups": [], "remotes": [], "emails": []},
            "users": [], "groups": [], "remotes": [], "emails": [], "circles": [], "rooms": [], "lookup": []}),
        );
    }
    if tail == "shares" && method == Method::GET {
        if values
            .get("shared_with_me")
            .is_some_and(|value| value == "true" || value == "1")
        {
            return Ok(json!([]));
        }
        let path = values
            .remove("path")
            .map(|path| path.trim_start_matches('/').to_owned());
        return Ok(Value::Array(
            super::list(state, &identity, path)
                .await?
                .into_iter()
                .map(|share| output(share, &user))
                .collect(),
        ));
    }
    if tail == "shares" && method == Method::POST {
        validate_permissions(&values)?;
        if values.get("shareType").map(String::as_str) != Some("3") {
            return Err(AppError::bad_request("Type de partage public requis."));
        }
        let path = values
            .remove("path")
            .ok_or_else(|| AppError::bad_request("Chemin requis."))?;
        let expires_at = values
            .get("expireDate")
            .map(|value| expiration(value))
            .transpose()?
            .flatten();
        let input = Create {
            path: path.trim_start_matches('/').to_owned(),
            password: values.remove("password").map(Zeroizing::new),
            starts_at: None,
            expires_at,
        };
        return Ok(output(
            super::create(state, &identity, input, &headers).await?,
            &user,
        ));
    }
    let id: i64 = tail
        .strip_prefix("shares/")
        .ok_or_else(missing)?
        .parse()
        .map_err(|_| missing())?;
    if method == Method::DELETE {
        super::revoke(state, &identity, id).await?;
        return Ok(json!([]));
    }
    let uid = user.id.clone();
    let actor = identity.clone();
    let clock = state.secrets.now.clone();
    let existing = state
        .db
        .call(move |db| {
            auth::require_current_identity(db, &actor, clock())?;
            super::lookup(db, id, &uid)
        })
        .await?
        .view(state)?;
    if method == Method::GET {
        return Ok(output(existing, &user));
    }
    if method != Method::PUT {
        return Err(AppError::new(
            StatusCode::METHOD_NOT_ALLOWED,
            "Méthode OCS refusée.",
        ));
    }
    validate_permissions(&values)?;
    let mut expires_at = existing.expires_at;
    if let Some(value) = values.get("expireDate") {
        expires_at = expiration(value)?;
    }
    let input = Update {
        password: values.remove("password").map(Zeroizing::new),
        starts_at: existing.starts_at,
        expires_at,
    };
    Ok(output(
        super::update(state, &identity, id, input).await?,
        &user,
    ))
}
