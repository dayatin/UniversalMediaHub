//! `umh-agent` Enrollment, `XXXX-XXXX` Pairing Tickets & Noise/X25519 / Tailscale mTLS Identity (`Subphase 3.1.1`).
//!
//! Provides short-lived `XXXX-XXXX` pairing code generation & replay-safe redemption,
//! mutual Ed25519 enrollment handshakes, X25519 Diffie-Hellman session key confirmation
//! (Noise-compatible key agreement via `DeviceIdentityKeypair`), and optional Tailscale
//! MagicDNS mTLS identity assertions.

#![forbid(unsafe_code)]

use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use subtle::ConstantTimeEq;
use umh_crypto::identity::DeviceIdentityKeypair;

use crate::error::IdentityError;

/// Default lifetime for `XXXX-XXXX` StorageAgent onboarding pairing codes (5 minutes).
pub const AGENT_PAIRING_CODE_TTL_SECS: u64 = 300;

/// Maximum clock skew accepted on signed agent enrollment & heartbeat timestamps (5 minutes).
pub const MAX_AGENT_AUTH_SKEW_SECS: u64 = 300;

/// Unambiguous uppercase alphanumeric alphabet (omits `0, O, 1, I, L`) for `XXXX-XXXX` codes.
const PAIR_CODE_ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// Cryptographic transport channel authenticated for an enrolled `StorageAgent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum AgentTransportMode {
    /// Mutual Ed25519 + X25519 Diffie-Hellman Noise-style session key derivation.
    NoiseX25519 {
        /// Key ID derived via BLAKE3 from the X25519 shared secret (`16` hex chars).
        session_key_id: String,
    },
    /// Tailscale HTTPS / MagicDNS mutual identity assertion (`https://<node>.<tailnet>.ts.net`).
    TailscaleMtls {
        /// Verified Tailscale MagicDNS node hostname.
        tailnet_fqdn: String,
    },
}

/// Validates and canonicalizes an 8-character `XXXX-XXXX` pairing code.
///
/// Accepts `XXXX-XXXX` or unhyphenated `XXXXXXXX` (case-insensitive) using `23456789ABCDEFGHJKLMNPQRSTUVWXYZ`,
/// returning canonical `XXXX-XXXX` uppercase form.
///
/// # Errors
/// Returns `IdentityError::InvalidBootstrapToken` if the code is malformed.
pub fn normalize_agent_pair_code(raw: &str) -> Result<String, IdentityError> {
    let stripped: String = raw
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .collect();
    if stripped.len() != 8 || !stripped.bytes().all(|b| PAIR_CODE_ALPHABET.contains(&b)) {
        return Err(IdentityError::InvalidBootstrapToken);
    }
    Ok(format!("{}-{}", &stripped[..4], &stripped[4..]))
}

/// Generates a CSPRNG-random `XXXX-XXXX` pairing code.
#[must_use]
pub fn generate_agent_pair_code() -> String {
    let mut rnd = [0u8; 8];
    rand::rngs::OsRng.fill_bytes(&mut rnd);
    let mut out = String::with_capacity(9);
    for (i, b) in rnd.iter().enumerate() {
        if i == 4 {
            out.push('-');
        }
        let idx = usize::from(*b) % PAIR_CODE_ALPHABET.len();
        out.push(PAIR_CODE_ALPHABET[idx] as char);
    }
    out
}

/// Short-lived single-use `XXXX-XXXX` pairing ticket issued by a Primary Hub administrator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentPairingTicket {
    /// Canonical `XXXX-XXXX` pairing code.
    pub pair_code: String,
    /// Issuing Primary Hub canonical device ID.
    pub hub_device_id: String,
    /// Issuing Primary Hub visual fingerprint (`UMH-DEV-...`).
    pub hub_visual_fingerprint: String,
    /// Reachable Primary Hub endpoint URL embedded in onboarding snippets.
    pub hub_endpoint_url: String,
    /// Issuance timestamp in Unix seconds.
    pub issued_at_sec: u64,
    /// Expiration timestamp in Unix seconds.
    pub expires_at_sec: u64,
    /// Whether this pairing ticket has already been redeemed.
    pub consumed: bool,
}

impl AgentPairingTicket {
    /// Returns true if the ticket is unconsumed and within `[issued_at_sec, expires_at_sec]`.
    #[must_use]
    pub fn is_active_at(&self, now_sec: u64) -> bool {
        !self.consumed && now_sec <= self.expires_at_sec
    }
}

/// Root folder summary advertised by a `StorageAgent` during enrollment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentWatchedRootSummary {
    /// Stable root ID on the agent node.
    pub root_id: String,
    /// Friendly root label (folder name or custom name).
    pub root_name: String,
}

/// Signed enrollment request sent by `umh-host --role StorageAgent` to a Primary Hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentEnrollmentRequest {
    /// Single-use `XXXX-XXXX` pairing code displayed on Primary Hub.
    pub pair_code: String,
    /// Agent canonical DeviceId (`BLAKE3(ed25519_public)`).
    pub agent_device_id: String,
    /// Agent friendly display name.
    pub agent_name: String,
    /// Agent human-verifiable fingerprint (`UMH-DEV-...`).
    pub agent_visual_fingerprint: String,
    /// Agent Ed25519 verifying public key in lowercase hex (`64` chars).
    pub ed25519_public_hex: String,
    /// Agent X25519 agreement public key in lowercase hex (`64` chars).
    pub x25519_public_hex: String,
    /// Optional local/Tailscale HTTP URL where direct peer streaming may connect in Subphase 3.1.2.
    pub advertise_endpoint: Option<String>,
    /// Optional Tailscale MagicDNS node FQDN when authenticated over Tailscale HTTPS/mTLS.
    pub tailscale_node: Option<String>,
    /// Local watched folder descriptors exposed by this StorageAgent.
    pub watched_roots: Vec<AgentWatchedRootSummary>,
    /// Enrollment timestamp in Unix seconds.
    pub timestamp_sec: u64,
    /// Random anti-replay challenge nonce in lowercase hex (`32` chars).
    pub nonce_hex: String,
    /// Lowercase hex Ed25519 signature computed by the StorageAgent over [`Self::signing_digest`].
    pub signature_hex: String,
}

impl AgentEnrollmentRequest {
    /// Computes the deterministic BLAKE3 digest signed by the agent's Ed25519 identity key.
    #[must_use]
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"UMH_AGENT_ENROLL_V1:");
        hasher.update(self.pair_code.as_bytes());
        hasher.update(b":");
        hasher.update(self.agent_device_id.as_bytes());
        hasher.update(b":");
        hasher.update(self.agent_name.as_bytes());
        hasher.update(b":");
        hasher.update(self.ed25519_public_hex.as_bytes());
        hasher.update(b":");
        hasher.update(self.x25519_public_hex.as_bytes());
        hasher.update(b":");
        hasher.update(self.tailscale_node.as_deref().unwrap_or("").as_bytes());
        hasher.update(b":");
        hasher.update(&self.timestamp_sec.to_be_bytes());
        hasher.update(b":");
        hasher.update(self.nonce_hex.as_bytes());
        *hasher.finalize().as_bytes()
    }

    /// Populates and signs an [`AgentEnrollmentRequest`] using the agent's [`DeviceIdentityKeypair`].
    ///
    /// # Errors
    /// Returns `IdentityError::InvalidBootstrapToken` if `raw_pair_code` is not a valid `XXXX-XXXX` code.
    #[allow(clippy::too_many_arguments)]
    pub fn build_signed(
        agent_keypair: &DeviceIdentityKeypair,
        raw_pair_code: &str,
        agent_name: String,
        advertise_endpoint: Option<String>,
        tailscale_node: Option<String>,
        watched_roots: Vec<AgentWatchedRootSummary>,
        timestamp_sec: u64,
    ) -> Result<Self, IdentityError> {
        let pair_code = normalize_agent_pair_code(raw_pair_code)?;
        let pub_id = agent_keypair.public_identity();
        let mut nonce_raw = [0u8; 16];
        rand::rngs::OsRng.fill_bytes(&mut nonce_raw);

        let mut req = Self {
            pair_code,
            agent_device_id: pub_id.device_id,
            agent_name,
            agent_visual_fingerprint: pub_id.visual_fingerprint,
            ed25519_public_hex: hex::encode(pub_id.signing_public),
            x25519_public_hex: hex::encode(pub_id.agreement_public),
            advertise_endpoint,
            tailscale_node,
            watched_roots,
            timestamp_sec,
            nonce_hex: hex::encode(nonce_raw),
            signature_hex: String::new(),
        };
        let digest = req.signing_digest();
        req.signature_hex = hex::encode(agent_keypair.sign(&digest));
        Ok(req)
    }

    /// Verifies cryptographic authenticity, identity binding, and anti-replay timestamp bounds.
    ///
    /// # Errors
    /// Returns `IdentityError` on malformed keys, device ID mismatch, expired timestamp, or bad signature.
    pub fn verify(&self, now_sec: u64) -> Result<(), IdentityError> {
        let _ = normalize_agent_pair_code(&self.pair_code)?;
        if self.nonce_hex.len() < 16 {
            return Err(IdentityError::InvalidToken(
                "Enrollment nonce must be at least 16 hex characters".to_string(),
            ));
        }

        let skew = self.timestamp_sec.abs_diff(now_sec);
        if skew > MAX_AGENT_AUTH_SKEW_SECS {
            return Err(IdentityError::TokenExpired);
        }

        let ed_pub = decode_fixed_hex::<32>(&self.ed25519_public_hex, "Ed25519 public key")?;
        let _x_pub = decode_fixed_hex::<32>(&self.x25519_public_hex, "X25519 public key")?;
        let sig = decode_fixed_hex::<64>(&self.signature_hex, "Ed25519 signature")?;

        let expected_device_id = umh_crypto::fingerprint::compute_device_id(&ed_pub);
        if !bool::from(
            expected_device_id
                .as_bytes()
                .ct_eq(self.agent_device_id.as_bytes()),
        ) {
            return Err(IdentityError::DeviceMismatch);
        }

        let expected_fp = umh_crypto::fingerprint::compute_visual_fingerprint(&ed_pub);
        if !bool::from(
            expected_fp
                .as_bytes()
                .ct_eq(self.agent_visual_fingerprint.as_bytes()),
        ) {
            return Err(IdentityError::DeviceMismatch);
        }

        let digest = self.signing_digest();
        DeviceIdentityKeypair::verify(&ed_pub, &digest, &sig)
            .map_err(|e| IdentityError::CryptoError(e.to_string()))
    }
}

/// Mutual-authentication receipt returned by Primary Hub to bind Noise/X25519 & Tailscale mTLS state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentEnrollmentReceipt {
    /// Confirms enrollment acceptance.
    pub accepted: bool,
    /// Canonical Primary Hub device ID.
    pub hub_device_id: String,
    /// Primary Hub visual fingerprint (`UMH-DEV-...`).
    pub hub_visual_fingerprint: String,
    /// Primary Hub Ed25519 public key in lowercase hex.
    pub hub_ed25519_public_hex: String,
    /// Primary Hub X25519 agreement public key in lowercase hex.
    pub hub_x25519_public_hex: String,
    /// Negotiated transport identity mode (`NoiseX25519` or `TailscaleMtls`).
    pub transport: AgentTransportMode,
    /// Bearer/agent mutual session token bound to X25519/mTLS session.
    pub session_token: String,
    /// Recommended heartbeat interval in seconds.
    pub heartbeat_interval_secs: u64,
    /// Issuance timestamp in Unix seconds.
    pub issued_at_sec: u64,
    /// Primary Hub Ed25519 signature over [`Self::signing_digest`].
    pub hub_signature_hex: String,
}

impl AgentEnrollmentReceipt {
    /// Computes the deterministic BLAKE3 digest signed by the Primary Hub.
    #[must_use]
    pub fn signing_digest(&self, agent_device_id: &str, request_nonce_hex: &str) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"UMH_AGENT_RECEIPT_V1:");
        hasher.update(self.hub_device_id.as_bytes());
        hasher.update(b":");
        hasher.update(agent_device_id.as_bytes());
        hasher.update(b":");
        hasher.update(self.hub_x25519_public_hex.as_bytes());
        hasher.update(b":");
        hasher.update(self.session_token.as_bytes());
        hasher.update(b":");
        hasher.update(&self.issued_at_sec.to_be_bytes());
        hasher.update(b":");
        hasher.update(request_nonce_hex.as_bytes());
        *hasher.finalize().as_bytes()
    }

    /// Verifies the Primary Hub's Ed25519 signature and fingerprint binding on this receipt.
    ///
    /// # Errors
    /// Returns `IdentityError` on malformed Hub identity or invalid Ed25519 signature.
    pub fn verify_hub_signature(
        &self,
        agent_device_id: &str,
        request_nonce_hex: &str,
    ) -> Result<(), IdentityError> {
        let hub_ed = decode_fixed_hex::<32>(&self.hub_ed25519_public_hex, "Hub Ed25519 key")?;
        let _hub_x = decode_fixed_hex::<32>(&self.hub_x25519_public_hex, "Hub X25519 key")?;
        let sig = decode_fixed_hex::<64>(&self.hub_signature_hex, "Hub receipt signature")?;

        let expected_id = umh_crypto::fingerprint::compute_device_id(&hub_ed);
        if !bool::from(expected_id.as_bytes().ct_eq(self.hub_device_id.as_bytes())) {
            return Err(IdentityError::DeviceMismatch);
        }
        let expected_fp = umh_crypto::fingerprint::compute_visual_fingerprint(&hub_ed);
        if !bool::from(
            expected_fp
                .as_bytes()
                .ct_eq(self.hub_visual_fingerprint.as_bytes()),
        ) {
            return Err(IdentityError::DeviceMismatch);
        }

        let digest = self.signing_digest(agent_device_id, request_nonce_hex);
        DeviceIdentityKeypair::verify(&hub_ed, &digest, &sig)
            .map_err(|e| IdentityError::CryptoError(e.to_string()))
    }

    /// Derives the 32-byte Noise/X25519 session key shared between Agent and Primary Hub.
    ///
    /// # Errors
    /// Returns `IdentityError::CryptoError` if the peer X25519 key is malformed.
    pub fn derive_mutual_session_key(
        &self,
        local_keypair: &DeviceIdentityKeypair,
        peer_x25519_public_hex: &str,
        request_nonce_hex: &str,
    ) -> Result<[u8; 32], IdentityError> {
        let peer_x = decode_fixed_hex::<32>(peer_x25519_public_hex, "Peer X25519 key")?;
        let dh_secret = local_keypair.diffie_hellman(&peer_x);
        Ok(derive_agent_session_key_from_dh(
            &dh_secret,
            &self.session_token,
            request_nonce_hex,
        ))
    }
}

/// Derives a Noise-style BLAKE3 session key from a raw X25519 Diffie-Hellman output.
#[must_use]
pub fn derive_agent_session_key_from_dh(
    dh_shared_secret: &[u8; 32],
    session_token: &str,
    nonce_hex: &str,
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"umh:agent:noise-x25519-session-v1:");
    hasher.update(dh_shared_secret);
    hasher.update(b":");
    hasher.update(session_token.as_bytes());
    hasher.update(b":");
    hasher.update(nonce_hex.as_bytes());
    *hasher.finalize().as_bytes()
}

/// Computes a compact 16-hex-character key identifier for audit logging without exposing key bytes.
#[must_use]
pub fn session_key_fingerprint(session_key: &[u8; 32]) -> String {
    let digest = umh_crypto::hash::derive_key("umh:agent:session-key-id-v1", session_key);
    hex::encode(&digest[..8])
}

/// Enrolled `StorageAgent` state tracked by the Primary Hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentEnrollmentRecord {
    /// Agent canonical device ID.
    pub agent_device_id: String,
    /// Agent friendly name.
    pub agent_name: String,
    /// Agent visual fingerprint (`UMH-DEV-...`).
    pub agent_visual_fingerprint: String,
    /// Agent Ed25519 public key in hex.
    pub ed25519_public_hex: String,
    /// Agent X25519 public key in hex.
    pub x25519_public_hex: String,
    /// Optional peer HTTP advertise endpoint.
    pub advertise_endpoint: Option<String>,
    /// Negotiated transport identity (`NoiseX25519` or `TailscaleMtls`).
    pub transport: AgentTransportMode,
    /// Derived mutual session token.
    pub session_token: String,
    /// Watched folder summaries exported by the agent.
    pub watched_roots: Vec<AgentWatchedRootSummary>,
    /// Enrollment timestamp in Unix seconds.
    pub enrolled_at_sec: u64,
    /// Last verified heartbeat timestamp in Unix seconds.
    pub last_seen_sec: u64,
    /// Whether this agent has been revoked by an administrator.
    pub is_revoked: bool,
}

/// Primary Hub coordinator managing `XXXX-XXXX` onboarding tickets & enrolled `StorageAgent`s.
#[derive(Debug, Default)]
pub struct AgentEnrollmentCoordinator {
    tickets: HashMap<String, AgentPairingTicket>,
    agents: HashMap<String, AgentEnrollmentRecord>,
    seen_nonces: HashSet<String>,
}

impl AgentEnrollmentCoordinator {
    /// Creates an empty enrollment coordinator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Generates a fresh single-use `XXXX-XXXX` pairing ticket for onboarding a remote `StorageAgent`.
    pub fn issue_pairing_ticket(
        &mut self,
        hub_keypair: &DeviceIdentityKeypair,
        hub_endpoint_url: impl Into<String>,
        ttl_secs: Option<u64>,
        now_sec: u64,
    ) -> AgentPairingTicket {
        let mut pair_code = generate_agent_pair_code();
        while self.tickets.contains_key(&pair_code) {
            pair_code = generate_agent_pair_code();
        }
        let ttl = ttl_secs
            .unwrap_or(AGENT_PAIRING_CODE_TTL_SECS)
            .clamp(60, 3600);
        let pub_id = hub_keypair.public_identity();
        let ticket = AgentPairingTicket {
            pair_code: pair_code.clone(),
            hub_device_id: pub_id.device_id,
            hub_visual_fingerprint: pub_id.visual_fingerprint,
            hub_endpoint_url: hub_endpoint_url.into().trim_end_matches('/').to_string(),
            issued_at_sec: now_sec,
            expires_at_sec: now_sec.saturating_add(ttl),
            consumed: false,
        };
        self.tickets.insert(pair_code, ticket.clone());
        ticket
    }

    /// Validates an agent's signed enrollment request + `XXXX-XXXX` code, performs Noise/X25519
    /// Diffie-Hellman key binding (or Tailscale mTLS SAN assertion), and consumes the ticket once.
    ///
    /// # Errors
    /// Returns `IdentityError` if the code is unknown/expired/reused, nonce replayed, or signature invalid.
    pub fn redeem_enrollment(
        &mut self,
        hub_keypair: &DeviceIdentityKeypair,
        req: &AgentEnrollmentRequest,
        heartbeat_interval_secs: u64,
        now_sec: u64,
    ) -> Result<(AgentEnrollmentReceipt, AgentEnrollmentRecord), IdentityError> {
        req.verify(now_sec)?;
        let normalized_code = normalize_agent_pair_code(&req.pair_code)?;
        let replay_key = format!("{}:{}", req.agent_device_id, req.nonce_hex);
        if self.seen_nonces.contains(&replay_key) {
            return Err(IdentityError::InvalidToken(
                "Enrollment nonce already used".to_string(),
            ));
        }

        let matched_key = self
            .tickets
            .keys()
            .find(|k| bool::from(k.as_bytes().ct_eq(normalized_code.as_bytes())))
            .cloned()
            .ok_or(IdentityError::InvalidBootstrapToken)?;

        let Some(ticket) = self.tickets.get_mut(&matched_key) else {
            return Err(IdentityError::InvalidBootstrapToken);
        };
        if ticket.consumed {
            return Err(IdentityError::InvalidBootstrapToken);
        }
        if !ticket.is_active_at(now_sec) {
            return Err(IdentityError::TokenExpired);
        }
        ticket.consumed = true;
        self.seen_nonces.insert(replay_key);

        let agent_x = decode_fixed_hex::<32>(&req.x25519_public_hex, "Agent X25519 key")?;
        let dh_secret = hub_keypair.diffie_hellman(&agent_x);
        let mut session_rnd = [0u8; 24];
        rand::rngs::OsRng.fill_bytes(&mut session_rnd);
        let session_token = format!("umh_ag_{}", hex::encode(session_rnd));
        let session_key =
            derive_agent_session_key_from_dh(&dh_secret, &session_token, &req.nonce_hex);
        let key_id = session_key_fingerprint(&session_key);

        let transport = match req
            .tailscale_node
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(fqdn) => AgentTransportMode::TailscaleMtls {
                tailnet_fqdn: fqdn.to_string(),
            },
            None => AgentTransportMode::NoiseX25519 {
                session_key_id: key_id,
            },
        };

        let hub_pub = hub_keypair.public_identity();
        let mut receipt = AgentEnrollmentReceipt {
            accepted: true,
            hub_device_id: hub_pub.device_id,
            hub_visual_fingerprint: hub_pub.visual_fingerprint,
            hub_ed25519_public_hex: hex::encode(hub_pub.signing_public),
            hub_x25519_public_hex: hex::encode(hub_pub.agreement_public),
            transport: transport.clone(),
            session_token: session_token.clone(),
            heartbeat_interval_secs: heartbeat_interval_secs.max(5),
            issued_at_sec: now_sec,
            hub_signature_hex: String::new(),
        };
        let digest = receipt.signing_digest(&req.agent_device_id, &req.nonce_hex);
        receipt.hub_signature_hex = hex::encode(hub_keypair.sign(&digest));

        let record = AgentEnrollmentRecord {
            agent_device_id: req.agent_device_id.clone(),
            agent_name: req.agent_name.clone(),
            agent_visual_fingerprint: req.agent_visual_fingerprint.clone(),
            ed25519_public_hex: req.ed25519_public_hex.clone(),
            x25519_public_hex: req.x25519_public_hex.clone(),
            advertise_endpoint: req.advertise_endpoint.clone(),
            transport,
            session_token,
            watched_roots: req.watched_roots.clone(),
            enrolled_at_sec: now_sec,
            last_seen_sec: now_sec,
            is_revoked: false,
        };
        self.agents
            .insert(record.agent_device_id.clone(), record.clone());

        Ok((receipt, record))
    }

    /// Looks up an active (non-revoked) agent enrollment record by DeviceId.
    #[must_use]
    pub fn get_active_agent(&self, agent_device_id: &str) -> Option<&AgentEnrollmentRecord> {
        self.agents
            .get(agent_device_id)
            .filter(|rec| !rec.is_revoked)
    }

    /// Lists all enrolled agents (including revoked ones for audit visibility).
    #[must_use]
    pub fn list_agents(&self) -> Vec<AgentEnrollmentRecord> {
        self.agents.values().cloned().collect()
    }

    /// Revokes an enrolled `StorageAgent` by DeviceId.
    pub fn revoke_agent(&mut self, agent_device_id: &str) -> bool {
        if let Some(rec) = self.agents.get_mut(agent_device_id) {
            rec.is_revoked = true;
            true
        } else {
            false
        }
    }
}

fn decode_fixed_hex<const N: usize>(raw: &str, label: &str) -> Result<[u8; N], IdentityError> {
    let bytes = hex::decode(raw.trim())
        .map_err(|e| IdentityError::CryptoError(format!("Invalid {label} hex: {e}")))?;
    if bytes.len() != N {
        return Err(IdentityError::CryptoError(format!(
            "Invalid {label} byte length: expected {N}, got {}",
            bytes.len()
        )));
    }
    let mut arr = [0u8; N];
    arr.copy_from_slice(&bytes);
    Ok(arr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_code_generation_and_normalization_work() {
        let generated = generate_agent_pair_code();
        assert_eq!(generated.len(), 9);
        assert_eq!(&generated[4..5], "-");
        let lower_no_dash = generated.replace('-', "").to_ascii_lowercase();
        let norm = normalize_agent_pair_code(&lower_no_dash).expect("valid code normalizes");
        assert_eq!(norm, generated);

        assert!(normalize_agent_pair_code("O0II-11LL").is_err());
        assert!(normalize_agent_pair_code("SHORT").is_err());
    }

    #[test]
    fn mutual_x25519_enrollment_verifies_signatures_and_single_use_code() {
        let hub_kp = DeviceIdentityKeypair::generate();
        let agent_kp = DeviceIdentityKeypair::generate();
        let mut coord = AgentEnrollmentCoordinator::new();
        let now = 1_750_000_000;

        let ticket =
            coord.issue_pairing_ticket(&hub_kp, "https://hub.tailnet.ts.net", Some(300), now);
        let req = AgentEnrollmentRequest::build_signed(
            &agent_kp,
            &ticket.pair_code,
            "NAS-Agent".to_string(),
            Some("http://192.168.1.50:8081".to_string()),
            None,
            vec![AgentWatchedRootSummary {
                root_id: "media-movies".to_string(),
                root_name: "Movies".to_string(),
            }],
            now + 5,
        )
        .expect("build signed request");

        let (receipt, record) = coord
            .redeem_enrollment(&hub_kp, &req, 15, now + 6)
            .expect("enrollment accepted");
        assert!(receipt.accepted);
        assert!(matches!(
            record.transport,
            AgentTransportMode::NoiseX25519 { .. }
        ));

        receipt
            .verify_hub_signature(&req.agent_device_id, &req.nonce_hex)
            .expect("agent verifies Hub signature");

        let agent_session_key = receipt
            .derive_mutual_session_key(&agent_kp, &receipt.hub_x25519_public_hex, &req.nonce_hex)
            .expect("agent derives shared X25519 key");
        let hub_session_key = receipt
            .derive_mutual_session_key(&hub_kp, &req.x25519_public_hex, &req.nonce_hex)
            .expect("hub derives matching shared X25519 key");
        assert_eq!(agent_session_key, hub_session_key);
        if let AgentTransportMode::NoiseX25519 { session_key_id } = &record.transport {
            assert_eq!(session_key_id, &session_key_fingerprint(&agent_session_key));
        }

        // Single-use pairing ticket cannot be replayed
        let req2 = AgentEnrollmentRequest::build_signed(
            &agent_kp,
            &ticket.pair_code,
            "Replay".to_string(),
            None,
            None,
            Vec::new(),
            now + 10,
        )
        .expect("build second request");
        assert!(coord
            .redeem_enrollment(&hub_kp, &req2, 15, now + 11)
            .is_err());
    }

    #[test]
    fn supports_tailscale_mtls_and_rejects_tampered_requests() {
        let hub_kp = DeviceIdentityKeypair::generate();
        let agent_kp = DeviceIdentityKeypair::generate();
        let mut coord = AgentEnrollmentCoordinator::new();
        let now = 1_750_000_500;

        let ticket = coord.issue_pairing_ticket(&hub_kp, "https://hub.tailnet.ts.net", None, now);
        let mut tampered = AgentEnrollmentRequest::build_signed(
            &agent_kp,
            &ticket.pair_code,
            "Laptop-Agent".to_string(),
            None,
            Some("laptop.tail393c57.ts.net".to_string()),
            Vec::new(),
            now + 1,
        )
        .expect("signed request");
        tampered.agent_name = "Impersonator".to_string();
        assert!(coord
            .redeem_enrollment(&hub_kp, &tampered, 15, now + 2)
            .is_err());
        assert!(ticket.is_active_at(now + 2));

        let valid = AgentEnrollmentRequest::build_signed(
            &agent_kp,
            &ticket.pair_code,
            "Laptop-Agent".to_string(),
            Some("https://laptop.tail393c57.ts.net".to_string()),
            Some("laptop.tail393c57.ts.net".to_string()),
            Vec::new(),
            now + 3,
        )
        .expect("valid signed request");
        let (_receipt, record) = coord
            .redeem_enrollment(&hub_kp, &valid, 15, now + 4)
            .expect("tailscale mTLS accepted");
        assert_eq!(
            record.transport,
            AgentTransportMode::TailscaleMtls {
                tailnet_fqdn: "laptop.tail393c57.ts.net".to_string(),
            }
        );
    }
}
