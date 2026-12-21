//! `umh-security`: RBAC, signed capability tokens with `aud`/`exp`/`jti` replay protection,
//! Ed25519 key rotation, and offline revocation propagation for Universal Media Hub.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Mesh capability/session token verifier, key rotation ring, replay cache, and offline revocation ledger.
pub mod mesh_tokens;

pub use mesh_tokens::{
    KeyRotationRing, MeshTokenVerifier, OfflineRevocationLedger, ReplayProtectionCache,
    RetiredPublicKey, SecurityTokenError, SignedMeshToken, SignedRevocationEntry, TokenClaims,
};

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
