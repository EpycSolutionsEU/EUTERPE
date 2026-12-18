//! API error type and its HTTP representation.
//!
//! Every failure the client can observe is expressed as a stable machine code
//! (`code`) plus a human readable message, so the desktop and mobile clients can
//! react to a specific condition (for example `email_not_verified`) instead of
//! parsing prose.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

/// Errors produced by the backend.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// The request body or query was malformed.
    #[error("invalid request: {0}")]
    BadRequest(String),
    /// Authentication is required or the presented token is invalid/expired.
    #[error("unauthorised")]
    Unauthorized,
    /// The authenticated user may not perform the action (e.g. missing entitlement).
    #[error("forbidden: {0}")]
    Forbidden(String),
    /// The referenced resource does not exist.
    #[error("not found: {0}")]
    NotFound(String),
    /// The request conflicts with existing state (duplicate email, revision clash).
    #[error("conflict: {0}")]
    Conflict(String),
    /// The client sent too many requests in the allowed window.
    #[error("rate limited: {0}")]
    RateLimited(String),
    /// An external dependency (payment provider, mail transport) is not configured.
    #[error("not configured: {0}")]
    NotConfigured(String),
    /// A dependency failed at runtime.
    #[error("upstream error: {0}")]
    Upstream(String),
    /// Unexpected internal failure.
    #[error("internal error: {0}")]
    Internal(String),
}

impl ApiError {
    /// Stable machine-readable code returned to clients.
    pub fn code(&self) -> &'static str {
        match self {
            ApiError::BadRequest(_) => "bad_request",
            ApiError::Unauthorized => "unauthorized",
            ApiError::Forbidden(_) => "forbidden",
            ApiError::NotFound(_) => "not_found",
            ApiError::Conflict(_) => "conflict",
            ApiError::RateLimited(_) => "rate_limited",
            ApiError::NotConfigured(_) => "not_configured",
            ApiError::Upstream(_) => "upstream_error",
            ApiError::Internal(_) => "internal_error",
        }
    }

    /// HTTP status code for the error.
    pub fn status(&self) -> StatusCode {
        match self {
            ApiError::BadRequest(_) => StatusCode::BAD_REQUEST,
            ApiError::Unauthorized => StatusCode::UNAUTHORIZED,
            ApiError::Forbidden(_) => StatusCode::FORBIDDEN,
            ApiError::NotFound(_) => StatusCode::NOT_FOUND,
            ApiError::Conflict(_) => StatusCode::CONFLICT,
            ApiError::RateLimited(_) => StatusCode::TOO_MANY_REQUESTS,
            // 503 tells the client the feature exists but the deployment has not
            // enabled it yet, which is exactly what an unconfigured provider is.
            ApiError::NotConfigured(_) => StatusCode::SERVICE_UNAVAILABLE,
            ApiError::Upstream(_) => StatusCode::BAD_GATEWAY,
            ApiError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

/// JSON body returned for every failed request.
#[derive(Debug, Serialize)]
pub struct ErrorBody {
    /// Stable machine code.
    pub code: String,
    /// Human readable message.
    pub message: String,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        let body = ErrorBody {
            code: self.code().to_string(),
            message: self.to_string(),
        };
        if status.is_server_error() {
            tracing::error!("request failed: {self}");
        }
        (status, Json(body)).into_response()
    }
}

/// Convenience alias used throughout the routes.
pub type ApiResult<T> = Result<T, ApiError>;

impl From<rusqlite::Error> for ApiError {
    fn from(err: rusqlite::Error) -> Self {
        ApiError::Internal(format!("database: {err}"))
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(err: serde_json::Error) -> Self {
        ApiError::Internal(format!("json: {err}"))
    }
}
