//! `umh-security`: RBAC evaluation and signed URL generation for Universal Media Hub.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// User and client role definitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Full system administrator.
    SuperAdmin,
    /// Delegated administrator.
    Admin,
    /// Standard household member.
    StandardUser,
    /// Read-only family guest.
    Guest,
    /// Enrolled storage node host.
    StorageNodeHost,
}
