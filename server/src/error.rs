use crate::language::{Language, localized};
use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug)]
pub struct AppError {
    pub status: StatusCode,
    pub message: &'static str,
    retry_after_seconds: Option<u64>,
}

impl AppError {
    pub fn new(status: StatusCode, message: &'static str) -> Self {
        Self {
            status,
            message,
            retry_after_seconds: None,
        }
    }

    pub fn retry_after(mut self, seconds: u64) -> Self {
        self.retry_after_seconds = Some(seconds);
        self
    }

    pub fn bad_request(message: &'static str) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn unauthorized() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "Authentification requise ou accès invalide.",
        )
    }

    pub fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "L'opération a échoué sur le serveur.",
        )
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(localized(self.message))
    }
}

impl std::error::Error for AppError {}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct ErrorBody {
            error: &'static str,
        }
        let mut response = (
            self.status,
            Json(ErrorBody {
                error: localized(self.message),
            }),
        )
            .into_response();
        response
            .headers_mut()
            .insert(header::CONTENT_LANGUAGE, Language::current().header());
        response
            .headers_mut()
            .append(header::VARY, HeaderValue::from_static("Accept-Language"));
        if matches!(
            self.status,
            StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE
        ) {
            let seconds = self.retry_after_seconds.unwrap_or(2);
            response.headers_mut().insert(
                "retry-after",
                seconds.to_string().parse().expect("numeric header"),
            );
        }
        response
    }
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        use std::io::ErrorKind;
        match error.kind() {
            ErrorKind::NotFound => {
                Self::new(StatusCode::NOT_FOUND, "Fichier ou dossier introuvable.")
            }
            ErrorKind::AlreadyExists => Self::new(StatusCode::CONFLICT, "Ce nom existe déjà."),
            ErrorKind::PermissionDenied => {
                Self::new(StatusCode::FORBIDDEN, "Accès au stockage refusé.")
            }
            _ => {
                tracing::error!(kind = ?error.kind(), "storage operation failed");
                Self::internal()
            }
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        tracing::error!(code = ?error.sqlite_error_code(), "database operation failed");
        Self::internal()
    }
}

impl From<tokio::task::JoinError> for AppError {
    fn from(_: tokio::task::JoinError) -> Self {
        Self::internal()
    }
}
