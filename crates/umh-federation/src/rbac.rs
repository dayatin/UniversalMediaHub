//! Two-tier federated RBAC policy enforcement and scoped capability token delegation (`FR-ADV-004`).
//!
//! # Read-Only Invariant
//! All federated inter-hub capabilities are strictly READ-ONLY.
//! Any attempt by a remote peer to create, mutate, update, or delete media, roots, or accounts
//! is immediately intercepted and rejected with `FederationError::ReadOnlyViolation`.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::error::{FederationError, FederationResult};

/// Granular capability scope granted across a federation link.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "action", content = "target")]
pub enum FederatedCapabilityScope {
    /// Read-only browse access to a specific library.
    #[serde(rename = "library:browse")]
    BrowseLibrary(String),

    /// Read-only streaming access to a specific media item.
    #[serde(rename = "media:stream")]
    StreamMedia(String),

    /// Read-only download access to a specific file.
    #[serde(rename = "file:download")]
    DownloadFile(String),

    /// Forbidden write/mutation scope (used for invariant rejection testing).
    #[serde(rename = "storage:write")]
    ForbiddenWrite(String),
}

impl FederatedCapabilityScope {
    /// Validates that this scope does not violate the strict read-only federation invariant.
    ///
    /// # Errors
    /// Returns `FederationError::ReadOnlyViolation` if scope permits mutation or raw root modification.
    pub fn validate_read_only(&self) -> FederationResult<()> {
        match self {
            Self::BrowseLibrary(_) | Self::StreamMedia(_) | Self::DownloadFile(_) => Ok(()),
            Self::ForbiddenWrite(target) => Err(FederationError::ReadOnlyViolation(format!(
                "Mutation target '{target}' requested: federation peering is strictly read-only"
            ))),
        }
    }
}

/// Cryptographically signed capability token delegating read-only access to a remote peer hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedCapabilityToken {
    /// Unique token identifier.
    pub token_id: String,
    /// Originating Primary Hub issuing the token.
    pub issuer_hub_id: String,
    /// Remote peer hub authorized to present this token.
    pub subject_peer_id: String,
    /// Scopes granted by this token.
    pub scopes: Vec<FederatedCapabilityScope>,
    /// Issuance timestamp in Unix seconds.
    pub issued_at_sec: u64,
    /// Expiration timestamp in Unix seconds.
    pub expires_at_sec: u64,
    /// Issuer's Ed25519 cryptographic signature in hexadecimal.
    pub signature: String,
}

impl FederatedCapabilityToken {
    /// Computes deterministic signing bytes for this capability token.
    #[must_use]
    pub fn signing_bytes(&self) -> Vec<u8> {
        let payload = format!(
            "UMH_CAP_TOKEN:{}:{}:{}:{}:{}",
            self.token_id,
            self.issuer_hub_id,
            self.subject_peer_id,
            self.scopes.len(),
            self.expires_at_sec
        );
        blake3::hash(payload.as_bytes()).as_bytes().to_vec()
    }

    /// Issues and signs a new capability token.
    ///
    /// # Errors
    /// Returns `FederationError::ReadOnlyViolation` if any requested scope is not read-only.
    pub fn issue(
        signing_key: &SigningKey,
        issuer_hub_id: String,
        subject_peer_id: String,
        scopes: Vec<FederatedCapabilityScope>,
        ttl_seconds: u64,
        now_sec: u64,
    ) -> FederationResult<Self> {
        // Enforce Read-Only Invariant on all scopes
        for scope in &scopes {
            scope.validate_read_only()?;
        }

        let token_id =
            hex::encode(blake3::hash(format!("{}:{now_sec}", issuer_hub_id).as_bytes()).as_bytes());
        let mut token = Self {
            token_id,
            issuer_hub_id,
            subject_peer_id,
            scopes,
            issued_at_sec: now_sec,
            expires_at_sec: now_sec + ttl_seconds,
            signature: String::new(),
        };

        let digest = token.signing_bytes();
        let sig = signing_key.sign(&digest);
        token.signature = hex::encode(sig.to_bytes());
        Ok(token)
    }

    /// Verifies the capability token's signature, expiration, and requested action.
    ///
    /// # Errors
    /// Returns `FederationError` on expiration, signature failure, or unauthorized scope.
    pub fn verify_and_authorize(
        &self,
        issuer_public_key_hex: &str,
        expected_subject_id: &str,
        required_scope: &FederatedCapabilityScope,
        now_sec: u64,
    ) -> FederationResult<()> {
        // Check read-only invariant first
        required_scope.validate_read_only()?;

        // Verify expiration
        if now_sec > self.expires_at_sec {
            return Err(FederationError::TokenExpired(format!(
                "Token expired at {} (current: {})",
                self.expires_at_sec, now_sec
            )));
        }

        // Verify subject peer
        if self.subject_peer_id != expected_subject_id {
            return Err(FederationError::ScopeUnauthorized(format!(
                "Token subject mismatch: issued to '{}', presented by '{}'",
                self.subject_peer_id, expected_subject_id
            )));
        }

        // Verify scope inclusion
        if !self.scopes.contains(required_scope) {
            return Err(FederationError::ScopeUnauthorized(format!(
                "Scope {:?} is not authorized by this capability token",
                required_scope
            )));
        }

        // Verify cryptographic signature
        let pubkey_bytes = hex::decode(issuer_public_key_hex).map_err(|e| {
            FederationError::SignatureInvalid(format!("Invalid public key hex: {e}"))
        })?;
        if pubkey_bytes.len() != 32 {
            return Err(FederationError::SignatureInvalid(
                "Public key must be 32 bytes".into(),
            ));
        }

        let mut key_array = [0u8; 32];
        key_array.copy_from_slice(&pubkey_bytes);
        let verifying_key = VerifyingKey::from_bytes(&key_array).map_err(|e| {
            FederationError::SignatureInvalid(format!("Malformed Ed25519 public key: {e}"))
        })?;

        let sig_bytes = hex::decode(&self.signature).map_err(|e| {
            FederationError::SignatureInvalid(format!("Invalid signature hex: {e}"))
        })?;
        if sig_bytes.len() != 64 {
            return Err(FederationError::SignatureInvalid(
                "Signature must be 64 bytes".into(),
            ));
        }

        let mut sig_array = [0u8; 64];
        sig_array.copy_from_slice(&sig_bytes);
        let signature = Signature::from_bytes(&sig_array);

        let digest = self.signing_bytes();
        verifying_key.verify(&digest, &signature).map_err(|e| {
            FederationError::SignatureInvalid(format!("Token signature invalid: {e}"))
        })?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn generate_key(seed: u8) -> SigningKey {
        let mut bytes = [seed; 32];
        bytes[0] = seed.wrapping_add(1);
        SigningKey::from_bytes(&bytes)
    }

    #[test]
    fn test_rbac_token_rejections() {
        let key = generate_key(30);
        let pubkey_hex = hex::encode(key.verifying_key().as_bytes());
        let now = 2_000_000;

        let token = FederatedCapabilityToken::issue(
            &key,
            "hub_alpha".to_string(),
            "hub_beta".to_string(),
            vec![FederatedCapabilityScope::BrowseLibrary("lib1".to_string())],
            3600,
            now,
        )
        .expect("Valid token");

        // Subject mismatch
        let err_subj = token
            .verify_and_authorize(
                &pubkey_hex,
                "hub_intruder",
                &FederatedCapabilityScope::BrowseLibrary("lib1".to_string()),
                now + 10,
            )
            .unwrap_err();
        assert!(matches!(err_subj, FederationError::ScopeUnauthorized(_)));

        // Scope mismatch
        let err_scope = token
            .verify_and_authorize(
                &pubkey_hex,
                "hub_beta",
                &FederatedCapabilityScope::BrowseLibrary("lib_other".to_string()),
                now + 10,
            )
            .unwrap_err();
        assert!(matches!(err_scope, FederationError::ScopeUnauthorized(_)));

        // Expiry
        let err_exp = token
            .verify_and_authorize(
                &pubkey_hex,
                "hub_beta",
                &FederatedCapabilityScope::BrowseLibrary("lib1".to_string()),
                now + 5000,
            )
            .unwrap_err();
        assert!(matches!(err_exp, FederationError::TokenExpired(_)));
    }
}
