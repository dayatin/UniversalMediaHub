//! `umh-crypto`: Cryptographic primitives for Universal Media Hub.
//!
//! Provides long-term device identity keypairs (`Ed25519` and `X25519`), BLAKE3 hashing,
//! human-verifiable visual fingerprinting, and secure keystore storage abstractions.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-IAM-004`, `FR-IAM-005`, `NFR-SEC-002`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod audit;
pub mod fingerprint;
pub mod hash;
pub mod identity;
pub mod keystore;
pub mod pairing;

// Clean re-exports of primary types and functions
pub use audit::{
    compute_entry_hash, compute_genesis_hash, verify_audit_chain, AuditActor, AuditChainBuilder,
    AuditChainVerificationResult, AuditClientContext, AuditEventType, AuditOutcome, AuditRecord,
    AUDIT_GENESIS_DOMAIN_PREFIX, AUDIT_RECORD_CANONICAL_PREFIX,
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
