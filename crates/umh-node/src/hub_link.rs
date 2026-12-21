//! Native Rust HTTP/HTTPS (`reqwest` + `rustls`) Primary Hub connector for `umh-node` and `umh-host`
//! (`FR-MESH-003`, `GAP-02`). Replaces all external `curl` subprocess shelling.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::time::Duration;
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_federation::{
    unix_now_secs, AgentHeartbeatMessage, AgentIndexDiffBatch, AgentLocalIndexTracker,
    AgentWatchedRoot,
};
use umh_identity::{
    normalize_agent_pair_code, session_key_fingerprint, AgentEnrollmentReceipt,
    AgentEnrollmentRequest, AgentTransportMode, AgentWatchedRootSummary,
};

/// Default request timeout for Primary Hub control-plane calls (`15s`).
const HUB_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Persisted Primary Hub mutual-authentication binding established via native Rust HTTP/TLS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPairingBinding {
    /// Enrolled Primary Hub base URL.
    pub hub_url: String,
    /// Canonical Primary Hub `DeviceId`.
    pub hub_device_id: String,
    /// Verified Primary Hub visual fingerprint (`UMH-DEV-...`).
    pub hub_visual_fingerprint: String,
    /// Primary Hub Ed25519 verifying public key in lowercase hex.
    pub hub_ed25519_public_hex: String,
    /// Primary Hub X25519 agreement public key in lowercase hex.
    pub hub_x25519_public_hex: String,
    /// Negotiated transport identity (`noise_x25519` or `tailscale_mtls`).
    pub transport: AgentTransportMode,
    /// Derived X25519 session key fingerprint (`16` hex chars).
    pub mutual_session_key_id: String,
    /// Bearer session token issued by Primary Hub during enrollment.
    pub session_token: String,
    /// Negotiated heartbeat interval in seconds.
    pub heartbeat_interval_secs: u64,
    /// Enrollment timestamp in Unix seconds.
    pub enrolled_at_sec: u64,
}

/// Node metadata and watched roots supplied to [`push_node_heartbeat_and_diff`].
#[derive(Debug, Clone)]
pub struct HubSyncNodeInfo<'a> {
    /// Human-friendly node name.
    pub node_name: &'a str,
    /// Optional peer HTTP/HTTPS URL where direct streaming clients can connect.
    pub advertise_endpoint: Option<String>,
    /// Optional Tailscale `MagicDNS` node FQDN.
    pub tailscale_node: Option<String>,
    /// Watched local roots to scan incrementally.
    pub watched_roots: &'a [AgentWatchedRoot],
}

/// Summary of a single incremental scan + heartbeat push to an optional Primary Hub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HubSyncReport {
    /// Monotonic local index sequence counter.
    pub sequence_no: u64,
    /// Number of incremental file deltas pushed to the Hub.
    pub deltas_pushed: usize,
    /// Total local files tracked across watched roots.
    pub tracked_files: usize,
    /// Deterministic BLAKE3 digest over sorted tracked files.
    pub root_digest_hex: String,
}

/// Sends a JSON `POST` request to a Primary Hub endpoint using native Rust `reqwest` (`rustls`).
///
/// # Errors
/// Returns a descriptive error string if client construction, network I/O, timeout, or non-2xx
/// HTTP status occurs.
pub async fn post_json_to_hub(
    url: &str,
    body_json: &[u8],
    agent_device_id: &str,
    bearer_token: Option<&str>,
) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .timeout(HUB_REQUEST_TIMEOUT)
        .build()
        .map_err(|e| format!("Failed initializing native HTTP client: {e}"))?;

    let mut req = client
        .post(url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .header("X-UMH-Agent-Device-Id", agent_device_id)
        .body(body_json.to_vec());

    if let Some(tok) = bearer_token {
        req = req.bearer_auth(tok);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("HTTP request to Primary Hub {url} failed: {e}"))?;

    let status = resp.status();
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Failed reading response body from {url}: {e}"))?;

    if !status.is_success() {
        let snippet = String::from_utf8_lossy(&bytes).trim().to_string();
        return Err(format!("Primary Hub {url} returned {status}: {snippet}"));
    }

    Ok(bytes.to_vec())
}

/// Enrolls a `umh-node` instance with an optional Primary Hub using a `XXXX-XXXX` pairing code,
/// verifying the Hub's Ed25519 signature and deriving the X25519 mutual session key over native HTTP/TLS.
///
/// # Errors
/// Returns a descriptive error string if the code, signature, X25519 key agreement, or HTTP call fails.
pub async fn enroll_node_with_hub(
    hub_url: &str,
    pair_code: &str,
    node_name: &str,
    advertise_endpoint: Option<String>,
    tailscale_node: Option<String>,
    watched_roots: &[AgentWatchedRoot],
    node_keypair: &DeviceIdentityKeypair,
) -> Result<HubPairingBinding, String> {
    let clean_hub = hub_url.trim().trim_end_matches('/');
    if clean_hub.is_empty() {
        return Err("Primary Hub URL must not be empty".to_string());
    }

    let normalized_code = normalize_agent_pair_code(pair_code)
        .map_err(|e| format!("Invalid pairing code '{pair_code}': {e}"))?;

    let watched_summaries: Vec<AgentWatchedRootSummary> = watched_roots
        .iter()
        .map(|r| AgentWatchedRootSummary {
            root_id: r.root_id.clone(),
            root_name: r.root_name.clone(),
        })
        .collect();

    let now_sec = unix_now_secs();
    let req = AgentEnrollmentRequest::build_signed(
        node_keypair,
        &normalized_code,
        node_name.to_string(),
        advertise_endpoint,
        tailscale_node,
        watched_summaries,
        now_sec,
    )
    .map_err(|e| format!("Failed building signed enrollment request: {e}"))?;

    let req_bytes =
        serde_json::to_vec(&req).map_err(|e| format!("Failed encoding enrollment request: {e}"))?;
    let enroll_url = format!("{clean_hub}/api/v1/federation/agent/enroll");
    let resp_bytes = post_json_to_hub(&enroll_url, &req_bytes, &req.agent_device_id, None).await?;

    let receipt: AgentEnrollmentReceipt = serde_json::from_slice(&resp_bytes)
        .map_err(|e| format!("Malformed Hub enrollment receipt JSON: {e}"))?;
    if !receipt.accepted {
        return Err("Primary Hub rejected node enrollment".to_string());
    }
    receipt
        .verify_hub_signature(&req.agent_device_id, &req.nonce_hex)
        .map_err(|e| format!("Hub receipt signature/fingerprint verification failed: {e}"))?;

    let shared_key = receipt
        .derive_mutual_session_key(node_keypair, &receipt.hub_x25519_public_hex, &req.nonce_hex)
        .map_err(|e| format!("X25519 mutual session key derivation failed: {e}"))?;
    let mutual_session_key_id = session_key_fingerprint(&shared_key);

    Ok(HubPairingBinding {
        hub_url: clean_hub.to_string(),
        hub_device_id: receipt.hub_device_id,
        hub_visual_fingerprint: receipt.hub_visual_fingerprint,
        hub_ed25519_public_hex: receipt.hub_ed25519_public_hex,
        hub_x25519_public_hex: receipt.hub_x25519_public_hex,
        transport: receipt.transport,
        mutual_session_key_id,
        session_token: receipt.session_token,
        heartbeat_interval_secs: receipt.heartbeat_interval_secs.max(5),
        enrolled_at_sec: now_sec,
    })
}

/// Scans watched local directories incrementally and pushes any index diffs plus a signed
/// mutual-auth heartbeat to an enrolled Primary Hub over native Rust HTTP/TLS.
///
/// # Errors
/// Returns a descriptive error string if scanning, signing, or Hub HTTP delivery fails.
pub async fn push_node_heartbeat_and_diff(
    binding: &HubPairingBinding,
    node_info: &HubSyncNodeInfo<'_>,
    node_keypair: &DeviceIdentityKeypair,
    tracker: &mut AgentLocalIndexTracker,
    started_sec: u64,
) -> Result<HubSyncReport, String> {
    let now_sec = unix_now_secs();
    let batch: AgentIndexDiffBatch = tracker
        .scan_and_sign_diff(node_keypair, node_info.watched_roots, now_sec)
        .map_err(|e| format!("Incremental local folder scan failed: {e}"))?;

    let hub_base = binding.hub_url.trim_end_matches('/');
    let mut deltas_pushed = 0usize;
    if !batch.deltas.is_empty() || batch.sequence_no == 1 {
        let diff_bytes = serde_json::to_vec(&batch)
            .map_err(|e| format!("Failed serializing index diff batch: {e}"))?;
        let diff_url = format!("{hub_base}/api/v1/federation/agent/index-diff");
        post_json_to_hub(
            &diff_url,
            &diff_bytes,
            &batch.agent_device_id,
            Some(&binding.session_token),
        )
        .await?;
        deltas_pushed = batch.deltas.len();
    }

    let transport_label = match &binding.transport {
        AgentTransportMode::NoiseX25519 { .. } => "noise_x25519".to_string(),
        AgentTransportMode::TailscaleMtls { .. } => "tailscale_mtls".to_string(),
    };
    let hb = AgentHeartbeatMessage::build_signed(
        node_keypair,
        node_info.node_name.to_string(),
        node_info.advertise_endpoint.clone(),
        node_info.tailscale_node.clone(),
        transport_label,
        tracker.sequence_no(),
        tracker.current_digest_hex().to_string(),
        node_info.watched_roots.len(),
        tracker.tracked_file_count(),
        now_sec,
        now_sec.saturating_sub(started_sec),
    );
    let hb_bytes =
        serde_json::to_vec(&hb).map_err(|e| format!("Failed serializing heartbeat: {e}"))?;
    let hb_url = format!("{hub_base}/api/v1/federation/agent/heartbeat");
    post_json_to_hub(
        &hb_url,
        &hb_bytes,
        &hb.agent_device_id,
        Some(&binding.session_token),
    )
    .await?;

    Ok(HubSyncReport {
        sequence_no: batch.sequence_no,
        deltas_pushed,
        tracked_files: tracker.tracked_file_count(),
        root_digest_hex: batch.root_digest_hex,
    })
}
