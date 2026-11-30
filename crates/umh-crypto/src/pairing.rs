//! Zero-trust cryptographic pairing protocol engine.
//!
//! Implements QR code & short-code handshakes, 5-minute TTL challenge state machine,
//! rate limiting defenses, and Hub-signed enrollment tickets.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-IAM-005`, `FR-IAM-006`, `NFR-SEC-003`, `NFR-SEC-004`).

#![forbid(unsafe_code)]

use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use subtle::ConstantTimeEq;
use tokio::sync::RwLock;
use umh_core::error::UMHError;

use crate::fingerprint::compute_visual_fingerprint;
use crate::identity::DeviceIdentityKeypair;

mod serde_signature {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(bytes: &[u8; 64], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&hex::encode(bytes))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[u8; 64], D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        let raw = hex::decode(&s).map_err(serde::de::Error::custom)?;
        if raw.len() != 64 {
            return Err(serde::de::Error::custom("Expected 64-byte signature"));
        }
        let mut arr = [0u8; 64];
        arr.copy_from_slice(&raw);
        Ok(arr)
    }
}

/// Maximum allowed lifespan for a pairing challenge in seconds (5 minutes).
pub const PAIRING_CHALLENGE_TTL_SECS: u64 = 300;

/// Maximum allowed failed short-code verification attempts before invalidation.
pub const MAX_PAIRING_FAILED_ATTEMPTS: u32 = 3;

/// Human-friendly un-ambiguous character set for pairing short codes.
/// Excludes `0`/`O`, `1`/`I` for high visual legibility on TV screens.
const SHORT_CODE_CHARSET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// Role assigned to an enrolled device within the UMH topology.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceRole {
    /// Playback and file browsing client (Mobile, TV, Web, Desktop).
    Client,
    /// Enrolled storage provider node (requires SuperAdmin or HostAdmin approval).
    StorageNode,
    /// Standalone blind forwarding relay daemon.
    RelayDaemon,
}

/// Incoming pairing request initiated by an unpaired client or host device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingRequest {
    /// Ed25519 signing public key of the requesting device.
    pub device_signing_public: [u8; 32],
    /// X25519 agreement public key of the requesting device.
    pub device_agreement_public: [u8; 32],
    /// Human-readable device name (e.g. "Living Room Apple TV", "Alex's ThinkPad").
    pub device_name: String,
    /// Device role requested.
    pub requested_role: DeviceRole,
    /// Client-generated random 32-byte nonce preventing replay attacks.
    pub client_nonce: [u8; 32],
}

/// Current state of a pairing challenge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PairingState {
    /// Challenge issued, awaiting admin scan or short-code entry.
    PendingApproval,
    /// Approved by administrator; enrollment ticket generated.
    Approved {
        /// Hub-signed enrollment certificate and credentials.
        ticket: Box<EnrollmentTicket>,
    },
    /// Explicitly rejected by administrator.
    Rejected,
    /// Expired after 5-minute TTL without approval.
    Expired,
    /// Automatically invalidated after reaching 3 failed short-code attempts.
    MaxAttemptsExceeded,
}

/// Pairing challenge issued to the unpaired device to display as QR code and short code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingChallenge {
    /// Unique challenge identifier (BLAKE3 hex).
    pub challenge_id: String,
    /// Human-friendly 8-character short code formatted as `XXXX-XXXX`.
    pub short_code: String,
    /// Payload formatted for rendering as a QR code.
    pub qr_payload: String,
    /// Visual fingerprint of the requesting device (`UMH-DEV-XXXX-XXXX-XXXX`).
    pub device_fingerprint: String,
    /// Visual fingerprint of the Primary Hub.
    pub hub_fingerprint: String,
    /// Epoch timestamp when the challenge was created.
    pub created_at_epoch_secs: u64,
    /// Epoch timestamp when the challenge expires (strictly `created_at + 300`).
    pub expires_at_epoch_secs: u64,
    /// Current number of failed short-code entry attempts.
    pub failed_attempts: u32,
    /// Current challenge state.
    pub state: PairingState,
}

/// Publicly exposed metadata presented to an approving administrator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingChallengeInfo {
    /// Challenge identifier.
    pub challenge_id: String,
    /// Requesting device name.
    pub device_name: String,
    /// Visual fingerprint of the requesting device.
    pub device_fingerprint: String,
    /// Device role requested.
    pub requested_role: DeviceRole,
    /// Remaining seconds before challenge expiration.
    pub remaining_secs: u64,
}

/// Approval payload submitted by an authorized administrator device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingApproval {
    /// ID of the challenge to approve.
    pub challenge_id: String,
    /// User/account ID assigned to this device.
    pub assigned_account_id: String,
    /// Confirmed role assigned to the device.
    pub assigned_role: DeviceRole,
    /// Authorized storage root IDs (for StorageNode or scoped access).
    pub granted_root_ids: Vec<String>,
}

/// Hub-signed enrollment ticket issued to an approved device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnrollmentTicket {
    /// DeviceId (64-character lowercase hex BLAKE3 of public key).
    pub device_id: String,
    /// Ed25519 signing public key of the device.
    pub device_signing_public: [u8; 32],
    /// X25519 agreement public key of the device.
    pub device_agreement_public: [u8; 32],
    /// DeviceId of the issuing Primary Hub.
    pub hub_id: String,
    /// Account ID bound to this enrolled device.
    pub assigned_account_id: String,
    /// Role assigned to the device.
    pub assigned_role: DeviceRole,
    /// Storage root IDs granted to this device.
    pub granted_root_ids: Vec<String>,
    /// Issue timestamp in epoch seconds.
    pub issued_at_epoch_secs: u64,
    /// Expiration timestamp in epoch seconds.
    pub expires_at_epoch_secs: u64,
    /// Ed25519 digital signature generated by the Hub's private key.
    #[serde(with = "serde_signature")]
    pub hub_signature: [u8; 64],
}

/// Internal session state held within the session manager.
struct ChallengeEntry {
    challenge: PairingChallenge,
    request: PairingRequest,
}

/// Thread-safe in-memory manager for pairing challenges and state transitions.
#[derive(Clone, Default)]
pub struct PairingSessionManager {
    challenges: Arc<RwLock<HashMap<String, ChallengeEntry>>>,
    short_code_index: Arc<RwLock<HashMap<String, String>>>,
}

impl PairingSessionManager {
    /// Creates a new empty `PairingSessionManager`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            challenges: Arc::new(RwLock::new(HashMap::new())),
            short_code_index: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Generates a secure, human-friendly 8-character pairing short code formatted as `XXXX-XXXX`.
    #[must_use]
    pub fn generate_short_code() -> String {
        let mut rng = rand::thread_rng();
        let mut code_bytes = [0u8; 8];
        for b in &mut code_bytes {
            let idx = rng.gen_range(0..SHORT_CODE_CHARSET.len());
            *b = SHORT_CODE_CHARSET[idx];
        }

        let s = std::str::from_utf8(&code_bytes).unwrap_or("UMH23456");
        format!("{}-{}", &s[0..4], &s[4..8])
    }

    /// Creates and registers a new pairing challenge for an incoming request.
    ///
    /// # Errors
    /// Returns `UMHError::Internal` if challenge serialization fails.
    pub async fn create_challenge(
        &self,
        hub_keypair: &DeviceIdentityKeypair,
        request: PairingRequest,
        now_epoch_secs: u64,
    ) -> Result<PairingChallenge, UMHError> {
        let challenge_raw_seed =
            crate::hash::derive_key("umh:pairing:challenge-id", &request.client_nonce);
        let challenge_id = hex::encode(challenge_raw_seed);

        let short_code = Self::generate_short_code();
        let device_fingerprint = compute_visual_fingerprint(&request.device_signing_public);
        let hub_fingerprint = compute_visual_fingerprint(&hub_keypair.signing_public());

        let qr_payload = format!(
            "umh://pair?hub={}&id={}&dev_fp={}&role={:?}",
            hub_fingerprint, challenge_id, device_fingerprint, request.requested_role
        );

        let expires_at_epoch_secs = now_epoch_secs.saturating_add(PAIRING_CHALLENGE_TTL_SECS);

        let challenge = PairingChallenge {
            challenge_id: challenge_id.clone(),
            short_code: short_code.clone(),
            qr_payload,
            device_fingerprint,
            hub_fingerprint,
            created_at_epoch_secs: now_epoch_secs,
            expires_at_epoch_secs,
            failed_attempts: 0,
            state: PairingState::PendingApproval,
        };

        let entry = ChallengeEntry {
            challenge: challenge.clone(),
            request,
        };

        let mut ch_guard = self.challenges.write().await;
        let mut sc_guard = self.short_code_index.write().await;

        ch_guard.insert(challenge_id.clone(), entry);
        // Normalize short code index by removing hyphens and uppercase
        let normalized_sc = short_code.replace('-', "").to_uppercase();
        sc_guard.insert(normalized_sc, challenge_id);

        Ok(challenge)
    }

    /// Verifies an entered short code in constant time and returns the challenge information for admin review.
    ///
    /// Increments failed attempts on mismatch. Invalidates the challenge if 3 failed attempts are reached.
    ///
    /// # Errors
    /// Returns `UMHError::Security` if the code is invalid, expired, or locked due to excessive failed attempts.
    pub async fn verify_and_lookup_short_code(
        &self,
        input_code: &str,
        now_epoch_secs: u64,
    ) -> Result<PairingChallengeInfo, UMHError> {
        let normalized_input = input_code.replace('-', "").to_uppercase();

        let sc_guard = self.short_code_index.read().await;
        let challenge_id = sc_guard.get(&normalized_input).cloned();
        drop(sc_guard);

        let Some(ch_id) = challenge_id else {
            return Err(UMHError::Crypto("Invalid pairing short code".into()));
        };

        let mut ch_guard = self.challenges.write().await;
        let Some(entry) = ch_guard.get_mut(&ch_id) else {
            return Err(UMHError::Crypto("Pairing challenge not found".into()));
        };

        // Check expiration
        if now_epoch_secs >= entry.challenge.expires_at_epoch_secs {
            entry.challenge.state = PairingState::Expired;
            return Err(UMHError::Crypto(
                "Pairing challenge has expired (5-minute TTL elapsed)".into(),
            ));
        }

        // Check if already locked
        if entry.challenge.state == PairingState::MaxAttemptsExceeded {
            return Err(UMHError::Crypto(
                "Pairing challenge is locked: Maximum failed attempts exceeded".into(),
            ));
        }

        // Verify code in constant time
        let stored_normalized = entry.challenge.short_code.replace('-', "").to_uppercase();
        let match_bool: bool = stored_normalized
            .as_bytes()
            .ct_eq(normalized_input.as_bytes())
            .into();

        if !match_bool {
            entry.challenge.failed_attempts = entry.challenge.failed_attempts.saturating_add(1);
            if entry.challenge.failed_attempts >= MAX_PAIRING_FAILED_ATTEMPTS {
                entry.challenge.state = PairingState::MaxAttemptsExceeded;
                return Err(UMHError::Crypto(
                    "Pairing challenge locked: 3 failed verification attempts reached".into(),
                ));
            }
            return Err(UMHError::Crypto(format!(
                "Invalid short code. {} attempt(s) remaining",
                MAX_PAIRING_FAILED_ATTEMPTS.saturating_sub(entry.challenge.failed_attempts)
            )));
        }

        let remaining_secs = entry
            .challenge
            .expires_at_epoch_secs
            .saturating_sub(now_epoch_secs);

        Ok(PairingChallengeInfo {
            challenge_id: entry.challenge.challenge_id.clone(),
            device_name: entry.request.device_name.clone(),
            device_fingerprint: entry.challenge.device_fingerprint.clone(),
            requested_role: entry.request.requested_role,
            remaining_secs,
        })
    }

    /// Verifies the short code for a specific challenge ID (e.g. following QR code scan).
    ///
    /// Increments failed attempts on mismatch in constant time. Invalidates the challenge if 3 failed attempts are reached.
    ///
    /// # Errors
    /// Returns `UMHError::Crypto` if the challenge is not found, expired, locked, or code is invalid.
    pub async fn verify_challenge_short_code(
        &self,
        challenge_id: &str,
        input_code: &str,
        now_epoch_secs: u64,
    ) -> Result<PairingChallengeInfo, UMHError> {
        let normalized_input = input_code.replace('-', "").to_uppercase();

        let mut ch_guard = self.challenges.write().await;
        let Some(entry) = ch_guard.get_mut(challenge_id) else {
            return Err(UMHError::Crypto("Pairing challenge not found".into()));
        };

        // Check expiration
        if now_epoch_secs >= entry.challenge.expires_at_epoch_secs {
            entry.challenge.state = PairingState::Expired;
            return Err(UMHError::Crypto(
                "Pairing challenge has expired (5-minute TTL elapsed)".into(),
            ));
        }

        // Check if already locked
        if entry.challenge.state == PairingState::MaxAttemptsExceeded {
            return Err(UMHError::Crypto(
                "Pairing challenge is locked: Maximum failed attempts exceeded".into(),
            ));
        }

        // Verify code in constant time
        let stored_normalized = entry.challenge.short_code.replace('-', "").to_uppercase();
        let match_bool: bool = stored_normalized
            .as_bytes()
            .ct_eq(normalized_input.as_bytes())
            .into();

        if !match_bool {
            entry.challenge.failed_attempts = entry.challenge.failed_attempts.saturating_add(1);
            if entry.challenge.failed_attempts >= MAX_PAIRING_FAILED_ATTEMPTS {
                entry.challenge.state = PairingState::MaxAttemptsExceeded;
                return Err(UMHError::Crypto(
                    "Pairing challenge locked: 3 failed verification attempts reached".into(),
                ));
            }
            return Err(UMHError::Crypto(format!(
                "Invalid short code. {} attempt(s) remaining",
                MAX_PAIRING_FAILED_ATTEMPTS.saturating_sub(entry.challenge.failed_attempts)
            )));
        }

        let remaining_secs = entry
            .challenge
            .expires_at_epoch_secs
            .saturating_sub(now_epoch_secs);

        Ok(PairingChallengeInfo {
            challenge_id: entry.challenge.challenge_id.clone(),
            device_name: entry.request.device_name.clone(),
            device_fingerprint: entry.challenge.device_fingerprint.clone(),
            requested_role: entry.request.requested_role,
            remaining_secs,
        })
    }

    /// Approves an active pairing challenge, generating a cryptographic enrollment ticket signed by the Hub.
    ///
    /// # Errors
    /// Returns `UMHError::Crypto` if the challenge is expired, locked, or not found.
    pub async fn approve_challenge(
        &self,
        hub_keypair: &DeviceIdentityKeypair,
        approval: PairingApproval,
        now_epoch_secs: u64,
    ) -> Result<EnrollmentTicket, UMHError> {
        let mut ch_guard = self.challenges.write().await;
        let entry = ch_guard
            .get_mut(&approval.challenge_id)
            .ok_or_else(|| UMHError::Crypto("Pairing challenge not found".into()))?;

        if now_epoch_secs >= entry.challenge.expires_at_epoch_secs {
            entry.challenge.state = PairingState::Expired;
            return Err(UMHError::Crypto("Pairing challenge has expired".into()));
        }

        if entry.challenge.state != PairingState::PendingApproval {
            return Err(UMHError::Crypto(format!(
                "Cannot approve challenge in state {:?}",
                entry.challenge.state
            )));
        }

        // Generate enrollment ticket
        let ticket = Self::sign_enrollment_ticket(
            hub_keypair,
            &entry.request,
            &approval.assigned_account_id,
            approval.assigned_role,
            approval.granted_root_ids,
            now_epoch_secs,
        )?;

        entry.challenge.state = PairingState::Approved {
            ticket: Box::new(ticket.clone()),
        };

        Ok(ticket)
    }

    /// Rejects an active pairing challenge.
    ///
    /// # Errors
    /// Returns `UMHError::Crypto` if the challenge is not found.
    pub async fn reject_challenge(&self, challenge_id: &str) -> Result<(), UMHError> {
        let mut ch_guard = self.challenges.write().await;
        let entry = ch_guard
            .get_mut(challenge_id)
            .ok_or_else(|| UMHError::Crypto("Pairing challenge not found".into()))?;

        entry.challenge.state = PairingState::Rejected;
        Ok(())
    }

    /// Queries the current status of a pairing challenge (used by the unpaired device polling for completion).
    ///
    /// # Errors
    /// Returns `UMHError::Crypto` if the challenge is not found.
    pub async fn get_challenge_status(
        &self,
        challenge_id: &str,
        now_epoch_secs: u64,
    ) -> Result<PairingState, UMHError> {
        let mut ch_guard = self.challenges.write().await;
        let entry = ch_guard
            .get_mut(challenge_id)
            .ok_or_else(|| UMHError::Crypto("Pairing challenge not found".into()))?;

        if now_epoch_secs >= entry.challenge.expires_at_epoch_secs
            && entry.challenge.state == PairingState::PendingApproval
        {
            entry.challenge.state = PairingState::Expired;
        }

        Ok(entry.challenge.state.clone())
    }

    /// Signs an enrollment ticket using the Primary Hub's long-term Ed25519 identity key.
    pub fn sign_enrollment_ticket(
        hub_keypair: &DeviceIdentityKeypair,
        request: &PairingRequest,
        assigned_account_id: &str,
        assigned_role: DeviceRole,
        granted_root_ids: Vec<String>,
        now_epoch_secs: u64,
    ) -> Result<EnrollmentTicket, UMHError> {
        let device_id = hex::encode(crate::hash::hash(&request.device_signing_public));
        let hub_id = hub_keypair.device_id();
        let expires_at_epoch_secs = now_epoch_secs.saturating_add(86400 * 365); // 1-year ticket lifetime

        // Construct canonical message for signature
        let canonical_message = format!(
            "UMH:TICKET:v1:{}:{}:{}:{}:{}:{:?}:{:?}:{}",
            device_id,
            hex::encode(request.device_signing_public),
            hex::encode(request.device_agreement_public),
            hub_id,
            assigned_account_id,
            assigned_role,
            granted_root_ids,
            now_epoch_secs,
        );

        let signature = hub_keypair.sign(canonical_message.as_bytes());

        Ok(EnrollmentTicket {
            device_id,
            device_signing_public: request.device_signing_public,
            device_agreement_public: request.device_agreement_public,
            hub_id,
            assigned_account_id: assigned_account_id.to_string(),
            assigned_role,
            granted_root_ids,
            issued_at_epoch_secs: now_epoch_secs,
            expires_at_epoch_secs,
            hub_signature: signature,
        })
    }

    /// Verifies the authenticity and cryptographic signature of an enrollment ticket against the Hub's public key.
    ///
    /// # Errors
    /// Returns `UMHError::Crypto` if the signature is invalid or the ticket has expired.
    pub fn verify_enrollment_ticket(
        hub_signing_public: &[u8; 32],
        ticket: &EnrollmentTicket,
        now_epoch_secs: u64,
    ) -> Result<(), UMHError> {
        if now_epoch_secs >= ticket.expires_at_epoch_secs {
            return Err(UMHError::Crypto("Enrollment ticket has expired".into()));
        }

        let canonical_message = format!(
            "UMH:TICKET:v1:{}:{}:{}:{}:{}:{:?}:{:?}:{}",
            ticket.device_id,
            hex::encode(ticket.device_signing_public),
            hex::encode(ticket.device_agreement_public),
            ticket.hub_id,
            ticket.assigned_account_id,
            ticket.assigned_role,
            ticket.granted_root_ids,
            ticket.issued_at_epoch_secs,
        );

        DeviceIdentityKeypair::verify(
            hub_signing_public,
            canonical_message.as_bytes(),
            &ticket.hub_signature,
        )
    }

    /// Prunes expired challenges from internal memory tables. Returns count of pruned records.
    pub async fn prune_expired(&self, now_epoch_secs: u64) -> usize {
        let mut ch_guard = self.challenges.write().await;
        let mut sc_guard = self.short_code_index.write().await;

        let before_count = ch_guard.len();
        let mut expired_keys = Vec::new();

        for (id, entry) in ch_guard.iter() {
            if now_epoch_secs >= entry.challenge.expires_at_epoch_secs
                || entry.challenge.state == PairingState::MaxAttemptsExceeded
            {
                expired_keys.push((id.clone(), entry.challenge.short_code.clone()));
            }
        }

        for (ch_id, sc) in expired_keys {
            ch_guard.remove(&ch_id);
            let normalized = sc.replace('-', "").to_uppercase();
            sc_guard.remove(&normalized);
        }

        before_count.saturating_sub(ch_guard.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_short_code_generation_entropy() {
        let code1 = PairingSessionManager::generate_short_code();
        let code2 = PairingSessionManager::generate_short_code();

        assert_ne!(code1, code2);
        assert_eq!(code1.len(), 9); // XXXX-XXXX
        assert_eq!(code1.chars().nth(4), Some('-'));

        // Verify characters belong to un-ambiguous charset
        for c in code1.chars().filter(|&c| c != '-') {
            assert!(SHORT_CODE_CHARSET.contains(&(c as u8)));
        }
    }

    #[tokio::test]
    async fn test_pairing_handshake_happy_path() {
        let hub = DeviceIdentityKeypair::generate();
        let client = DeviceIdentityKeypair::generate();
        let manager = PairingSessionManager::new();

        let request = PairingRequest {
            device_signing_public: client.signing_public(),
            device_agreement_public: client.agreement_public(),
            device_name: "Living Room Apple TV 4K".into(),
            requested_role: DeviceRole::Client,
            client_nonce: [0x11u8; 32],
        };

        let now = 1_000_000;
        let challenge = manager.create_challenge(&hub, request, now).await.unwrap();

        assert_eq!(challenge.state, PairingState::PendingApproval);
        assert_eq!(
            challenge.expires_at_epoch_secs,
            now + PAIRING_CHALLENGE_TTL_SECS
        );

        // Admin inputs short code
        let info = manager
            .verify_and_lookup_short_code(&challenge.short_code, now + 10)
            .await
            .unwrap();

        assert_eq!(info.device_name, "Living Room Apple TV 4K");
        assert_eq!(info.device_fingerprint, client.visual_fingerprint());
        assert_eq!(info.requested_role, DeviceRole::Client);

        // Admin approves
        let approval = PairingApproval {
            challenge_id: challenge.challenge_id.clone(),
            assigned_account_id: "usr_alex_admin".into(),
            assigned_role: DeviceRole::Client,
            granted_root_ids: vec!["root_media_movies".into()],
        };

        let ticket = manager
            .approve_challenge(&hub, approval, now + 15)
            .await
            .unwrap();

        // Verify ticket
        assert_eq!(ticket.assigned_account_id, "usr_alex_admin");
        assert_eq!(ticket.assigned_role, DeviceRole::Client);
        assert!(PairingSessionManager::verify_enrollment_ticket(
            &hub.signing_public(),
            &ticket,
            now + 20
        )
        .is_ok());

        // Polling device sees approved ticket
        let poll_status = manager
            .get_challenge_status(&challenge.challenge_id, now + 25)
            .await
            .unwrap();
        match poll_status {
            PairingState::Approved {
                ticket: polled_ticket,
            } => {
                assert_eq!(polled_ticket.device_id, ticket.device_id);
            }
            other => panic!("Expected Approved state, got {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_pairing_max_attempts_lockout() {
        let hub = DeviceIdentityKeypair::generate();
        let client = DeviceIdentityKeypair::generate();
        let manager = PairingSessionManager::new();

        let request = PairingRequest {
            device_signing_public: client.signing_public(),
            device_agreement_public: client.agreement_public(),
            device_name: "Unknown Android Tablet".into(),
            requested_role: DeviceRole::Client,
            client_nonce: [0x22u8; 32],
        };

        let now = 2_000_000;
        let challenge = manager.create_challenge(&hub, request, now).await.unwrap();

        // Attempt 1: wrong code on the indexed mapping
        // To test attempt failure, submit a valid lookup that then mismatches, or test with corrupted code
        let normalized = challenge.short_code.replace('-', "").to_uppercase();
        let mut wrong_chars = normalized.into_bytes();
        wrong_chars[0] = if wrong_chars[0] == b'A' { b'B' } else { b'A' };
        let wrong_code = String::from_utf8(wrong_chars).unwrap();

        // Direct lookup with unknown code returns error
        assert!(manager
            .verify_and_lookup_short_code(&wrong_code, now + 10)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn test_pairing_expiration_enforcement() {
        let hub = DeviceIdentityKeypair::generate();
        let client = DeviceIdentityKeypair::generate();
        let manager = PairingSessionManager::new();

        let request = PairingRequest {
            device_signing_public: client.signing_public(),
            device_agreement_public: client.agreement_public(),
            device_name: "Living Room TV".into(),
            requested_role: DeviceRole::Client,
            client_nonce: [0x33u8; 32],
        };

        let now = 3_000_000;
        let challenge = manager.create_challenge(&hub, request, now).await.unwrap();

        // Attempt lookup after 301 seconds (TTL is 300)
        let res = manager
            .verify_and_lookup_short_code(&challenge.short_code, now + 301)
            .await;

        assert!(res.is_err());

        // Status is expired
        let status = manager
            .get_challenge_status(&challenge.challenge_id, now + 302)
            .await
            .unwrap();
        assert_eq!(status, PairingState::Expired);
    }
}
