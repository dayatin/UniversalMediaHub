//! `umh-crypto`: Cryptographic primitives for Universal Media Hub.
//!
//! Provides long-term device identity keypairs (`Ed25519` and `X25519`), BLAKE3 hashing,
//! human-verifiable visual fingerprinting, and secure keystore storage abstractions.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-IAM-004`, `FR-IAM-005`, `NFR-SEC-002`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod audit;
pub mod backup;
pub mod cloud_secrets;
pub mod fingerprint;
pub mod hash;
pub mod identity;
pub mod keystore;
pub mod pairing;
pub mod r2_backup;
pub mod tunnel;

// Clean re-exports of primary types and functions
pub use audit::{
    compute_entry_hash, compute_genesis_hash, verify_audit_chain, AuditActor, AuditChainBuilder,
    AuditChainVerificationResult, AuditClientContext, AuditEventType, AuditOutcome, AuditRecord,
    AUDIT_GENESIS_DOMAIN_PREFIX, AUDIT_RECORD_CANONICAL_PREFIX,
};
pub use backup::{
    decrypt_backup_bundle, encrypt_backup_bundle, is_encrypted_backup_archive, BackupKdfParams,
    DEFAULT_ARGON2_M_COST_KIB, DEFAULT_ARGON2_P_COST, DEFAULT_ARGON2_T_COST,
    ENCRYPTED_BACKUP_HEADER_LEN, ENCRYPTED_BACKUP_MAGIC, ENCRYPTED_BACKUP_VERSION,
};
pub use cloud_secrets::{
    decrypt_cloud_credentials, derive_cloud_secrets_key, encrypt_cloud_credentials,
    CloudProviderKind, CloudRootCredentials, CLOUD_SECRET_ENVELOPE_PREFIX,
    CLOUD_SECRET_KEY_CONTEXT,
};
pub use fingerprint::{compute_device_id, compute_visual_fingerprint, verify_visual_fingerprint};
pub use hash::{derive_key, hash, hash_hex, keyed_hash};
pub use identity::{DeviceIdentityKeypair, DevicePublicIdentity};
pub use keystore::{DeviceKeystore, EncryptedFileKeystore, MemoryKeystore, KEYSTORE_MAGIC_V1};
pub use pairing::{
    DeviceRole, EnrollmentTicket, PairingApproval, PairingChallenge, PairingChallengeInfo,
    PairingRequest, PairingSessionManager, PairingState, MAX_PAIRING_FAILED_ATTEMPTS,
    PAIRING_CHALLENGE_TTL_SECS,
};
pub use r2_backup::{
    parse_list_objects_v2_backups, R2BackupClient, R2BackupConfig, R2BackupObject,
    R2BackupPushReport, DEFAULT_R2_BACKUP_MAX_TOTAL_BYTES, DEFAULT_R2_BACKUP_PREFIX,
    DEFAULT_R2_BACKUP_RETENTION, MAX_R2_FREE_TIER_BYTES,
};
pub use tunnel::{EncryptedTunnelStream, TunnelPeerIdentity};
