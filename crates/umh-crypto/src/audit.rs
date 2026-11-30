//! Tamper-evident cryptographic audit logger using BLAKE3 hash chaining.
//!
//! Provides mathematically verifiable append-only security logs, detecting any
//! row modification, deletion, reordering, or truncation in persistent storage.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-IAM-010`, `FR-ADM-001`, `NFR-SEC-002`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use umh_core::error::UMHError;

/// Canonical domain prefix used when computing the Genesis Hash for an audit chain.
pub const AUDIT_GENESIS_DOMAIN_PREFIX: &str = "UMH-AUDIT-GENESIS-V1:";

/// Canonical prefix used when serializing audit event fields into binary hash inputs.
pub const AUDIT_RECORD_CANONICAL_PREFIX: &str = "UMH:AUDIT:v1:";

/// The actor initiating an audited event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuditActor {
    /// Internal automated system daemon or scheduled task.
    System,
    /// Authenticated user account, optionally bound to a specific household profile.
    Account {
        /// Unique account ID.
        account_id: String,
        /// Optional profile ID (e.g. kid profile or secondary viewer).
        profile_id: Option<String>,
    },
    /// Enrolled device operating in autonomous background mode.
    Device {
        /// Device identifier.
        device_id: String,
    },
    /// Unauthenticated or anonymous client (e.g. initial pairing attempt).
    Anonymous,
}

/// Mandatory audited security and storage event classifications (`FR-IAM-010`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AuditEventType {
    // -------------------------------------------------------------------------
    // 1. Authentication & Pairing Events (AUTH_*, DEVICE_*)
    // -------------------------------------------------------------------------
    /// Successful user authentication.
    AuthLoginSuccess,
    /// Failed user authentication attempt.
    AuthLoginFailure,
    /// User session termination.
    AuthLogout,
    /// Multi-factor authentication verification prompt.
    AuthMfaChallenge,
    /// Single-use account recovery code redeemed.
    AuthRecoveryCodeUsed,
    /// Excessive failed attempts rate-limit lockout.
    AuthRateLimited,
    /// Unpaired device requested QR / short-code pairing.
    DevicePairingInitiated,
    /// Pairing challenge confirmed and enrolled.
    DevicePairingConfirmed,
    /// Device pairing explicitly rejected.
    DevicePairingRejected,
    /// Device enrollment revoked or suspended.
    DeviceRevoked,

    // -------------------------------------------------------------------------
    // 2. RBAC & Identity Administration Events (RBAC_*)
    // -------------------------------------------------------------------------
    /// New user account created.
    UserCreated,
    /// User account deleted.
    UserDeleted,
    /// User role or permission level modified.
    UserRoleModified,
    /// Profile PIN created, changed, or removed.
    ProfilePinChanged,
    /// SuperAdmin offline password reset executed via CLI.
    AdminPasswordReset,

    // -------------------------------------------------------------------------
    // 3. Storage Root Lifecycle Events (STORAGE_*)
    // -------------------------------------------------------------------------
    /// New physical or virtual storage root enrolled.
    StorageRootEnrolled,
    /// Storage root settings or access mode modified (e.g. Read-Only toggle).
    StorageRootModified,
    /// Storage root detached or unmounted.
    StorageRootUnmounted,
    /// Storage root enrollment permanently revoked.
    StorageRootRevoked,

    // -------------------------------------------------------------------------
    // 4. File Mutations & Versioning Events (FILE_MUTATION_*)
    // -------------------------------------------------------------------------
    /// File uploaded or created on managed storage root.
    FileCreated,
    /// File overwritten or modified.
    FileModified,
    /// File deleted or moved to trash.
    FileDeleted,
    /// Previous file version restored from `.umh-versions`.
    FileVersionRestored,

    // -------------------------------------------------------------------------
    // 5. Sharing & Capabilities Events (SHARE_*)
    // -------------------------------------------------------------------------
    /// Internal or external expiring share link created.
    ShareTokenCreated,
    /// Share token accessed by client.
    ShareTokenAccessed,
    /// Share token manually revoked or expired.
    ShareTokenRevoked,
}

/// Execution outcome of the audited action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuditOutcome {
    /// Action completed successfully.
    Success,
    /// Action denied by RBAC, hardware lock, or rating filter.
    Denied {
        /// Reason for denial.
        reason: String,
    },
    /// Action failed due to an error, timeout, or exception.
    Failed {
        /// Diagnostic error description.
        error: String,
    },
}

/// Network and device context associated with the incoming event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditClientContext {
    /// Client IP address or hostname.
    pub client_ip: String,
    /// Human-verifiable visual fingerprint if client is enrolled.
    pub device_fingerprint: Option<String>,
    /// Connection tier ("DirectLAN", "DirectRemote", "EncryptedOverlay", "BlindRelay").
    pub connection_tier: String,
}

/// An immutable, cryptographically hash-chained audit record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    /// Monotonically increasing 0-based sequence number within the chain.
    pub sequence_number: u64,
    /// UTC timestamp in milliseconds since UNIX epoch.
    pub timestamp_utc_ms: u64,
    /// Entity that initiated the event.
    pub actor: AuditActor,
    /// Event classification.
    pub event_type: AuditEventType,
    /// Target resource URN (e.g. `"urn:umh:root:storage-1"`, `"urn:umh:user:alex"`).
    pub resource_urn: String,
    /// Network and client connection details.
    pub client_context: AuditClientContext,
    /// Result outcome of the event.
    pub outcome: AuditOutcome,
    /// Additional JSON metadata details.
    pub details_json: String,
    /// Previous record's entry hash ($H_{n-1}$), or Genesis Hash for record 0.
    pub prev_chain_hash: [u8; 32],
    /// Cryptographic entry hash ($H_n = \text{BLAKE3}(H_{n-1} \mathbin{\Vert} \text{canonical\_bytes})$).
    pub entry_hash: [u8; 32],
}

impl AuditRecord {
    /// Returns the lowercase hex-encoded representation of the previous chain hash.
    #[must_use]
    pub fn prev_chain_hash_hex(&self) -> String {
        hex::encode(self.prev_chain_hash)
    }

    /// Returns the lowercase hex-encoded representation of this record's entry hash.
    #[must_use]
    pub fn entry_hash_hex(&self) -> String {
        hex::encode(self.entry_hash)
    }

    /// Computes the deterministic canonical byte payload for this record.
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        compute_canonical_payload(
            self.sequence_number,
            self.timestamp_utc_ms,
            &self.actor,
            self.event_type,
            &self.resource_urn,
            &self.client_context,
            &self.outcome,
            &self.details_json,
        )
    }

    /// Verifies that this record's cryptographic entry hash matches its contents and previous hash.
    ///
    /// # Errors
    /// Returns `UMHError::Crypto` if the entry hash does not match the computed hash.
    pub fn verify_integrity(&self) -> Result<(), UMHError> {
        let expected_hash = compute_entry_hash(&self.prev_chain_hash, &self.canonical_bytes());
        let match_bool: bool = self.entry_hash.ct_eq(&expected_hash).into();
        if !match_bool {
            return Err(UMHError::Crypto(format!(
                "Audit record #{} hash mismatch: stored={}, computed={}",
                self.sequence_number,
                self.entry_hash_hex(),
                hex::encode(expected_hash)
            )));
        }
        Ok(())
    }
}

/// Computes the initial Genesis Hash ($H_0$) for an audit chain bound to a unique Primary Hub ID.
#[must_use]
pub fn compute_genesis_hash(host_id: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(AUDIT_GENESIS_DOMAIN_PREFIX.as_bytes());
    hasher.update(host_id.as_bytes());
    *hasher.finalize().as_bytes()
}

/// Constructs the deterministic canonical binary representation of an audit event's fields.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn compute_canonical_payload(
    sequence_number: u64,
    timestamp_utc_ms: u64,
    actor: &AuditActor,
    event_type: AuditEventType,
    resource_urn: &str,
    client_context: &AuditClientContext,
    outcome: &AuditOutcome,
    details_json: &str,
) -> Vec<u8> {
    format!(
        "{prefix}seq={seq}:ts={ts}:actor={actor:?}:event={event:?}:urn={urn}:client={client:?}:outcome={outcome:?}:details={details}",
        prefix = AUDIT_RECORD_CANONICAL_PREFIX,
        seq = sequence_number,
        ts = timestamp_utc_ms,
        actor = actor,
        event = event_type,
        urn = resource_urn,
        client = client_context,
        outcome = outcome,
        details = details_json
    )
    .into_bytes()
}

/// Computes a record's entry hash from its previous hash and canonical bytes.
#[must_use]
pub fn compute_entry_hash(prev_chain_hash: &[u8; 32], canonical_bytes: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(prev_chain_hash);
    hasher.update(canonical_bytes);
    *hasher.finalize().as_bytes()
}

/// Result report from an audit chain verification check (`FR-ADM-001`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditChainVerificationResult {
    /// Whether the unbroken cryptographic hash chain from Genesis to latest entry is 100% intact.
    pub is_valid: bool,
    /// Total number of consecutive records verified.
    pub total_records_verified: usize,
    /// Sequence number of the first broken, modified, or missing record, if any.
    pub broken_sequence_number: Option<u64>,
    /// Detailed diagnostic explanation if a failure was detected.
    pub failure_reason: Option<String>,
}

/// Verifies an entire sequence of audit records against the Genesis Hash of the Primary Hub.
///
/// Detects any row modification, deletion, reordering, timestamp rollback, or sequence gap.
#[must_use]
pub fn verify_audit_chain(host_id: &str, records: &[AuditRecord]) -> AuditChainVerificationResult {
    if records.is_empty() {
        return AuditChainVerificationResult {
            is_valid: true,
            total_records_verified: 0,
            broken_sequence_number: None,
            failure_reason: None,
        };
    }

    let genesis_hash = compute_genesis_hash(host_id);
    let mut expected_prev_hash = genesis_hash;
    let mut expected_seq: u64 = 0;
    let mut prev_ts: u64 = 0;

    for (idx, record) in records.iter().enumerate() {
        // 1. Verify sequence monotonicity
        if record.sequence_number != expected_seq {
            return AuditChainVerificationResult {
                is_valid: false,
                total_records_verified: idx,
                broken_sequence_number: Some(record.sequence_number),
                failure_reason: Some(format!(
                    "Sequence gap or reordering detected at position {idx}: expected #{expected_seq}, found #{}",
                    record.sequence_number
                )),
            };
        }

        // 2. Verify previous chain hash linking
        let prev_match: bool = record.prev_chain_hash.ct_eq(&expected_prev_hash).into();
        if !prev_match {
            return AuditChainVerificationResult {
                is_valid: false,
                total_records_verified: idx,
                broken_sequence_number: Some(record.sequence_number),
                failure_reason: Some(format!(
                    "Broken hash chain at record #{}: prev_chain_hash does not match expected parent hash (stored={}, expected={})",
                    record.sequence_number,
                    record.prev_chain_hash_hex(),
                    hex::encode(expected_prev_hash)
                )),
            };
        }

        // 3. Verify internal entry hash calculation
        if let Err(e) = record.verify_integrity() {
            return AuditChainVerificationResult {
                is_valid: false,
                total_records_verified: idx,
                broken_sequence_number: Some(record.sequence_number),
                failure_reason: Some(format!(
                    "Tampered audit record payload at #{}: {e}",
                    record.sequence_number
                )),
            };
        }

        // 4. Verify timestamp sanity (monotonicity warning check)
        if record.timestamp_utc_ms < prev_ts {
            return AuditChainVerificationResult {
                is_valid: false,
                total_records_verified: idx,
                broken_sequence_number: Some(record.sequence_number),
                failure_reason: Some(format!(
                    "Timestamp rollback detected at record #{}: current ts ({}) is earlier than previous ts ({})",
                    record.sequence_number, record.timestamp_utc_ms, prev_ts
                )),
            };
        }

        expected_prev_hash = record.entry_hash;
        expected_seq = expected_seq.saturating_add(1);
        prev_ts = record.timestamp_utc_ms;
    }

    AuditChainVerificationResult {
        is_valid: true,
        total_records_verified: records.len(),
        broken_sequence_number: None,
        failure_reason: None,
    }
}

/// In-memory builder maintaining an active cryptographic audit chain state.
pub struct AuditChainBuilder {
    host_id: String,
    next_sequence: u64,
    current_head_hash: [u8; 32],
    records: Vec<AuditRecord>,
}

impl AuditChainBuilder {
    /// Creates a new `AuditChainBuilder` initialized from the Genesis Hash of a Hub.
    #[must_use]
    pub fn new(host_id: impl Into<String>) -> Self {
        let host_id_str = host_id.into();
        let genesis_hash = compute_genesis_hash(&host_id_str);
        Self {
            host_id: host_id_str,
            next_sequence: 0,
            current_head_hash: genesis_hash,
            records: Vec::new(),
        }
    }

    /// Re-initializes a builder from existing persistent storage records.
    ///
    /// # Errors
    /// Returns `UMHError::Crypto` if the existing records do not form a valid chain.
    pub fn resume_from_existing(
        host_id: impl Into<String>,
        existing_records: Vec<AuditRecord>,
    ) -> Result<Self, UMHError> {
        let host_id_str = host_id.into();
        let verification = verify_audit_chain(&host_id_str, &existing_records);
        if !verification.is_valid {
            return Err(UMHError::Crypto(format!(
                "Cannot resume audit chain: Existing records failed integrity verification: {:?}",
                verification.failure_reason
            )));
        }

        let (next_sequence, current_head_hash) = if let Some(last) = existing_records.last() {
            (last.sequence_number.saturating_add(1), last.entry_hash)
        } else {
            (0, compute_genesis_hash(&host_id_str))
        };

        Ok(Self {
            host_id: host_id_str,
            next_sequence,
            current_head_hash,
            records: existing_records,
        })
    }

    /// Appends a new event record to the chain, updating head hash and sequence number.
    #[allow(clippy::too_many_arguments)]
    pub fn append(
        &mut self,
        timestamp_utc_ms: u64,
        actor: AuditActor,
        event_type: AuditEventType,
        resource_urn: impl Into<String>,
        client_context: AuditClientContext,
        outcome: AuditOutcome,
        details_json: impl Into<String>,
    ) -> AuditRecord {
        let resource_urn_str = resource_urn.into();
        let details_json_str = details_json.into();
        let seq = self.next_sequence;

        let canonical_bytes = compute_canonical_payload(
            seq,
            timestamp_utc_ms,
            &actor,
            event_type,
            &resource_urn_str,
            &client_context,
            &outcome,
            &details_json_str,
        );

        let entry_hash = compute_entry_hash(&self.current_head_hash, &canonical_bytes);

        let record = AuditRecord {
            sequence_number: seq,
            timestamp_utc_ms,
            actor,
            event_type,
            resource_urn: resource_urn_str,
            client_context,
            outcome,
            details_json: details_json_str,
            prev_chain_hash: self.current_head_hash,
            entry_hash,
        };

        self.current_head_hash = entry_hash;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.records.push(record.clone());

        record
    }

    /// Returns the current head hash ($H_n$).
    #[must_use]
    pub fn head_hash(&self) -> [u8; 32] {
        self.current_head_hash
    }

    /// Returns the next sequence number to be assigned.
    #[must_use]
    pub fn next_sequence_number(&self) -> u64 {
        self.next_sequence
    }

    /// Returns a slice of all records in the builder.
    #[must_use]
    pub fn records(&self) -> &[AuditRecord] {
        &self.records
    }

    /// Verifies the entire in-memory chain.
    #[must_use]
    pub fn verify(&self) -> AuditChainVerificationResult {
        verify_audit_chain(&self.host_id, &self.records)
    }
}
