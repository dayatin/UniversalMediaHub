//! Cloudflare Workers + KV zero-knowledge Hub discovery registration client (`Subphase 2.1.2`).
//!
//! Enables a host node (`umh-host`) to opt in via `UMH_DISCOVERY_WORKER_URL` to publish its
//! Ed25519-signed Tailscale HTTPS, LAN, and blind-relay endpoints under a short Hub code
//! (`XXXX-XXXX`). Zero user credentials, filenames, or media bytes are ever transmitted.

use crate::discovery::hex_encode;
use crate::error::{NetworkError, Result};
use serde::{Deserialize, Serialize};
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use umh_crypto::identity::DeviceIdentityKeypair;

/// Default interval (1 hour) between Worker KV discovery heartbeats (well within 1,000 KV writes/day Free Tier).
pub const DEFAULT_DISCOVERY_HEARTBEAT_SECS: u64 = 3600;

/// Discovery endpoints advertised by a Hub to `apps/cf-discovery`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryEndpoints {
    /// Tailscale MagicDNS HTTPS URL (`https://<node>.<tailnet>.ts.net`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tailscale: Option<String>,
    /// Local Wi-Fi / LAN HTTP URL (`http://192.168.x.x:8080`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lan: Option<String>,
    /// Self-hosted E2EE blind relay endpoint (`umh-relay://host:9090`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    /// Optional explicit canonical Hub URL (`https://media.yourdomain.com`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
}

impl DiscoveryEndpoints {
    /// Returns true if at least one non-empty endpoint URL is populated.
    #[must_use]
    pub fn has_any(&self) -> bool {
        self.tailscale.is_some()
            || self.lan.is_some()
            || self.relay.is_some()
            || self.public_url.is_some()
    }
}

/// Signed JSON payload accepted by `POST /register` on `apps/cf-discovery`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRegisterPayload {
    /// Normalized Hub discovery code (`4..32` `[A-Z0-9-]`, e.g. `A1B2-C3D4`).
    pub code: String,
    /// Lowercase hex-encoded 32-byte Ed25519 verifying public key.
    pub public_key_hex: String,
    /// Cryptographic host fingerprint (`UMH-DEV-XXXX-XXXX-XXXX`).
    pub visual_fingerprint: String,
    /// Non-media discovery endpoint URLs.
    pub endpoints: DiscoveryEndpoints,
    /// Unix epoch timestamp in milliseconds (`+-5 min` replay window).
    pub timestamp_ms: u64,
    /// Optional requested KV expiration TTL in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl_secs: Option<u64>,
    /// Lowercase hex-encoded 64-byte Ed25519 signature.
    pub signature_hex: String,
}

/// Signed JSON payload accepted by `DELETE /revoke` on `apps/cf-discovery`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRevokePayload {
    /// Normalized Hub discovery code.
    pub code: String,
    /// Lowercase hex-encoded 32-byte Ed25519 verifying public key.
    pub public_key_hex: String,
    /// Unix epoch timestamp in milliseconds.
    pub timestamp_ms: u64,
    /// Lowercase hex-encoded 64-byte Ed25519 signature.
    pub signature_hex: String,
}

/// Normalizes a Hub discovery code (`XXXX-XXXX`), returning `None` if malformed.
#[must_use]
pub fn normalize_discovery_code(raw: &str) -> Option<String> {
    let clean: String = raw
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if (4..=32).contains(&clean.len()) {
        Some(clean)
    } else {
        None
    }
}

/// Validates and normalizes an `http://` or `https://` Discovery Worker base URL.
#[must_use]
pub fn normalize_worker_base_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return None;
    }
    let after_scheme = trimmed.split_once("://").map(|(_, rest)| rest)?;
    if after_scheme.is_empty() || after_scheme.contains('@') {
        return None;
    }
    Some(trimmed.to_string())
}

/// Derives a deterministic short Hub discovery code (`XXXX-XXXX`) from the Hub's Ed25519 public key.
#[must_use]
pub fn derive_default_hub_code(keypair: &DeviceIdentityKeypair) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"umh-discovery-code-v1:");
    hasher.update(&keypair.signing_public());
    let digest = hasher.finalize();
    let hex_part = hex_encode(&digest.as_bytes()[0..4]).to_ascii_uppercase();
    format!("{}-{}", &hex_part[0..4], &hex_part[4..8])
}

/// Canonical newline-delimited message signed for `POST /register` (must match `apps/cf-discovery/src/index.ts`).
#[must_use]
pub fn build_register_signing_message(
    code: &str,
    public_key_hex: &str,
    timestamp_ms: u64,
    endpoints: &DiscoveryEndpoints,
    visual_fingerprint: &str,
) -> String {
    [
        "umh-discovery-v1",
        "register",
        code,
        public_key_hex,
        &timestamp_ms.to_string(),
        endpoints.tailscale.as_deref().unwrap_or(""),
        endpoints.lan.as_deref().unwrap_or(""),
        endpoints.relay.as_deref().unwrap_or(""),
        endpoints.public_url.as_deref().unwrap_or(""),
        visual_fingerprint,
    ]
    .join("\n")
}

/// Canonical newline-delimited message signed for `DELETE /revoke` (must match `apps/cf-discovery/src/index.ts`).
#[must_use]
pub fn build_revoke_signing_message(code: &str, public_key_hex: &str, timestamp_ms: u64) -> String {
    [
        "umh-discovery-v1",
        "revoke",
        code,
        public_key_hex,
        &timestamp_ms.to_string(),
    ]
    .join("\n")
}

/// Builds and signs a registration payload using the Hub's `DeviceIdentityKeypair`.
///
/// # Errors
/// Returns `NetworkError::Discovery` if `code` is invalid or `endpoints` is empty.
pub fn build_signed_register_payload(
    keypair: &DeviceIdentityKeypair,
    raw_code: &str,
    endpoints: DiscoveryEndpoints,
    timestamp_ms: u64,
    ttl_secs: Option<u64>,
) -> Result<SignedRegisterPayload> {
    let code = normalize_discovery_code(raw_code).ok_or_else(|| {
        NetworkError::Discovery(
            "Discovery code must be 4-32 ASCII alphanumeric/hyphen chars".into(),
        )
    })?;
    if !endpoints.has_any() {
        return Err(NetworkError::Discovery(
            "At least one endpoint URL is required to register with the discovery Worker".into(),
        ));
    }
    let public_key_hex = hex_encode(&keypair.signing_public());
    let visual_fingerprint = keypair.visual_fingerprint();
    let message = build_register_signing_message(
        &code,
        &public_key_hex,
        timestamp_ms,
        &endpoints,
        &visual_fingerprint,
    );
    let signature_hex = hex_encode(&keypair.sign(message.as_bytes()));

    Ok(SignedRegisterPayload {
        code,
        public_key_hex,
        visual_fingerprint,
        endpoints,
        timestamp_ms,
        ttl_secs,
        signature_hex,
    })
}

/// Builds and signs a revocation payload using the Hub's `DeviceIdentityKeypair`.
///
/// # Errors
/// Returns `NetworkError::Discovery` if `code` is invalid.
pub fn build_signed_revoke_payload(
    keypair: &DeviceIdentityKeypair,
    raw_code: &str,
    timestamp_ms: u64,
) -> Result<SignedRevokePayload> {
    let code = normalize_discovery_code(raw_code).ok_or_else(|| {
        NetworkError::Discovery(
            "Discovery code must be 4-32 ASCII alphanumeric/hyphen chars".into(),
        )
    })?;
    let public_key_hex = hex_encode(&keypair.signing_public());
    let message = build_revoke_signing_message(&code, &public_key_hex, timestamp_ms);
    let signature_hex = hex_encode(&keypair.sign(message.as_bytes()));

    Ok(SignedRevokePayload {
        code,
        public_key_hex,
        timestamp_ms,
        signature_hex,
    })
}

/// Returns current UNIX epoch time in milliseconds.
#[must_use]
pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Submits a signed `POST /register` or `DELETE /revoke` JSON payload to the Discovery Worker via `curl`.
///
/// Uses stdin (`-d @-`) instead of argv to prevent payload leakage and enforces an explicit timeout.
///
/// # Errors
/// Returns `NetworkError::Discovery` on invalid URL, serialization error, timeout, or non-2xx HTTP status.
pub async fn send_discovery_json(
    worker_base_url: &str,
    method: &str,
    route_path: &str,
    json_body: &[u8],
) -> Result<String> {
    let base = normalize_worker_base_url(worker_base_url).ok_or_else(|| {
        NetworkError::Discovery(
            "Invalid UMH_DISCOVERY_WORKER_URL (expected http:// or https://)".into(),
        )
    })?;
    let clean_path = route_path.trim_start_matches('/');
    let full_url = format!("{base}/{clean_path}");

    let mut cmd = Command::new("curl");
    cmd.arg("-fsS")
        .arg("-X")
        .arg(method)
        .arg("-H")
        .arg("Content-Type: application/json")
        .arg("-H")
        .arg("Accept: application/json")
        .arg("--max-time")
        .arg("8")
        .arg("--data-binary")
        .arg("@-")
        .arg(&full_url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd
        .spawn()
        .map_err(|e| NetworkError::Discovery(format!("Failed spawning curl for discovery: {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(json_body).await.map_err(|e| {
            NetworkError::Discovery(format!("Failed writing discovery JSON to stdin: {e}"))
        })?;
        let _ = stdin.shutdown().await;
    }

    let output = tokio::time::timeout(Duration::from_secs(10), child.wait_with_output())
        .await
        .map_err(|_| NetworkError::Discovery("Discovery Worker request timed out".into()))?
        .map_err(|e| NetworkError::Discovery(format!("Discovery Worker I/O error: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(NetworkError::Discovery(format!(
            "Discovery Worker returned error status ({}): {}",
            output.status, stderr
        )));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

/// Registers (or refreshes) the Hub's signed endpoints on `worker_base_url/register`.
///
/// # Errors
/// Returns `NetworkError::Discovery` if signing, serialization, or Worker HTTP submission fails.
pub async fn register_hub_with_worker(
    worker_base_url: &str,
    keypair: &DeviceIdentityKeypair,
    raw_code: &str,
    endpoints: DiscoveryEndpoints,
    ttl_secs: Option<u64>,
) -> Result<SignedRegisterPayload> {
    let payload =
        build_signed_register_payload(keypair, raw_code, endpoints, now_epoch_ms(), ttl_secs)?;
    let encoded = serde_json::to_vec(&payload)
        .map_err(|e| NetworkError::Discovery(format!("Failed encoding discovery payload: {e}")))?;
    send_discovery_json(worker_base_url, "POST", "register", &encoded).await?;
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn signed_payload_matches_canonical_worker_contract_and_verifies_ed25519() {
        let kp = DeviceIdentityKeypair::generate();
        let code = derive_default_hub_code(&kp);
        assert_eq!(code.len(), 9);
        assert_eq!(code.as_bytes()[4], b'-');

        let endpoints = DiscoveryEndpoints {
            tailscale: Some("https://daya.tail393c57.ts.net".to_string()),
            lan: Some("http://192.168.0.111:8080".to_string()),
            relay: Some("umh-relay://relay.example.com:9090".to_string()),
            public_url: None,
        };
        let payload =
            build_signed_register_payload(&kp, &code, endpoints.clone(), 1_700_000_000_000, None)
                .unwrap();

        let expected_msg = format!(
            "umh-discovery-v1\nregister\n{}\n{}\n1700000000000\nhttps://daya.tail393c57.ts.net\nhttp://192.168.0.111:8080\numh-relay://relay.example.com:9090\n\n{}",
            payload.code, payload.public_key_hex, payload.visual_fingerprint
        );
        let sig_bytes = crate::discovery::hex_decode(&payload.signature_hex).unwrap();
        let mut sig_arr = [0u8; 64];
        sig_arr.copy_from_slice(&sig_bytes);

        DeviceIdentityKeypair::verify(&kp.signing_public(), expected_msg.as_bytes(), &sig_arr)
            .expect("Ed25519 signature must match canonical Worker register message");

        let revoke = build_signed_revoke_payload(&kp, &code, 1_700_000_001_000).unwrap();
        let revoke_msg = format!(
            "umh-discovery-v1\nrevoke\n{}\n{}\n1700000001000",
            revoke.code, revoke.public_key_hex
        );
        let rev_bytes = crate::discovery::hex_decode(&revoke.signature_hex).unwrap();
        let mut rev_arr = [0u8; 64];
        rev_arr.copy_from_slice(&rev_bytes);
        DeviceIdentityKeypair::verify(&kp.signing_public(), revoke_msg.as_bytes(), &rev_arr)
            .expect("Ed25519 revoke signature must match canonical Worker revoke message");
    }

    #[test]
    fn worker_url_validation_rejects_non_http_and_credentials() {
        assert_eq!(
            normalize_worker_base_url("https://umh-discovery.user.workers.dev/").as_deref(),
            Some("https://umh-discovery.user.workers.dev")
        );
        assert!(normalize_worker_base_url("ftp://example.com").is_none());
        assert!(normalize_worker_base_url("https://user:pass@example.com").is_none());
        assert!(normalize_worker_base_url("").is_none());
    }

    #[tokio::test]
    async fn registers_signed_payload_over_http_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 8192];
            let n = socket.read(&mut buf).await.unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let body_resp = r#"{"code":"TEST-1234"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body_resp.len(),
                body_resp
            );
            socket.write_all(resp.as_bytes()).await.unwrap();
            req
        });

        let kp = DeviceIdentityKeypair::generate();
        let worker_url = format!("http://{addr}");
        let res = register_hub_with_worker(
            &worker_url,
            &kp,
            "TEST-1234",
            DiscoveryEndpoints {
                tailscale: Some("https://daya.tail393c57.ts.net".to_string()),
                ..Default::default()
            },
            Some(3600),
        )
        .await
        .unwrap();

        assert_eq!(res.code, "TEST-1234");
        let captured = server.await.unwrap();
        assert!(captured.starts_with("POST /register HTTP/"));
        assert!(captured.contains("\"visual_fingerprint\":\"UMH-DEV-"));
    }
}
