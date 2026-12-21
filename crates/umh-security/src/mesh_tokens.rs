//! Mesh capability/session token verification with `aud`/`exp`/`jti` replay protection,
//! Ed25519 key rotation grace windows, and signed offline revocation propagation (`Subphase 7.1.2`).

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use thiserror::Error;
use umh_crypto::DeviceIdentityKeypair;

/// Errors returned by [`MeshTokenVerifier`].
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SecurityTokenError {
    /// Unknown or expired signing key identifier.
    #[error("unknown or expired signing key: {0}")]
    UnknownOrExpiredKey(String),
    /// Invalid Ed25519 signature or malformed hex encoding.
    #[error("invalid cryptographic signature")]
    InvalidSignature,
    /// Token has passed its expiration timestamp.
    #[error("token expired at {exp_secs} (now={now_secs})")]
    Expired {
        /// Token expiration timestamp (epoch seconds).
        exp_secs: u64,
        /// Verification time (epoch seconds).
        now_secs: u64,
    },
    /// Token audience does not match expected target node/service.
    #[error("audience mismatch: expected {expected}, got {actual}")]
    AudienceMismatch {
        /// Expected audience.
        expected: String,
        /// Actual token audience.
        actual: String,
    },
    /// Required capability scope is missing from token claims.
    #[error("missing required scope: {0}")]
    MissingScope(String),
    /// Token `jti` was already consumed (replay attempt).
    #[error("token replay detected for jti: {0}")]
    ReplayDetected(String),
    /// Token subject (`sub`) has been revoked.
    #[error("subject revoked: {0}")]
    SubjectRevoked(String),
    /// Canonical JSON serialization failure.
    #[error("serialization failure: {0}")]
    Serialization(String),
}

/// Claims embedded in a signed UMH mesh capability/session token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenClaims {
    /// Unique token ID used for replay protection.
    pub jti: String,
    /// Subject (user or device ID).
    pub sub: String,
    /// Strict target audience (node ID or service URI).
    pub aud: String,
    /// Granted capability scopes (e.g. `media:stream`, `files:read`).
    pub scopes: Vec<String>,
    /// Issued-at timestamp (epoch seconds).
    pub iat_secs: u64,
    /// Expiration timestamp (epoch seconds).
    pub exp_secs: u64,
    /// Key ID identifying which Ed25519 key signed this token.
    pub key_id: String,
}

/// Ed25519-signed mesh token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedMeshToken {
    /// Structured claims.
    pub claims: TokenClaims,
    /// Hex-encoded 64-byte Ed25519 signature over canonical claims bytes.
    pub signature_hex: String,
}

/// Retired Ed25519 public key accepted during a bounded rotation grace period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetiredPublicKey {
    /// Key identifier.
    pub key_id: String,
    /// Hex-encoded 32-byte Ed25519 verifying key.
    pub verifying_key_hex: String,
    /// Epoch seconds after which this retired key is no longer accepted.
    pub grace_until_secs: u64,
}

/// Manages active Ed25519 signing key and retired grace-period verification keys.
pub struct KeyRotationRing {
    active_key_id: String,
    active_keypair: DeviceIdentityKeypair,
    retired: HashMap<String, RetiredPublicKey>,
}

impl KeyRotationRing {
    /// Creates a new key ring with an initial active keypair.
    #[must_use]
    pub fn new(active_key_id: impl Into<String>, active_keypair: DeviceIdentityKeypair) -> Self {
        Self {
            active_key_id: active_key_id.into(),
            active_keypair,
            retired: HashMap::new(),
        }
    }

    /// Returns the active key identifier.
    #[must_use]
    pub fn active_key_id(&self) -> &str {
        &self.active_key_id
    }

    /// Rotates to `new_keypair`, keeping the previous public key valid until `now_secs + grace_secs`.
    pub fn rotate(
        &mut self,
        new_key_id: impl Into<String>,
        new_keypair: DeviceIdentityKeypair,
        now_secs: u64,
        grace_secs: u64,
    ) {
        let old_pub_hex = hex::encode(self.active_keypair.signing_public());
        let old_id = std::mem::replace(&mut self.active_key_id, new_key_id.into());
        self.active_keypair = new_keypair;
        self.retired.insert(
            old_id.clone(),
            RetiredPublicKey {
                key_id: old_id,
                verifying_key_hex: old_pub_hex,
                grace_until_secs: now_secs.saturating_add(grace_secs),
            },
        );
    }

    /// Signs a [`TokenClaims`] payload using the active Ed25519 keypair.
    ///
    /// # Errors
    /// Returns [`SecurityTokenError::Serialization`] if claims cannot be serialized.
    pub fn sign_token(
        &self,
        mut claims: TokenClaims,
    ) -> Result<SignedMeshToken, SecurityTokenError> {
        claims.key_id.clone_from(&self.active_key_id);
        let bytes = serde_json::to_vec(&claims)
            .map_err(|e| SecurityTokenError::Serialization(e.to_string()))?;
        let sig = self.active_keypair.sign(&bytes);
        Ok(SignedMeshToken {
            claims,
            signature_hex: hex::encode(sig),
        })
    }

    /// Signs a revocation entry for offline propagation across mesh nodes.
    ///
    /// # Errors
    /// Returns [`SecurityTokenError::Serialization`] if the payload cannot be serialized.
    pub fn sign_revocation(
        &self,
        revoked_id: impl Into<String>,
        revoked_at_secs: u64,
        reason: impl Into<String>,
    ) -> Result<SignedRevocationEntry, SecurityTokenError> {
        let revoked_id = revoked_id.into();
        let reason = reason.into();
        let canonical =
            revocation_signing_bytes(&revoked_id, revoked_at_secs, &reason, &self.active_key_id);
        let sig = self.active_keypair.sign(&canonical);
        Ok(SignedRevocationEntry {
            revoked_id,
            revoked_at_secs,
            reason,
            issuer_key_id: self.active_key_id.clone(),
            signature_hex: hex::encode(sig),
        })
    }

    /// Verifies an Ed25519 signature for `key_id` at `now_secs`.
    ///
    /// # Errors
    /// Returns [`SecurityTokenError::UnknownOrExpiredKey`] or [`SecurityTokenError::InvalidSignature`].
    pub fn verify_bytes(
        &self,
        key_id: &str,
        payload: &[u8],
        signature_hex: &str,
        now_secs: u64,
    ) -> Result<(), SecurityTokenError> {
        let pub_bytes: [u8; 32] = if key_id == self.active_key_id {
            self.active_keypair.signing_public()
        } else if let Some(ret) = self.retired.get(key_id) {
            if now_secs > ret.grace_until_secs {
                return Err(SecurityTokenError::UnknownOrExpiredKey(key_id.to_string()));
            }
            let decoded = hex::decode(&ret.verifying_key_hex)
                .map_err(|_| SecurityTokenError::InvalidSignature)?;
            decoded
                .try_into()
                .map_err(|_| SecurityTokenError::InvalidSignature)?
        } else {
            return Err(SecurityTokenError::UnknownOrExpiredKey(key_id.to_string()));
        };

        let vk = VerifyingKey::from_bytes(&pub_bytes)
            .map_err(|_| SecurityTokenError::InvalidSignature)?;
        let sig_raw =
            hex::decode(signature_hex).map_err(|_| SecurityTokenError::InvalidSignature)?;
        let sig_arr: [u8; 64] = sig_raw
            .try_into()
            .map_err(|_| SecurityTokenError::InvalidSignature)?;
        let sig = Signature::from_bytes(&sig_arr);
        vk.verify(payload, &sig)
            .map_err(|_| SecurityTokenError::InvalidSignature)
    }
}

/// Bounded `jti` replay-protection cache with expiry pruning.
#[derive(Debug, Default)]
pub struct ReplayProtectionCache {
    seen: HashMap<String, u64>,
}

impl ReplayProtectionCache {
    /// Creates an empty replay cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records `jti` as consumed until `exp_secs`; fails if already seen.
    ///
    /// # Errors
    /// Returns [`SecurityTokenError::ReplayDetected`] if `jti` was already used.
    pub fn check_and_record(
        &mut self,
        jti: &str,
        exp_secs: u64,
        now_secs: u64,
    ) -> Result<(), SecurityTokenError> {
        self.prune_expired(now_secs);
        if self.seen.contains_key(jti) {
            return Err(SecurityTokenError::ReplayDetected(jti.to_string()));
        }
        self.seen.insert(jti.to_string(), exp_secs);
        Ok(())
    }

    /// Removes expired `jti` entries to bound memory usage.
    pub fn prune_expired(&mut self, now_secs: u64) {
        self.seen.retain(|_, exp| *exp >= now_secs);
    }

    /// Returns the number of active tracked `jti` entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.seen.len()
    }

    /// Returns true if no `jti` entries are tracked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }
}

/// Cryptographically signed revocation record suitable for offline mesh propagation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRevocationEntry {
    /// Revoked subject (device ID or user ID).
    pub revoked_id: String,
    /// Revocation timestamp (epoch seconds).
    pub revoked_at_secs: u64,
    /// Human-readable audit reason.
    pub reason: String,
    /// Issuer signing key ID.
    pub issuer_key_id: String,
    /// Ed25519 signature over canonical revocation fields.
    pub signature_hex: String,
}

/// Replicated offline revocation ledger verifying signed revocations before applying them.
#[derive(Debug, Default)]
pub struct OfflineRevocationLedger {
    revoked_ids: HashSet<String>,
    entries: Vec<SignedRevocationEntry>,
}

impl OfflineRevocationLedger {
    /// Creates an empty revocation ledger.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Verifies and merges signed revocations received from a peer or cloud cursor.
    ///
    /// # Errors
    /// Returns [`SecurityTokenError`] if any revocation signature is forged or invalid.
    pub fn merge_verified(
        &mut self,
        incoming: &[SignedRevocationEntry],
        ring: &KeyRotationRing,
        now_secs: u64,
    ) -> Result<usize, SecurityTokenError> {
        let mut applied = 0usize;
        for entry in incoming {
            let payload = revocation_signing_bytes(
                &entry.revoked_id,
                entry.revoked_at_secs,
                &entry.reason,
                &entry.issuer_key_id,
            );
            ring.verify_bytes(
                &entry.issuer_key_id,
                &payload,
                &entry.signature_hex,
                now_secs,
            )?;
            if self.revoked_ids.insert(entry.revoked_id.clone()) {
                self.entries.push(entry.clone());
                applied += 1;
            }
        }
        Ok(applied)
    }

    /// Checks whether `subject_id` is revoked.
    #[must_use]
    pub fn is_revoked(&self, subject_id: &str) -> bool {
        self.revoked_ids.contains(subject_id)
    }

    /// Exports all signed revocations for gossip/sync to offline peers.
    #[must_use]
    pub fn export_entries(&self) -> &[SignedRevocationEntry] {
        &self.entries
    }
}

/// Full mesh token verifier enforcing signature, rotation grace, `exp`, `aud`, scope,
/// offline revocation, and `jti` replay protection.
pub struct MeshTokenVerifier {
    /// Key ring for active and rotated keys.
    pub ring: KeyRotationRing,
    /// Replay protection cache.
    pub replay_cache: ReplayProtectionCache,
    /// Offline revocation ledger.
    pub revocations: OfflineRevocationLedger,
}

impl MeshTokenVerifier {
    /// Creates a new verifier backed by `ring`.
    #[must_use]
    pub fn new(ring: KeyRotationRing) -> Self {
        Self {
            ring,
            replay_cache: ReplayProtectionCache::new(),
            revocations: OfflineRevocationLedger::new(),
        }
    }

    /// Verifies a signed token against all security invariants.
    ///
    /// # Errors
    /// Returns [`SecurityTokenError`] if any check fails.
    pub fn verify_token(
        &mut self,
        token: &SignedMeshToken,
        expected_aud: &str,
        required_scope: &str,
        now_secs: u64,
        enforce_single_use_jti: bool,
    ) -> Result<(), SecurityTokenError> {
        let payload = serde_json::to_vec(&token.claims)
            .map_err(|e| SecurityTokenError::Serialization(e.to_string()))?;
        self.ring.verify_bytes(
            &token.claims.key_id,
            &payload,
            &token.signature_hex,
            now_secs,
        )?;

        if now_secs > token.claims.exp_secs {
            return Err(SecurityTokenError::Expired {
                exp_secs: token.claims.exp_secs,
                now_secs,
            });
        }

        if token.claims.aud != expected_aud {
            return Err(SecurityTokenError::AudienceMismatch {
                expected: expected_aud.to_string(),
                actual: token.claims.aud.clone(),
            });
        }

        if !token.claims.scopes.iter().any(|s| s == required_scope) {
            return Err(SecurityTokenError::MissingScope(required_scope.to_string()));
        }

        if self.revocations.is_revoked(&token.claims.sub) {
            return Err(SecurityTokenError::SubjectRevoked(token.claims.sub.clone()));
        }

        if enforce_single_use_jti {
            self.replay_cache.check_and_record(
                &token.claims.jti,
                token.claims.exp_secs,
                now_secs,
            )?;
        }

        Ok(())
    }
}

fn revocation_signing_bytes(
    revoked_id: &str,
    revoked_at_secs: u64,
    reason: &str,
    issuer_key_id: &str,
) -> Vec<u8> {
    format!("UMH-REVOKE-V1|{revoked_id}|{revoked_at_secs}|{reason}|{issuer_key_id}").into_bytes()
}
