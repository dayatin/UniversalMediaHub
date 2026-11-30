//! Authentication and role authorization middleware extractors (`FR-IAM-008`, `FR-IAM-009`, `NFR-SEC-003`).

use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use umh_identity::{AccountRole, SessionClaims};

use crate::{middleware::error::ApiErrorResponse, state::AppState};

/// Authenticated user session extracted from a verified Bearer access token.
#[derive(Debug, Clone)]
pub struct AuthenticatedSession {
    /// Cryptographically verified claims from the access token.
    pub claims: SessionClaims,
}

impl AuthenticatedSession {
    /// Unique session ID.
    pub fn session_id(&self) -> &str {
        &self.claims.session_id
    }

    /// Authenticated account ID.
    pub fn account_id(&self) -> &str {
        &self.claims.account_id
    }

    /// Active profile ID if selected.
    pub fn profile_id(&self) -> Option<&str> {
        self.claims.profile_id.as_deref()
    }

    /// Device ID bound to the session.
    pub fn device_id(&self) -> &str {
        &self.claims.device_id
    }

    /// Global RBAC role granted in this session.
    pub fn role(&self) -> AccountRole {
        self.claims.role
    }

    /// Whether this session holds administrative rights.
    pub fn is_admin(&self) -> bool {
        self.claims.role.is_admin()
    }

    /// Whether this session holds SuperAdmin privileges.
    pub fn can_manage_hub(&self) -> bool {
        self.claims.role.can_manage_hub()
    }

    /// Enforces a minimum role requirement, returning 403 Forbidden if not met.
    pub fn require_role(&self, min_role: AccountRole) -> Result<(), ApiErrorResponse> {
        if self.claims.role >= min_role {
            Ok(())
        } else {
            Err(ApiErrorResponse::forbidden(
                "INSUFFICIENT_PERMISSIONS",
                format!("Operation requires at least {min_role} role"),
            ))
        }
    }
}

impl FromRequestParts<AppState> for AuthenticatedSession {
    type Rejection = ApiErrorResponse;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .ok_or_else(|| {
                ApiErrorResponse::unauthorized(
                    "AUTHENTICATION_REQUIRED",
                    "Missing Authorization header",
                )
            })?
            .to_str()
            .map_err(|_| {
                ApiErrorResponse::unauthorized(
                    "INVALID_TOKEN",
                    "Invalid characters in Authorization header",
                )
            })?;

        let token = if let Some(stripped) = auth_header.strip_prefix("Bearer ") {
            stripped.trim()
        } else {
            return Err(ApiErrorResponse::unauthorized(
                "INVALID_TOKEN",
                "Malformed Authorization header; expected 'Bearer <token>'",
            ));
        };

        let claims = state
            .session_token_manager
            .verify_access_token(token)
            .map_err(ApiErrorResponse::from)?;

        Ok(AuthenticatedSession { claims })
    }
}

/// Optional session extractor: extracts `AuthenticatedSession` if a valid Bearer token is provided, or `None`.
#[derive(Debug, Clone)]
pub struct OptionalSession(pub Option<AuthenticatedSession>);

impl FromRequestParts<AppState> for OptionalSession {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = match parts.headers.get(header::AUTHORIZATION) {
            Some(h) => h,
            None => return Ok(OptionalSession(None)),
        };

        let header_str = match auth_header.to_str() {
            Ok(s) => s,
            Err(_) => return Ok(OptionalSession(None)),
        };

        let token = match header_str.strip_prefix("Bearer ") {
            Some(t) => t.trim(),
            None => return Ok(OptionalSession(None)),
        };

        match state.session_token_manager.verify_access_token(token) {
            Ok(claims) => Ok(OptionalSession(Some(AuthenticatedSession { claims }))),
            Err(_) => Ok(OptionalSession(None)),
        }
    }
}

/// Extractor that requires SuperAdmin role privileges (`FR-IAM-008`).
#[derive(Debug, Clone)]
pub struct RequireSuperAdmin(pub AuthenticatedSession);

impl FromRequestParts<AppState> for RequireSuperAdmin {
    type Rejection = ApiErrorResponse;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let session = AuthenticatedSession::from_request_parts(parts, state).await?;
        if !session.can_manage_hub() {
            return Err(ApiErrorResponse::forbidden(
                "INSUFFICIENT_PERMISSIONS",
                "SuperAdmin privileges required",
            ));
        }
        Ok(RequireSuperAdmin(session))
    }
}

/// Extractor that requires at least HostAdmin role privileges (`FR-IAM-008`).
#[derive(Debug, Clone)]
pub struct RequireAdmin(pub AuthenticatedSession);

impl FromRequestParts<AppState> for RequireAdmin {
    type Rejection = ApiErrorResponse;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let session = AuthenticatedSession::from_request_parts(parts, state).await?;
        if !session.is_admin() {
            return Err(ApiErrorResponse::forbidden(
                "INSUFFICIENT_PERMISSIONS",
                "Admin privileges required",
            ));
        }
        Ok(RequireAdmin(session))
    }
}
