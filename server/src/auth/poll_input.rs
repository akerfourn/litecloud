use axum::http::{HeaderMap, StatusCode};
use zeroize::Zeroizing;

use crate::error::{AppError, Result};

pub(super) fn token(
    query: Option<&str>,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Zeroizing<String>> {
    let query_token = parameter(query.unwrap_or_default().as_bytes())?;
    let body_token = if body.is_empty() {
        None
    } else {
        let content_type = headers
            .get("content-type")
            .and_then(|header| header.to_str().ok())
            .and_then(|value| value.split(';').next())
            .unwrap_or_default()
            .trim();
        if !content_type.eq_ignore_ascii_case("application/x-www-form-urlencoded") {
            return Err(AppError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Le corps doit être un formulaire URL-encodé.",
            ));
        }
        parameter(body)?
    };
    match (query_token, body_token) {
        (Some(query), Some(body)) => {
            if *query != *body {
                return Err(invalid_token());
            }
            Ok(query)
        }
        (Some(token), None) | (None, Some(token)) => Ok(token),
        (None, None) => Err(invalid_token()),
    }
}

fn parameter(input: &[u8]) -> Result<Option<Zeroizing<String>>> {
    let mut token = None;
    for (name, value) in url::form_urlencoded::parse(input) {
        if name != "token" {
            continue;
        }
        if token.is_some() || value.is_empty() {
            return Err(invalid_token());
        }
        token = Some(Zeroizing::new(value.into_owned()));
    }
    Ok(token)
}

fn invalid_token() -> AppError {
    AppError::bad_request("Paramètre de connexion absent ou ambigu.")
}
