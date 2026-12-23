use serde::Serialize;
use thiserror::Error;

/// Unified application error mapped cleanly to HTTP status codes and canonical JSON envelopes.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    BadRequest(String),

    #[error("{0}")]
    Unauthorized(String),

    #[error("{0}")]
    Forbidden(String),

    #[error("{0}")]
    ForbiddenHost(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    PayloadTooLarge(String),

    #[error("Requested range is not satisfiable (total length: {total})")]
    RangeNotSatisfiable { total: u64 },

    #[error("{0}")]
    RateLimited(String),

    #[error("{0}")]
    UpstreamError(String),

    #[error("{0}")]
    StreamUnavailable(String),

    #[error("{0}")]
    Internal(String),
}

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub code: &'static str,
    pub message: String,
    pub retryable: bool,
}

#[derive(Debug, Serialize)]
pub struct ErrorEnvelope {
    pub error: ErrorBody,
}

impl AppError {
    pub fn status_code(&self) -> u16 {
        match self {
            AppError::BadRequest(_) => 400,
            AppError::Unauthorized(_) => 401,
            AppError::Forbidden(_) => 403,
            AppError::ForbiddenHost(_) => 403,
            AppError::NotFound(_) => 404,
            AppError::PayloadTooLarge(_) => 413,
            AppError::RangeNotSatisfiable { .. } => 416,
            AppError::RateLimited(_) => 429,
            AppError::UpstreamError(_) => 502,
            AppError::StreamUnavailable(_) => 503,
            AppError::Internal(_) => 500,
        }
    }

    pub fn error_code(&self) -> &'static str {
        match self {
            AppError::BadRequest(_) => "BAD_REQUEST",
            AppError::Unauthorized(_) => "UNAUTHORIZED",
            AppError::Forbidden(_) => "FORBIDDEN",
            AppError::ForbiddenHost(_) => "FORBIDDEN_HOST",
            AppError::NotFound(_) => "NOT_FOUND",
            AppError::PayloadTooLarge(_) => "PAYLOAD_TOO_LARGE",
            AppError::RangeNotSatisfiable { .. } => "RANGE_NOT_SATISFIABLE",
            AppError::RateLimited(_) => "RATE_LIMITED",
            AppError::UpstreamError(_) => "UPSTREAM_ERROR",
            AppError::StreamUnavailable(_) => "STREAM_UNAVAILABLE",
            AppError::Internal(_) => "INTERNAL_ERROR",
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(
            self,
            AppError::RateLimited(_) | AppError::UpstreamError(_) | AppError::StreamUnavailable(_)
        )
    }

    pub fn to_envelope(&self) -> ErrorEnvelope {
        ErrorEnvelope {
            error: ErrorBody {
                code: self.error_code(),
                message: self.to_string(),
                retryable: self.retryable(),
            },
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        match err {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound("Resource not found".into()),
            other => AppError::Internal(format!("Database error: {other}")),
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        if err.kind() == std::io::ErrorKind::NotFound {
            AppError::NotFound("File not found".into())
        } else {
            AppError::Internal(format!("I/O error: {err}"))
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::BadRequest(format!("Invalid JSON payload: {err}"))
    }
}

impl From<reqwest::Error> for AppError {
    fn from(err: reqwest::Error) -> Self {
        AppError::UpstreamError(format!("Upstream HTTP request failed: {err}"))
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
