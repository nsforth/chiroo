use std::fmt::Display;

use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;
use tracing::{error, warn};

use crate::infra::errors::InfraError;
use crate::operation_result::OperationResult;

#[derive(Debug)]
pub enum AppError {
    InternalServerError,
    DatabaseError(String),
    NotFound(String),
    BodyParsingError(String),
    Unauthorized,
    Forbidden,
    OidcError(String),
    QdrantError(String),
    EmbeddingError(String),
    RerankError(String),
    BadRequest(String),
    Conflict,
    Infra(InfraError),
}

impl Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::InternalServerError => write!(f, "Internal server error"),
            AppError::DatabaseError(e) => write!(f, "Database error: {}", e),
            AppError::NotFound(e) => write!(f, "Not found: {}", e),
            AppError::BodyParsingError(e) => write!(f, "Body parsing error: {}", e),
            AppError::Unauthorized => write!(f, "Unauthorized"),
            AppError::Forbidden => write!(f, "Forbidden"),
            AppError::OidcError(e) => write!(f, "OIDC Error: {}", e),
            AppError::QdrantError(e) => write!(f, "Qdrant error: {}", e),
            AppError::EmbeddingError(e) => write!(f, "Embedding error: {}", e),
            AppError::RerankError(e) => write!(f, "Rerank error: {}", e),
            AppError::BadRequest(e) => write!(f, "Bad request: {}", e),
            AppError::Conflict => write!(f, "Conflict"),
            AppError::Infra(e) => Display::fmt(e, f),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        // Central error log: every AppError reaching the wire is logged with its full
        // detail here, regardless of whether the caller logged it on the way.
        let status = match &self {
            Self::InternalServerError
            | Self::DatabaseError(_)
            | Self::OidcError(_)
            | Self::QdrantError(_)
            | Self::EmbeddingError(_)
            | Self::RerankError(_)
            | Self::Infra(InfraError::InternalServerError(_)) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::NotFound(_) | Self::Infra(InfraError::NotFound(_)) => StatusCode::NOT_FOUND,
            Self::BodyParsingError(_) | Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::Conflict | Self::Infra(InfraError::Conflict(_)) => StatusCode::CONFLICT,
        };
        if status.is_server_error() {
            error!(error = self.to_string(), status = "failed");
        } else {
            warn!(error = self.to_string(), status = "failed");
        }

        let (status, err_msg) = match self {
            Self::InternalServerError => (
                StatusCode::INTERNAL_SERVER_ERROR,
                String::from("Internal Server Error"),
            ),
            Self::DatabaseError(e) => (StatusCode::INTERNAL_SERVER_ERROR, String::from(e)),
            Self::NotFound(message) => (StatusCode::NOT_FOUND, message),
            Self::BodyParsingError(message) => (
                StatusCode::BAD_REQUEST,
                format!("Bad request error: {message}"),
            ),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, String::from("Unauthorized")),
            Self::Forbidden => (StatusCode::FORBIDDEN, String::from("Forbidden")),
            Self::OidcError(message) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("OIDC error: {message}"),
            ),
            Self::QdrantError(message) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Qdrant error: {message}"),
            ),
            Self::EmbeddingError(message) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Embedding error: {message}"),
            ),
            Self::RerankError(message) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Rerank error: {message}"),
            ),
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, message),
            Self::Conflict => (StatusCode::CONFLICT, String::from("Conflict")),
            // The client gets a generic message; the detail is already logged above.
            Self::Infra(InfraError::NotFound(_)) => {
                (StatusCode::NOT_FOUND, String::from("Not found"))
            },
            Self::Infra(InfraError::Conflict(_)) => {
                (StatusCode::CONFLICT, String::from("Conflict"))
            },
            Self::Infra(InfraError::InternalServerError(_)) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                String::from("Internal Server Error"),
            ),
        };
        (status, Json(json!({ "message": err_msg }))).into_response()
    }
}

impl From<url::ParseError> for AppError {
    fn from(e: url::ParseError) -> Self {
        Self::OidcError(e.to_string())
    }
}

impl From<openidconnect::ConfigurationError> for AppError {
    fn from(e: openidconnect::ConfigurationError) -> Self {
        Self::OidcError(e.to_string())
    }
}

impl From<openidconnect::DiscoveryError<openidconnect::reqwest::Error>> for AppError {
    fn from(e: openidconnect::DiscoveryError<openidconnect::reqwest::Error>) -> Self {
        Self::OidcError(format!("{e:?}"))
    }
}

impl From<jsonwebtoken::errors::Error> for AppError {
    fn from(e: jsonwebtoken::errors::Error) -> Self {
        Self::OidcError(e.to_string())
    }
}

impl From<InfraError> for AppError {
    fn from(e: InfraError) -> Self {
        Self::Infra(e)
    }
}

impl OperationResult for AppError {
    fn is_success(&self) -> bool {
        false
    }
}

impl<T> OperationResult for Result<T, AppError> {
    fn is_success(&self) -> bool {
        self.is_ok()
    }
}
