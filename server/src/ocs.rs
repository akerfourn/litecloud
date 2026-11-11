use axum::{
    Json,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

use crate::{
    auth::authenticate,
    dav::{escape, xml},
    error::{AppError, Result},
    files,
    state::AppState,
};

pub async fn status() -> Json<Value> {
    Json(json!({
        "edition": "",
        "extendedSupport": false,
        "installed": true,
        "maintenance": false,
        "needsDbUpgrade": false,
        "productname": "LiteCloud",
        "version": "32.0.0.0",
        "versionstring": "32.0.0"
    }))
}

pub async fn handle(State(state): State<AppState>, request: Request) -> Result<Response> {
    let path = request.uri().path().to_owned();
    let endpoint = path
        .split_once(".php/")
        .map(|(_, tail)| tail)
        .ok_or_else(|| AppError::new(StatusCode::NOT_FOUND, "Endpoint OCS inconnu."))?;
    let wants_json = request
        .uri()
        .query()
        .is_some_and(|query| query.split('&').any(|part| part == "format=json"))
        || request
            .headers()
            .get("accept")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains("application/json"));
    let data = if endpoint == "cloud/capabilities" && request.method() == "GET" {
        json!({
          "version": {"major": 32, "minor": 0, "micro": 0, "string": "32.0.0", "edition": "LiteCloud"},
          "capabilities": {
            "core": {"pollinterval": 60, "webdav-root": "remote.php/webdav"},
            "dav": {"chunking": "1.0"},
            "files": {"bigfilechunking": true, "blacklisted_files": [], "undelete": false, "versioning": false, "favorites": false},
            "files_sharing": {
                "api_enabled": true,
                "federation": {"outgoing": false, "incoming": false},
                "public": {"enabled": true, "password": {"enforced": false},
                    "expire_date": {"enabled": true, "enforced": false},
                    "multiple_links": true, "upload": false, "supports_upload_only": false},
                "sharebymail": {"enabled": false},
                "share_types": [3],
                "resharing": false,
                "user": {"enabled": false, "send_mail": false},
                "group_sharing": false
            },
            "theming": {
                "color": "#31594a",
                "name": "LiteCloud",
                "slogan": "Vos fichiers, tout simplement.",
                "url": state.config.public_url
            }
          }
        })
    } else {
        let identity = authenticate(&state, request.headers()).await?;
        if endpoint.starts_with("apps/files_sharing/api/v1/") {
            crate::shares::ocs::handle(&state, identity, request, endpoint).await?
        } else {
            match (request.method().as_str(), endpoint) {
                ("GET", "cloud/user") => {
                    let used = files::usage(&state, &identity.user).await?;
                    json!({
                        "display-name": identity.user.username,
                        "displayname": identity.user.username,
                        "email": "",
                        "enabled": true,
                        "id": identity.user.username,
                        "quota": {
                            "free": identity.user.quota.saturating_sub(used),
                            "quota": identity.user.quota,
                            "relative": (used as f64 / identity.user.quota as f64 * 100.0),
                            "total": identity.user.quota,
                            "used": used
                        }
                    })
                }
                ("DELETE", "core/apppassword") => {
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
                    let hash = identity.app_token.ok_or_else(AppError::unauthorized)?;
                    state
                        .db
                        .call(move |db| {
                            db.execute("DELETE FROM app_tokens WHERE token_hash = ?1", [hash])?;
                            Ok(())
                        })
                        .await?;
                    json!({})
                }
                _ => {
                    return Err(AppError::new(
                        StatusCode::NOT_IMPLEMENTED,
                        "Cette API OCS n'est pas encore prise en charge.",
                    ));
                }
            }
        }
    };
    let statuscode = if path.starts_with("/ocs/v1.php/") {
        100
    } else {
        200
    };
    if wants_json {
        return Ok(Json(json!({"ocs": {
            "data": data,
            "meta": {"message": "OK", "status": "ok", "statuscode": statuscode}
        }}))
        .into_response());
    }
    Ok(xml(
        format!(
            "<?xml version=\"1.0\"?><ocs><meta><status>ok</status><statuscode>{statuscode}</statuscode><message>OK</message></meta><data>{}</data></ocs>",
            xml_value(&data)
        ),
        StatusCode::OK,
    ))
}

fn xml_value(value: &Value) -> String {
    match value {
        Value::Object(values) => values
            .iter()
            .map(|(key, value)| format!("<{key}>{}</{key}>", xml_value(value)))
            .collect(),
        Value::Array(values) => values
            .iter()
            .map(|value| format!("<element>{}</element>", xml_value(value)))
            .collect(),
        Value::String(value) => escape(value),
        Value::Null => String::new(),
        _ => value.to_string(),
    }
}
