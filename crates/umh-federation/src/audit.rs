//! Tamper-evident BLAKE3 hash-chained federation audit ledger (`FR-IAM-010`, `NFR-SEC-005`).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::error::{FederationError, FederationResult};

/// Type of federated inter-hub audit event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FederationAuditEventType {
    /// Invitation created.
    InvitationCreated,
    /// Mutual pairing proposal accepted.
    PairingEstablished,
    /// Catalog snapshot synchronization completed.
    CatalogSynchronized,
    /// Remote playback stream initiated.
    StreamRequested,
    /// Shared file chunk download initiated.
    FileDownloaded,
    /// Unilateral link revocation executed.
    LinkRevoked,
    /// Unauthorized write/mutation attempt intercepted and rejected.
    SecurityViolationBlocked,
}

/// A tamper-evident audit record embedded in a sequential BLAKE3 hash chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederationAuditEntry {
    /// Sequential monotonic record counter.
    pub sequence: u64,
    /// Event timestamp in Unix seconds.
    pub timestamp_sec: u64,
    /// Categorical event classification.
    pub event_type: FederationAuditEventType,
    /// Peer hub identifier involved.
    pub peer_hub_id: String,
    /// Actor or service identity initiating the action.
    pub actor_identity: String,
    /// Arbitrary key-value metadata.
    pub details: HashMap<String, String>,
    /// BLAKE3 checksum of the preceding entry in the chain.
    pub prev_hash_blake3: String,
    /// BLAKE3 checksum of this entry including previous hash.
    pub entry_hash_blake3: String,
}

impl FederationAuditEntry {
    /// Computes the cryptographic BLAKE3 digest of this entry.
    #[must_use]
    pub fn compute_hash(&self) -> String {
        let details_serialized = serde_json::to_string(&self.details).unwrap_or_default();
        let payload = format!(
            "UMH_AUDIT:{}:{}:{:?}:{}:{}:{}:{}",
            self.sequence,
            self.timestamp_sec,
            self.event_type,
            self.peer_hub_id,
            self.actor_identity,
            details_serialized,
            self.prev_hash_blake3
        );
        hex::encode(blake3::hash(payload.as_bytes()).as_bytes())
    }
}

/// Append-only cryptographic audit ledger maintaining a sequential BLAKE3 hash chain.
#[derive(Debug, Clone, Default)]
pub struct FederationAuditLedger {
    /// Ordered list of hash-chained audit records.
    pub entries: Vec<FederationAuditEntry>,
}

impl FederationAuditLedger {
    /// Creates a new empty audit ledger.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Records a new federation event and appends it to the tamper-evident hash chain.
    pub fn record_event(
        &mut self,
        event_type: FederationAuditEventType,
        peer_hub_id: impl Into<String>,
        actor_identity: impl Into<String>,
        details: HashMap<String, String>,
        timestamp_sec: u64,
    ) {
        let sequence = self.entries.len() as u64;
        let prev_hash = self.entries.last().map_or_else(
            || "GENESIS_FEDERATION_CHAIN".to_string(),
            |e| e.entry_hash_blake3.clone(),
        );

        let mut entry = FederationAuditEntry {
            sequence,
            timestamp_sec,
            event_type,
            peer_hub_id: peer_hub_id.into(),
            actor_identity: actor_identity.into(),
            details,
            prev_hash_blake3: prev_hash,
            entry_hash_blake3: String::new(),
        };

        entry.entry_hash_blake3 = entry.compute_hash();
        self.entries.push(entry);
    }

    /// Access all audit records.
    #[must_use]
    pub fn entries(&self) -> &[FederationAuditEntry] {
        &self.entries
    }

    /// Verifies the mathematical integrity of the entire BLAKE3 hash chain.
    ///
    /// # Errors
    /// Returns `FederationError::TamperedAuditChain` if any record has been modified or deleted.
    pub fn verify_integrity(&self) -> FederationResult<()> {
        let mut expected_prev = "GENESIS_FEDERATION_CHAIN".to_string();

        for entry in &self.entries {
            // Verify link to previous hash
            if entry.prev_hash_blake3 != expected_prev {
                return Err(FederationError::TamperedAuditChain {
                    sequence: entry.sequence,
                    expected: expected_prev,
                    actual: entry.prev_hash_blake3.clone(),
                });
            }

            // Verify entry's own hash calculation
            let calculated = entry.compute_hash();
            if calculated != entry.entry_hash_blake3 {
                return Err(FederationError::TamperedAuditChain {
                    sequence: entry.sequence,
                    expected: entry.entry_hash_blake3.clone(),
                    actual: calculated,
                });
            }

            expected_prev = entry.entry_hash_blake3.clone();
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audit_empty_and_tamper_detection() {
        let mut ledger = FederationAuditLedger::new();
        assert!(ledger.verify_integrity().is_ok());

        ledger.record_event(
            FederationAuditEventType::InvitationCreated,
            "hub_x",
            "admin",
            HashMap::new(),
            100,
        );
        assert!(ledger.verify_integrity().is_ok());

        ledger.record_event(
            FederationAuditEventType::PairingEstablished,
            "hub_x",
            "admin",
            HashMap::new(),
            110,
        );
        assert!(ledger.verify_integrity().is_ok());

        // Break prev_hash_blake3 on entry 1
        ledger.entries[1].prev_hash_blake3 = "tampered_prev_hash".to_string();
        assert!(ledger.verify_integrity().is_err());
    }
}
