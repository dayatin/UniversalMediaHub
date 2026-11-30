//! Mutual cryptographic primary hub pairing and handshake protocol (`FR-ADV-004`).

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::error::{FederationError, FederationResult};
use crate::FederationPeerStatus;

/// Declarative invitation token created by an administrator to invite a peer Hub into federation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederationInvitation {
    /// Unique invitation identifier.
    pub invitation_id: String,
    /// Originating Primary Hub identifier.
    pub inviter_hub_id: String,
    /// Display name of the inviter hub.
    pub inviter_name: String,
    /// Inviter's Ed25519 public key in hexadecimal.
    pub inviter_public_key: String,
    /// Direct LAN/WAN or Relay endpoint URL where inviter can be reached.
    pub endpoint_url: String,
    /// Creation timestamp in Unix seconds.
    pub created_at_sec: u64,
    /// Expiration timestamp in Unix seconds.
    pub expires_at_sec: u64,
    /// Cryptographic Ed25519 signature over invitation contents in hexadecimal.
    pub signature: String,
}

impl FederationInvitation {
    /// Computes the deterministic signing payload bytes for this invitation.
    #[must_use]
    pub fn signing_bytes(&self) -> Vec<u8> {
        let payload = format!(
            "UMH_FEDERATION_INVITE:{}:{}:{}:{}:{}:{}",
            self.invitation_id,
            self.inviter_hub_id,
            self.inviter_name,
            self.inviter_public_key,
            self.endpoint_url,
            self.expires_at_sec
        );
        blake3::hash(payload.as_bytes()).as_bytes().to_vec()
    }

    /// Verifies the cryptographic signature and expiration of this invitation.
    ///
    /// # Errors
    /// Returns `FederationError` on signature failure or expired token.
    pub fn verify(&self, current_time_sec: u64) -> FederationResult<()> {
        if current_time_sec > self.expires_at_sec {
            return Err(FederationError::TokenExpired(format!(
                "Federation invitation expired at {} (current: {})",
                self.expires_at_sec, current_time_sec
            )));
        }

        let pubkey_bytes = hex::decode(&self.inviter_public_key)
            .map_err(|e| FederationError::PairingFailed(format!("Invalid public key hex: {e}")))?;
        if pubkey_bytes.len() != 32 {
            return Err(FederationError::PairingFailed(
                "Public key must be 32 bytes".to_string(),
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
                "Signature must be 64 bytes".to_string(),
            ));
        }

        let mut sig_array = [0u8; 64];
        sig_array.copy_from_slice(&sig_bytes);
        let signature = Signature::from_bytes(&sig_array);

        let digest = self.signing_bytes();
        verifying_key.verify(&digest, &signature).map_err(|e| {
            FederationError::SignatureInvalid(format!("Ed25519 verification failed: {e}"))
        })?;

        Ok(())
    }
}

/// A proposal submitted by a joining hub in response to an invitation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederationLinkProposal {
    /// Referencing invitation ID.
    pub invitation_id: String,
    /// Joining Primary Hub identifier.
    pub joiner_hub_id: String,
    /// Display name of the joining hub.
    pub joiner_name: String,
    /// Joining hub's Ed25519 public key in hexadecimal.
    pub joiner_public_key: String,
    /// Joining hub's endpoint URL.
    pub endpoint_url: String,
    /// Cryptographic challenge nonce in hexadecimal.
    pub nonce: String,
    /// Read-only libraries granted to the inviter hub.
    pub shared_library_ids: Vec<String>,
    /// Creation timestamp in Unix seconds.
    pub timestamp_sec: u64,
    /// Joiner's Ed25519 signature over proposal payload in hexadecimal.
    pub signature: String,
}

impl FederationLinkProposal {
    /// Computes signing bytes for this proposal.
    #[must_use]
    pub fn signing_bytes(&self) -> Vec<u8> {
        let payload = format!(
            "UMH_FEDERATION_PROPOSAL:{}:{}:{}:{}:{}:{}:{}",
            self.invitation_id,
            self.joiner_hub_id,
            self.joiner_name,
            self.joiner_public_key,
            self.endpoint_url,
            self.nonce,
            self.timestamp_sec
        );
        blake3::hash(payload.as_bytes()).as_bytes().to_vec()
    }

    /// Verifies the signature of the joining hub.
    ///
    /// # Errors
    /// Returns `FederationError::SignatureInvalid` if verification fails.
    pub fn verify(&self) -> FederationResult<()> {
        let pubkey_bytes = hex::decode(&self.joiner_public_key)
            .map_err(|e| FederationError::PairingFailed(format!("Invalid public key hex: {e}")))?;
        if pubkey_bytes.len() != 32 {
            return Err(FederationError::PairingFailed(
                "Public key must be 32 bytes".to_string(),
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
                "Signature must be 64 bytes".to_string(),
            ));
        }

        let mut sig_array = [0u8; 64];
        sig_array.copy_from_slice(&sig_bytes);
        let signature = Signature::from_bytes(&sig_array);

        let digest = self.signing_bytes();
        verifying_key.verify(&digest, &signature).map_err(|e| {
            FederationError::SignatureInvalid(format!("Proposal signature invalid: {e}"))
        })?;

        Ok(())
    }
}

/// Persisted record of an established federated peer hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederatedPeerRecord {
    /// Remote Hub's unique ID.
    pub peer_hub_id: String,
    /// Display name.
    pub peer_name: String,
    /// Ed25519 public key in hexadecimal.
    pub public_key: String,
    /// Network endpoint address.
    pub endpoint_url: String,
    /// Current connection status.
    pub status: FederationPeerStatus,
    /// Shared read-only library IDs exposed to or by this peer.
    pub shared_libraries: Vec<String>,
    /// Timestamp when federation was established.
    pub established_at_sec: u64,
    /// Timestamp of most recent successful catalog/stream sync.
    pub last_seen_sec: u64,
}

/// Pairing coordinator managing invitation issuance, validation, and proposal acceptance.
pub struct PairingCoordinator {
    signing_key: SigningKey,
    local_hub_id: String,
    local_name: String,
    local_endpoint: String,
}

impl PairingCoordinator {
    /// Constructs a pairing coordinator with local hub identity and signing key.
    #[must_use]
    pub fn new(
        signing_key: SigningKey,
        local_hub_id: String,
        local_name: String,
        local_endpoint: String,
    ) -> Self {
        Self {
            signing_key,
            local_hub_id,
            local_name,
            local_endpoint,
        }
    }

    /// Generates a signed `FederationInvitation` with the given TTL in seconds.
    pub fn create_invitation(&self, ttl_seconds: u64, now_sec: u64) -> FederationInvitation {
        let invitation_id = hex::encode(
            blake3::hash(format!("{}:{now_sec}", self.local_hub_id).as_bytes()).as_bytes(),
        );
        let pubkey_hex = hex::encode(self.signing_key.verifying_key().as_bytes());

        let mut invite = FederationInvitation {
            invitation_id,
            inviter_hub_id: self.local_hub_id.clone(),
            inviter_name: self.local_name.clone(),
            inviter_public_key: pubkey_hex,
            endpoint_url: self.local_endpoint.clone(),
            created_at_sec: now_sec,
            expires_at_sec: now_sec + ttl_seconds,
            signature: String::new(),
        };

        let digest = invite.signing_bytes();
        let sig = self.signing_key.sign(&digest);
        invite.signature = hex::encode(sig.to_bytes());
        invite
    }

    /// Responds to an invitation by creating a signed `FederationLinkProposal`.
    ///
    /// # Errors
    /// Returns `FederationError` if the invitation is invalid or expired.
    pub fn respond_to_invitation(
        &self,
        invitation: &FederationInvitation,
        shared_libraries: Vec<String>,
        now_sec: u64,
    ) -> FederationResult<FederationLinkProposal> {
        invitation.verify(now_sec)?;

        let nonce = hex::encode(
            blake3::hash(format!("NONCE:{}:{now_sec}", self.local_hub_id).as_bytes()).as_bytes(),
        );
        let pubkey_hex = hex::encode(self.signing_key.verifying_key().as_bytes());

        let mut proposal = FederationLinkProposal {
            invitation_id: invitation.invitation_id.clone(),
            joiner_hub_id: self.local_hub_id.clone(),
            joiner_name: self.local_name.clone(),
            joiner_public_key: pubkey_hex,
            endpoint_url: self.local_endpoint.clone(),
            nonce,
            shared_library_ids: shared_libraries,
            timestamp_sec: now_sec,
            signature: String::new(),
        };

        let digest = proposal.signing_bytes();
        let sig = self.signing_key.sign(&digest);
        proposal.signature = hex::encode(sig.to_bytes());
        Ok(proposal)
    }

    /// Inviter accepts a link proposal and establishes a `FederatedPeerRecord`.
    ///
    /// # Errors
    /// Returns `FederationError` if proposal verification fails.
    pub fn accept_proposal(
        &self,
        proposal: &FederationLinkProposal,
        now_sec: u64,
    ) -> FederationResult<FederatedPeerRecord> {
        proposal.verify()?;

        Ok(FederatedPeerRecord {
            peer_hub_id: proposal.joiner_hub_id.clone(),
            peer_name: proposal.joiner_name.clone(),
            public_key: proposal.joiner_public_key.clone(),
            endpoint_url: proposal.endpoint_url.clone(),
            status: FederationPeerStatus::ConnectedReadOnly,
            shared_libraries: proposal.shared_library_ids.clone(),
            established_at_sec: now_sec,
            last_seen_sec: now_sec,
        })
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
    fn test_invitation_lifecycle() {
        let key = generate_key(10);
        let coord = PairingCoordinator::new(
            key,
            "hub_alpha".to_string(),
            "Alpha Hub".to_string(),
            "https://alpha.example.com".to_string(),
        );

        let now = 1_000_000;
        let inv = coord.create_invitation(3600, now);
        assert!(inv.verify(now + 100).is_ok());
        assert!(inv.verify(now + 3700).is_err());
    }

    #[test]
    fn test_proposal_validation_errors() {
        let key = generate_key(11);
        let mut proposal = FederationLinkProposal {
            invitation_id: "inv1".to_string(),
            joiner_hub_id: "hub_beta".to_string(),
            joiner_name: "Beta Hub".to_string(),
            joiner_public_key: "invalid_hex".to_string(),
            endpoint_url: "https://beta.example.com".to_string(),
            nonce: "nonce1".to_string(),
            shared_library_ids: vec![],
            timestamp_sec: 1_000_000,
            signature: "deadbeef".to_string(),
        };

        // Invalid hex
        assert!(proposal.verify().is_err());

        // Invalid length
        proposal.joiner_public_key = hex::encode([0u8; 16]);
        assert!(proposal.verify().is_err());

        // Valid pubkey, invalid signature hex
        proposal.joiner_public_key = hex::encode(key.verifying_key().as_bytes());
        proposal.signature = "not_hex".to_string();
        assert!(proposal.verify().is_err());

        // Valid pubkey, invalid signature length
        proposal.signature = hex::encode([0u8; 32]);
        assert!(proposal.verify().is_err());
    }
}
