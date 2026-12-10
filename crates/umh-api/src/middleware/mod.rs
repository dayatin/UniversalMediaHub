//! API server middlewares and error handlers (`FR-HOST-001`, `NFR-SEC-001`).

#![forbid(unsafe_code)]

pub mod acl;
pub mod auth;
pub mod error;
pub mod rate_limit;

pub use acl::{
    can_read_file_path, can_read_media_id, can_read_root, filter_movie_for_user,
    filter_series_for_user, require_root_read, require_root_write, AclPermission, AclPrincipalType,
    RootAclGrant, RootAclStore,
};
pub use auth::{AuthenticatedSession, RequireAdmin, RequireSuperAdmin};
pub use error::{ApiError, ApiErrorDetail, ApiErrorResponse};
pub use rate_limit::{
    rate_limited_response, record_rate_limit_audit, ClientIp, SlidingWindowRateLimiter,
};
