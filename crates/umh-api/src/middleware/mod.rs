//! API server middlewares and error handlers (`FR-HOST-001`, `NFR-SEC-001`).

#![forbid(unsafe_code)]

pub mod auth;
pub mod error;

pub use auth::{AuthenticatedSession, RequireAdmin, RequireSuperAdmin};
pub use error::{ApiError, ApiErrorDetail, ApiErrorResponse};
