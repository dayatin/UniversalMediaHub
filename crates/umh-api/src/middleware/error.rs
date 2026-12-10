//! Standardized JSON error response formatting and mappings (`FR-HOST-001`, `NFR-SEC-001`).

#![forbid(unsafe_code)]

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use umh_core::error::UMHError;
use umh_identity::IdentityError;
use umh_streaming::StreamingError;

/// Canonical JSON envelope for API error responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiErrorResponse {
    /// Error body containing code, message, and status.
    pub error: ApiErrorDetail,
    /// Optional `Retry-After` seconds header for `429 Too Many Requests`.
    #[serde(skip)]
    pub retry_after_secs: Option<u64>,
}

/// Detailed error payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiErrorDetail {
    /// Machine-readable domain error code (e.g. `AUTHENTICATION_REQUIRED`, `NOT_FOUND`).
    pub code: String,
    /// Human-readable sanitized error description.
    pub message: String,
    /// HTTP status code.
    pub status: u16,
}

impl ApiErrorResponse {
    /// Creates a new error response with specified status code, error code, and message.
    pub fn new(status: StatusCode, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            error: ApiErrorDetail {
                code: code.into(),
                message: message.into(),
                status: status.as_u16(),
            },
            retry_after_secs: None,
        }
    }

    /// Creates a 429 Too Many Requests response with `Retry-After` header.
    pub fn too_many_requests(retry_after_secs: u64, message: impl Into<String>) -> Self {
        Self {
            error: ApiErrorDetail {
                code: "RATE_LIMITED".to_string(),
                message: message.into(),
                status: StatusCode::TOO_MANY_REQUESTS.as_u16(),
            },
            retry_after_secs: Some(retry_after_secs.max(1)),
        }
    }

    /// Creates a 404 Not Found response.
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "NOT_FOUND", message)
    }

    /// Creates a 401 Unauthorized response.
    pub fn unauthorized(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, code, message)
    }

    /// Creates a 403 Forbidden response.
    pub fn forbidden(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, code, message)
    }

    /// Creates a 409 Conflict response.
    pub fn conflict(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }

    /// Creates a 400 Bad Request response.
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "BAD_REQUEST", message)
    }

    /// Creates a 500 Internal Server Error response.
    pub fn internal_error(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", message)
    }
}

impl IntoResponse for ApiErrorResponse {
    fn into_response(self) -> Response {
        let status =
            StatusCode::from_u16(self.error.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        if let Some(secs) = self.retry_after_secs {
            (
                status,
                [(axum::http::header::RETRY_AFTER, secs.max(1).to_string())],
                Json(self),
            )
                .into_response()
        } else {
            (status, Json(self)).into_response()
        }
    }
}

/// Helper wrapper enabling `UMHError` to convert directly into an Axum `Response`.
pub struct ApiError(pub UMHError);

impl From<UMHError> for ApiError {
    fn from(err: UMHError) -> Self {
        Self(err)
    }
}

impl From<UMHError> for ApiErrorResponse {
    fn from(err: UMHError) -> Self {
        let status_code = err.http_status_code();
        let code = match &err {
            UMHError::PathTraversalAttempt { .. } => "PATH_TRAVERSAL_REJECTED",
            UMHError::QuotaExceeded { .. } => "STORAGE_QUOTA_EXCEEDED",
            UMHError::HardwareReadOnlyViolation => "READ_ONLY_VIOLATION",
            UMHError::NotFound(_) => "RESOURCE_NOT_FOUND",
            UMHError::Config(_) => "INVALID_CONFIGURATION",
            _ => "STORAGE_ERROR",
        };

        ApiErrorResponse {
            error: ApiErrorDetail {
                code: code.to_string(),
                message: err.sanitized_message(),
                status: status_code,
            },
            retry_after_secs: None,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status_code = self.0.http_status_code();
        let status = StatusCode::from_u16(status_code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

        let code = match &self.0 {
            UMHError::PathTraversalAttempt { .. } => "PATH_TRAVERSAL_REJECTED",
            UMHError::QuotaExceeded { .. } => "STORAGE_QUOTA_EXCEEDED",
            UMHError::HardwareReadOnlyViolation => "READ_ONLY_VIOLATION",
            UMHError::NotFound(_) => "RESOURCE_NOT_FOUND",
            _ => "API_ERROR",
        };

        let response = ApiErrorResponse {
            error: ApiErrorDetail {
                code: code.to_string(),
                message: self.0.sanitized_message(),
                status: status_code,
            },
            retry_after_secs: None,
        };

        (status, Json(response)).into_response()
    }
}

impl From<IdentityError> for ApiErrorResponse {
    fn from(err: IdentityError) -> Self {
        match err {
            IdentityError::InvalidCredentials => Self::new(
                StatusCode::UNAUTHORIZED,
                "INVALID_CREDENTIALS",
                "Invalid username or password",
            ),
            IdentityError::AccountSuspended => Self::new(
                StatusCode::FORBIDDEN,
                "ACCOUNT_SUSPENDED",
                "Account is suspended",
            ),
            IdentityError::AccountNotFound(_) => Self::new(
                StatusCode::NOT_FOUND,
                "ACCOUNT_NOT_FOUND",
                "Account not found",
            ),
            IdentityError::ProfileNotFound(_) => Self::new(
                StatusCode::NOT_FOUND,
                "PROFILE_NOT_FOUND",
                "Profile not found",
            ),
            IdentityError::InvalidPin => Self::new(
                StatusCode::UNAUTHORIZED,
                "INVALID_PIN",
                "Invalid profile lock PIN",
            ),
            IdentityError::InvalidPinFormat => Self::new(
                StatusCode::BAD_REQUEST,
                "INVALID_PIN_FORMAT",
                "Profile PIN must be 4 to 8 digits",
            ),
            IdentityError::InvalidToken(msg) => Self::new(
                StatusCode::UNAUTHORIZED,
                "INVALID_TOKEN",
                format!("Invalid access token: {msg}"),
            ),
            IdentityError::TokenExpired => Self::new(
                StatusCode::UNAUTHORIZED,
                "TOKEN_EXPIRED",
                "Access token has expired",
            ),
            IdentityError::TokenRevoked => Self::new(
                StatusCode::UNAUTHORIZED,
                "TOKEN_REVOKED",
                "Access token has been revoked",
            ),
            IdentityError::InvalidRefreshToken => Self::new(
                StatusCode::UNAUTHORIZED,
                "INVALID_REFRESH_TOKEN",
                "Invalid or expired refresh token",
            ),
            IdentityError::RefreshTokenReused => Self::new(
                StatusCode::UNAUTHORIZED,
                "REFRESH_TOKEN_REUSED",
                "Refresh token reuse detected; session terminated",
            ),
            IdentityError::DeviceMismatch => Self::new(
                StatusCode::UNAUTHORIZED,
                "DEVICE_MISMATCH",
                "Device ID binding mismatch",
            ),
            IdentityError::BootstrapAlreadyCompleted => Self::new(
                StatusCode::CONFLICT,
                "BOOTSTRAP_ALREADY_COMPLETED",
                "First-run bootstrap has already been completed",
            ),
            IdentityError::InvalidBootstrapToken => Self::new(
                StatusCode::UNAUTHORIZED,
                "INVALID_BOOTSTRAP_TOKEN",
                "Invalid bootstrap setup token",
            ),
            IdentityError::BootstrapNotLocalhost => Self::new(
                StatusCode::FORBIDDEN,
                "BOOTSTRAP_NOT_LOCALHOST",
                "Bootstrap setup must originate from localhost",
            ),
            IdentityError::PasswordTooWeak(msg) => {
                Self::new(StatusCode::BAD_REQUEST, "PASSWORD_TOO_WEAK", msg)
            }
            IdentityError::Argon2Error(_) | IdentityError::CryptoError(_) => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "CRYPTO_ERROR",
                "Internal cryptographic operation error",
            ),
            IdentityError::Unauthorized => Self::new(
                StatusCode::UNAUTHORIZED,
                "AUTHENTICATION_REQUIRED",
                "Authentication required",
            ),
            IdentityError::Forbidden => Self::new(
                StatusCode::FORBIDDEN,
                "FORBIDDEN",
                "Insufficient permissions",
            ),
            IdentityError::CannotModifyLastSuperAdmin => Self::new(
                StatusCode::CONFLICT,
                "CANNOT_MODIFY_LAST_SUPER_ADMIN",
                "Cannot suspend, demote, or delete the last active SuperAdmin account",
            ),
        }
    }
}

impl From<StreamingError> for ApiErrorResponse {
    fn from(err: StreamingError) -> Self {
        match err {
            StreamingError::SessionNotFound(msg) => {
                Self::new(StatusCode::NOT_FOUND, "SESSION_NOT_FOUND", msg)
            }
            StreamingError::MaxTranscodeLimitReached { current, max } => Self::new(
                StatusCode::TOO_MANY_REQUESTS,
                "MAX_TRANSCODE_LIMIT_REACHED",
                format!("Maximum concurrent transcodes exceeded: {current}/{max}"),
            ),
            StreamingError::SessionAlreadyExists(msg) => {
                Self::new(StatusCode::CONFLICT, "SESSION_ALREADY_EXISTS", msg)
            }
            StreamingError::SessionTerminated(msg) => {
                Self::new(StatusCode::GONE, "SESSION_TERMINATED", msg)
            }
            StreamingError::Cpu4kTranscodeProhibited { version_id, reason } => Self::new(
                StatusCode::FORBIDDEN,
                "CPU_4K_TRANSCODE_PROHIBITED",
                format!("4K CPU transcoding prohibited for '{version_id}': {reason}"),
            ),
            StreamingError::PlaybackProhibited { reason } => {
                Self::new(StatusCode::FORBIDDEN, "PLAYBACK_PROHIBITED", reason)
            }
            StreamingError::ScratchQuotaExceeded {
                current_bytes,
                max_bytes,
            } => Self::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "SCRATCH_QUOTA_EXCEEDED",
                format!(
                    "Transcode scratch quota exceeded (used: {current_bytes}, max: {max_bytes})"
                ),
            ),
            StreamingError::IncompatibleFormat { reason } => Self::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "INCOMPATIBLE_FORMAT",
                reason,
            ),
            StreamingError::AbrTierNotFound(idx) => Self::new(
                StatusCode::NOT_FOUND,
                "ABR_TIER_NOT_FOUND",
                format!("ABR tier index {idx} not found"),
            ),
            StreamingError::InvalidArgument(msg) => {
                Self::new(StatusCode::BAD_REQUEST, "INVALID_ARGUMENT", msg)
            }
            StreamingError::HlsPlaylistError(msg) => {
                Self::new(StatusCode::INTERNAL_SERVER_ERROR, "HLS_PLAYLIST_ERROR", msg)
            }
            other => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "STREAMING_ERROR",
                other.to_string(),
            ),
        }
    }
}
