//! Short-Lived Ed25519 Capability Tokens & HTTP Byte-Range Helpers for Direct Peer Streaming (`Subphase 3.1.2`).
//!
//! Primary Hubs issue short-lived (`exp <= 15m` / `900s`) Ed25519 capability tokens strictly bound
//! to a specific target `StorageAgent` node, `file_blake3_hash`, storage root, relative path, user ACL,
//! and strictly read-only permission. Clients present the token directly to the `StorageAgent` (or
//! tunnel blindly over `umh-relay` behind symmetric NAT) for zero-hop `HTTP 206 Partial Content` streaming.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use umh_crypto::identity::DeviceIdentityKeypair;

fn ct_eq_str(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

use crate::error::{FederationError, FederationResult};

/// Maximum permitted capability token lifetime (`15 minutes` = `900 seconds`).
pub const MAX_PEER_CAPABILITY_TTL_SECS: u64 = 900;

/// Default peer streaming capability token lifetime (`15 minutes` = `900 seconds`).
pub const DEFAULT_PEER_CAPABILITY_TTL_SECS: u64 = 900;

/// Strict read-only permission claim embedded inside [`PeerStreamCapabilityToken`].
pub const PEER_CAPABILITY_READ_ONLY_ACL: &str = "read_only";

/// Ed25519-signed short-lived capability token authorizing read-only direct byte-range streaming
/// of a single file identified by `file_blake3_hash` from a paired `StorageAgent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerStreamCapabilityToken {
    /// Unique capability identifier (`32` lowercase hex chars).
    pub token_id: String,
    /// Issuing Primary Hub canonical DeviceId.
    pub issuer_hub_id: String,
    /// Issuing Primary Hub Ed25519 verifying public key in lowercase hex (`64` chars).
    pub issuer_public_key_hex: String,
    /// Target `StorageAgent` canonical DeviceId holding the bytes.
    pub agent_device_id: String,
    /// Authenticated requesting user account ID audited for ACL trace.
    pub account_id: String,
    /// Optional profile ID under the requesting account.
    pub profile_id: Option<String>,
    /// Storage root ID on the target `StorageAgent`.
    pub root_id: String,
    /// Forward-slash relative path inside `root_id`.
    pub relative_path: String,
    /// Authoritative file BLAKE3 checksum (`64` lowercase hex chars) enforced before streaming.
    pub file_blake3_hash: String,
    /// Expected file byte size known at capability issuance time.
    pub file_size_bytes: u64,
    /// Capability access scope (`"read_only"` enforced strictly).
    pub acl_level: String,
    /// Whether this capability permits blind `umh-relay` E2EE fallback behind symmetric NAT.
    pub allow_relay_fallback: bool,
    /// Issuance timestamp in Unix seconds.
    pub issued_at_sec: u64,
    /// Expiration timestamp in Unix seconds (`issued_at_sec < expires_at_sec <= issued_at_sec + 900`).
    pub expires_at_sec: u64,
    /// Primary Hub Ed25519 signature over [`Self::signing_digest`] (`128` hex chars).
    pub signature_hex: String,
}

impl PeerStreamCapabilityToken {
    /// Computes deterministic BLAKE3 digest signed by the Primary Hub's Ed25519 keypair.
    #[must_use]
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"UMH_PEER_CAP_V1:");
        hasher.update(self.token_id.as_bytes());
        hasher.update(b":");
        hasher.update(self.issuer_hub_id.as_bytes());
        hasher.update(b":");
        hasher.update(self.issuer_public_key_hex.as_bytes());
        hasher.update(b":");
        hasher.update(self.agent_device_id.as_bytes());
        hasher.update(b":");
        hasher.update(self.account_id.as_bytes());
        hasher.update(b":");
        hasher.update(self.profile_id.as_deref().unwrap_or("").as_bytes());
        hasher.update(b":");
        hasher.update(self.root_id.as_bytes());
        hasher.update(b":");
        hasher.update(self.relative_path.as_bytes());
        hasher.update(b":");
        hasher.update(self.file_blake3_hash.as_bytes());
        hasher.update(b":");
        hasher.update(&self.file_size_bytes.to_be_bytes());
        hasher.update(b":");
        hasher.update(self.acl_level.as_bytes());
        hasher.update(b":");
        hasher.update(&[u8::from(self.allow_relay_fallback)]);
        hasher.update(b":");
        hasher.update(&self.issued_at_sec.to_be_bytes());
        hasher.update(b":");
        hasher.update(&self.expires_at_sec.to_be_bytes());
        *hasher.finalize().as_bytes()
    }

    /// Issues and signs a short-lived (`1..=900s`) file-hash-scoped peer streaming capability token.
    ///
    /// # Errors
    /// Returns `FederationError::TokenExpired` if `ttl_secs == 0` or exceeds `900s` (15m),
    /// or `FederationError::ScopeUnauthorized` if required file metadata/paths are invalid.
    #[allow(clippy::too_many_arguments)]
    pub fn issue(
        hub_keypair: &DeviceIdentityKeypair,
        agent_device_id: String,
        account_id: String,
        profile_id: Option<String>,
        root_id: String,
        relative_path: String,
        file_blake3_hash: String,
        file_size_bytes: u64,
        ttl_secs: u64,
        allow_relay_fallback: bool,
        now_sec: u64,
    ) -> FederationResult<Self> {
        if ttl_secs == 0 || ttl_secs > MAX_PEER_CAPABILITY_TTL_SECS {
            return Err(FederationError::TokenExpired(format!(
                "Peer capability TTL must be between 1 and {MAX_PEER_CAPABILITY_TTL_SECS} seconds (got {ttl_secs})"
            )));
        }
        if root_id.trim().is_empty()
            || relative_path.trim().is_empty()
            || relative_path.contains("..")
            || file_blake3_hash.len() != 64
        {
            return Err(FederationError::ScopeUnauthorized(
                "Invalid root_id, relative_path, or BLAKE3 file hash scope".to_string(),
            ));
        }

        let hub_pub = hub_keypair.public_identity();
        let mut id_hasher = blake3::Hasher::new();
        id_hasher.update(b"umh:peer-cap-id:");
        id_hasher.update(hub_pub.device_id.as_bytes());
        id_hasher.update(agent_device_id.as_bytes());
        id_hasher.update(account_id.as_bytes());
        id_hasher.update(file_blake3_hash.as_bytes());
        id_hasher.update(&now_sec.to_be_bytes());
        let token_id = hex::encode(&id_hasher.finalize().as_bytes()[..16]);

        let mut token = Self {
            token_id,
            issuer_hub_id: hub_pub.device_id,
            issuer_public_key_hex: hex::encode(hub_pub.signing_public),
            agent_device_id,
            account_id,
            profile_id,
            root_id,
            relative_path,
            file_blake3_hash,
            file_size_bytes,
            acl_level: PEER_CAPABILITY_READ_ONLY_ACL.to_string(),
            allow_relay_fallback,
            issued_at_sec: now_sec,
            expires_at_sec: now_sec.saturating_add(ttl_secs),
            signature_hex: String::new(),
        };
        let digest = token.signing_digest();
        token.signature_hex = hex::encode(hub_keypair.sign(&digest));
        Ok(token)
    }

    /// Serializes this signed capability token into an ASCII URL-safe query/header string (`hex`).
    ///
    /// # Errors
    /// Returns `FederationError::Internal` if JSON encoding fails.
    pub fn encode_compact(&self) -> FederationResult<String> {
        let json_bytes = serde_json::to_vec(self)
            .map_err(|e| FederationError::Internal(format!("Capability encode error: {e}")))?;
        Ok(hex::encode(json_bytes))
    }

    /// Parses a compact capability string produced by [`Self::encode_compact`].
    ///
    /// # Errors
    /// Returns `FederationError::SignatureInvalid` if hex or JSON structure is malformed.
    pub fn decode_compact(raw: &str) -> FederationResult<Self> {
        let bytes = hex::decode(raw.trim()).map_err(|e| {
            FederationError::SignatureInvalid(format!("Malformed compact capability hex: {e}"))
        })?;
        serde_json::from_slice(&bytes).map_err(|e| {
            FederationError::SignatureInvalid(format!("Malformed compact capability payload: {e}"))
        })
    }

    /// Verifies Ed25519 signature, `<= 15m` lifetime, expiration, read-only ACL, subject agent,
    /// optional path scope, and exact BLAKE3 file hash pin.
    ///
    /// # Errors
    /// Returns `FederationError` if expired, tampered, unauthorized, or hash-mismatched.
    pub fn verify_for_stream(
        &self,
        trusted_hub_public_key_hex: &str,
        expected_agent_device_id: &str,
        actual_file_blake3_hash: &str,
        now_sec: u64,
    ) -> FederationResult<()> {
        if self.acl_level != PEER_CAPABILITY_READ_ONLY_ACL {
            return Err(FederationError::ReadOnlyViolation(format!(
                "Capability acl_level '{}' is not read_only",
                self.acl_level
            )));
        }
        if self.expires_at_sec <= self.issued_at_sec
            || self.expires_at_sec.saturating_sub(self.issued_at_sec) > MAX_PEER_CAPABILITY_TTL_SECS
        {
            return Err(FederationError::TokenExpired(
                "Capability exceeds 15-minute (900s) maximum lifetime invariant".to_string(),
            ));
        }
        if now_sec > self.expires_at_sec {
            return Err(FederationError::TokenExpired(format!(
                "Peer capability token expired at {} (current: {now_sec})",
                self.expires_at_sec
            )));
        }
        if !ct_eq_str(&self.agent_device_id, expected_agent_device_id) {
            return Err(FederationError::ScopeUnauthorized(
                "Capability agent_device_id mismatch".to_string(),
            ));
        }
        if !ct_eq_str(&self.issuer_public_key_hex, trusted_hub_public_key_hex) {
            return Err(FederationError::SignatureInvalid(
                "Capability issuer_public_key_hex does not match trusted Hub".to_string(),
            ));
        }
        if !ct_eq_str(&self.file_blake3_hash, actual_file_blake3_hash) {
            return Err(FederationError::ScopeUnauthorized(
                "Target file BLAKE3 hash does not match signed capability scope".to_string(),
            ));
        }

        let hub_pub = decode_fixed::<32>(trusted_hub_public_key_hex, "Hub Ed25519 public key")?;
        let sig = decode_fixed::<64>(&self.signature_hex, "Capability Ed25519 signature")?;
        let digest = self.signing_digest();
        DeviceIdentityKeypair::verify(&hub_pub, &digest, &sig)
            .map_err(|e| FederationError::SignatureInvalid(e.to_string()))
    }
}

/// Parses an HTTP `Range` header (`bytes=start-end`, `bytes=start-`, `bytes=-suffix`) against `total_size`.
///
/// Returns:
/// - `Ok(None)` when no `Range` header is present or header does not use `bytes=`,
/// - `Ok(Some((start, end_inclusive)))` for valid satisfiable byte ranges,
/// - `Err(FederationError::Internal)` when the range is malformed or unsatisfiable (`416 Range Not Satisfiable`).
///
/// # Errors
/// Returns `FederationError::Internal` if the requested HTTP `Range` is malformed or out of bounds.
pub fn parse_http_byte_range(
    range_header: Option<&str>,
    total_size: u64,
) -> FederationResult<Option<(u64, u64)>> {
    let invalid =
        || FederationError::Internal("Unsatisfiable or malformed HTTP byte range".to_string());
    let Some(raw) = range_header.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let Some(spec) = raw.strip_prefix("bytes=") else {
        return Ok(None);
    };
    if total_size == 0 || spec.contains(',') {
        return Err(invalid());
    }
    let (start_raw, end_raw) = spec.split_once('-').ok_or_else(invalid)?;
    let start_trimmed = start_raw.trim();
    let end_trimmed = end_raw.trim();

    if start_trimmed.is_empty() {
        let suffix: u64 = end_trimmed.parse().map_err(|_| invalid())?;
        if suffix == 0 {
            return Err(invalid());
        }
        let start = total_size.saturating_sub(suffix);
        return Ok(Some((start, total_size - 1)));
    }

    let start: u64 = start_trimmed.parse().map_err(|_| invalid())?;
    if start >= total_size {
        return Err(invalid());
    }
    let end = if end_trimmed.is_empty() {
        total_size - 1
    } else {
        let parsed_end: u64 = end_trimmed.parse().map_err(|_| invalid())?;
        if parsed_end < start {
            return Err(invalid());
        }
        parsed_end.min(total_size - 1)
    };
    Ok(Some((start, end)))
}

fn decode_fixed<const N: usize>(raw: &str, label: &str) -> FederationResult<[u8; N]> {
    let bytes = hex::decode(raw.trim())
        .map_err(|e| FederationError::SignatureInvalid(format!("Invalid {label} hex: {e}")))?;
    if bytes.len() != N {
        return Err(FederationError::SignatureInvalid(format!(
            "Invalid {label} length: expected {N}, got {}",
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
    fn issues_and_verifies_short_lived_hash_scoped_capability() {
        let hub_kp = DeviceIdentityKeypair::generate();
        let hub_pub = hex::encode(hub_kp.signing_public());
        let agent_kp = DeviceIdentityKeypair::generate();
        let now = 1_750_000_000;
        let file_hash = hex::encode(blake3::hash(b"video-content").as_bytes());

        // Rejects TTL > 900s (15m)
        assert!(PeerStreamCapabilityToken::issue(
            &hub_kp,
            agent_kp.device_id(),
            "user-1".to_string(),
            None,
            "movies".to_string(),
            "film.mkv".to_string(),
            file_hash.clone(),
            1024,
            901,
            true,
            now,
        )
        .is_err());

        let token = PeerStreamCapabilityToken::issue(
            &hub_kp,
            agent_kp.device_id(),
            "user-1".to_string(),
            Some("prof-1".to_string()),
            "movies".to_string(),
            "film.mkv".to_string(),
            file_hash.clone(),
            1024,
            900,
            true,
            now,
        )
        .expect("issue 15m capability");

        let compact = token.encode_compact().expect("encode compact");
        let decoded = PeerStreamCapabilityToken::decode_compact(&compact).expect("decode compact");

        decoded
            .verify_for_stream(&hub_pub, &agent_kp.device_id(), &file_hash, now + 60)
            .expect("valid stream capability");

        // Rejects expired capability
        assert!(decoded
            .verify_for_stream(&hub_pub, &agent_kp.device_id(), &file_hash, now + 901)
            .is_err());

        // Rejects mismatched file BLAKE3 hash
        let wrong_hash = hex::encode(blake3::hash(b"different-file").as_bytes());
        assert!(decoded
            .verify_for_stream(&hub_pub, &agent_kp.device_id(), &wrong_hash, now + 60)
            .is_err());

        // Rejects wrong target agent
        assert!(decoded
            .verify_for_stream(&hub_pub, "wrong-agent-id", &file_hash, now + 60)
            .is_err());
    }

    #[test]
    fn parses_http_byte_ranges_and_rejects_unsatisfiable() {
        assert_eq!(parse_http_byte_range(None, 1000), Ok(None));
        assert_eq!(
            parse_http_byte_range(Some("bytes=0-99"), 1000),
            Ok(Some((0, 99)))
        );
        assert_eq!(
            parse_http_byte_range(Some("bytes=500-"), 1000),
            Ok(Some((500, 999)))
        );
        assert_eq!(
            parse_http_byte_range(Some("bytes=800-5000"), 1000),
            Ok(Some((800, 999)))
        );
        assert_eq!(
            parse_http_byte_range(Some("bytes=-128"), 1000),
            Ok(Some((872, 999)))
        );
        assert!(parse_http_byte_range(Some("bytes=1000-"), 1000).is_err());
        assert!(parse_http_byte_range(Some("bytes=200-100"), 1000).is_err());
        assert!(parse_http_byte_range(Some("bytes=0-1"), 0).is_err());
    }
}
