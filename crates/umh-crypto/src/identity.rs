//! Long-term device identity keypairs (`Ed25519` and `X25519`).
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-IAM-004`, `FR-IAM-005`, `NFR-SEC-002`).

#![forbid(unsafe_code)]

use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};
use umh_core::error::UMHError;
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret};
use zeroize::Zeroizing;

/// Public identity representation of an enrolled or paired device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevicePublicIdentity {
    /// Canonical BLAKE3-256 hash (64 lowercase hex characters) of the signing public key.
    pub device_id: String,
    /// Human-verifiable visual fingerprint (`UMH-DEV-XXXX-XXXX-XXXX`).
    pub visual_fingerprint: String,
    /// Ed25519 signing public key bytes (32 bytes).
    pub signing_public: [u8; 32],
    /// X25519 key-agreement public key bytes (32 bytes).
    pub agreement_public: [u8; 32],
}

/// Long-term dual cryptographic keypair representing a unique device identity.
///
/// Contains an `Ed25519` keypair for identity authentication and digital signatures,
/// and an `X25519` keypair for Diffie-Hellman key agreement and end-to-end encryption.
pub struct DeviceIdentityKeypair {
    signing_key: SigningKey,
    agreement_secret: StaticSecret,
}

impl DeviceIdentityKeypair {
    /// Generates a fresh device identity keypair using the operating system's CSPRNG.
    #[must_use]
    pub fn generate() -> Self {
        let signing_key = SigningKey::generate(&mut OsRng);
        let agreement_secret = StaticSecret::random_from_rng(OsRng);
        Self {
            signing_key,
            agreement_secret,
        }
    }

    /// Constructs a keypair from raw private key bytes.
    #[must_use]
    pub fn from_bytes(signing_key_bytes: &[u8; 32], agreement_secret_bytes: &[u8; 32]) -> Self {
        let signing_key = SigningKey::from_bytes(signing_key_bytes);
        let agreement_secret = StaticSecret::from(*agreement_secret_bytes);
        Self {
            signing_key,
            agreement_secret,
        }
    }

    /// Deterministically derives a device keypair from a 32-byte master seed.
    ///
    /// Uses domain-separated BLAKE3 key derivation to derive the Ed25519 signing key
    /// and the X25519 agreement secret independently.
    #[must_use]
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let signing_bytes = crate::hash::derive_key("umh:device:ed25519-signing-key", seed);
        let agreement_bytes = crate::hash::derive_key("umh:device:x25519-agreement-secret", seed);
        Self::from_bytes(&signing_bytes, &agreement_bytes)
    }

    /// Returns the 32-byte `Ed25519` verifying (public) key.
    #[must_use]
    pub fn signing_public(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    /// Returns the 32-byte `X25519` agreement public key.
    #[must_use]
    pub fn agreement_public(&self) -> [u8; 32] {
        X25519PublicKey::from(&self.agreement_secret).to_bytes()
    }

    /// Returns the canonical 64-character lowercase hex DeviceId.
    #[must_use]
    pub fn device_id(&self) -> String {
        crate::fingerprint::compute_device_id(&self.signing_public())
    }

    /// Returns the visual fingerprint for user verification during pairing.
    #[must_use]
    pub fn visual_fingerprint(&self) -> String {
        crate::fingerprint::compute_visual_fingerprint(&self.signing_public())
    }

    /// Returns the public identity of this device.
    #[must_use]
    pub fn public_identity(&self) -> DevicePublicIdentity {
        DevicePublicIdentity {
            device_id: self.device_id(),
            visual_fingerprint: self.visual_fingerprint(),
            signing_public: self.signing_public(),
            agreement_public: self.agreement_public(),
        }
    }

    /// Signs an arbitrary message using the `Ed25519` private key, returning a 64-byte signature.
    #[must_use]
    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.signing_key.sign(message).to_bytes()
    }

    /// Verifies a 64-byte `Ed25519` signature against a 32-byte public key and message.
    ///
    /// # Errors
    /// Returns `UMHError::Security` if the public key is malformed or signature verification fails.
    pub fn verify(
        public_key_bytes: &[u8; 32],
        message: &[u8],
        signature_bytes: &[u8; 64],
    ) -> Result<(), UMHError> {
        let verifying_key = VerifyingKey::from_bytes(public_key_bytes)
            .map_err(|e| UMHError::Crypto(format!("Invalid Ed25519 public key bytes: {e}")))?;

        let signature = ed25519_dalek::Signature::from_bytes(signature_bytes);

        verifying_key
            .verify_strict(message, &signature)
            .map_err(|e| UMHError::Crypto(format!("Ed25519 signature verification failed: {e}")))
    }

    /// Performs X25519 Diffie-Hellman key agreement against a peer's public key,
    /// returning the 32-byte shared secret.
    #[must_use]
    pub fn diffie_hellman(&self, peer_public_bytes: &[u8; 32]) -> [u8; 32] {
        let peer_public = X25519PublicKey::from(*peer_public_bytes);
        *self
            .agreement_secret
            .diffie_hellman(&peer_public)
            .as_bytes()
    }

    /// Securely exports private key bytes wrapped in zeroizing containers for storage.
    #[must_use]
    pub fn export_private_keys(&self) -> (Zeroizing<[u8; 32]>, Zeroizing<[u8; 32]>) {
        let signing_raw = Zeroizing::new(self.signing_key.to_bytes());
        let agreement_raw = Zeroizing::new(self.agreement_secret.to_bytes());
        (signing_raw, agreement_raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_keypair_generation_and_signatures() {
        let keypair = DeviceIdentityKeypair::generate();
        let pub_identity = keypair.public_identity();

        assert_eq!(pub_identity.signing_public, keypair.signing_public());
        assert_eq!(pub_identity.agreement_public, keypair.agreement_public());
        assert!(pub_identity.visual_fingerprint.starts_with("UMH-DEV-"));

        let message = b"Authenticate device pairing handshake 2026";
        let signature = keypair.sign(message);

        // Valid signature passes verification
        assert!(
            DeviceIdentityKeypair::verify(&keypair.signing_public(), message, &signature).is_ok()
        );

        // Tampered message fails verification
        let tampered_msg = b"Authenticate device pairing handshake 2027";
        assert!(
            DeviceIdentityKeypair::verify(&keypair.signing_public(), tampered_msg, &signature)
                .is_err()
        );

        // Other key fails verification
        let other_keypair = DeviceIdentityKeypair::generate();
        assert!(DeviceIdentityKeypair::verify(
            &other_keypair.signing_public(),
            message,
            &signature
        )
        .is_err());
    }

    #[test]
    fn test_diffie_hellman_shared_secret_agreement() {
        let alice = DeviceIdentityKeypair::generate();
        let bob = DeviceIdentityKeypair::generate();

        let alice_shared = alice.diffie_hellman(&bob.agreement_public());
        let bob_shared = bob.diffie_hellman(&alice.agreement_public());

        assert_eq!(alice_shared, bob_shared);
        assert_ne!(alice_shared, [0u8; 32]);
    }

    #[test]
    fn test_deterministic_seed_derivation() {
        let seed = [0x42u8; 32];
        let kp1 = DeviceIdentityKeypair::from_seed(&seed);
        let kp2 = DeviceIdentityKeypair::from_seed(&seed);

        assert_eq!(kp1.signing_public(), kp2.signing_public());
        assert_eq!(kp1.agreement_public(), kp2.agreement_public());
        assert_eq!(kp1.device_id(), kp2.device_id());
        assert_eq!(kp1.visual_fingerprint(), kp2.visual_fingerprint());
    }
}
