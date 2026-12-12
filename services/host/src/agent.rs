//! `StorageAgent` runtime enrollment, Noise/X25519 or Tailscale mTLS handshake,
//! mutual-auth heartbeat, and incremental local folder index diff pusher (`Subphase 3.1.1`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tracing::{info, warn};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_federation::{
    unix_now_secs, AgentHeartbeatMessage, AgentIndexDiffBatch, AgentLocalIndexTracker,
    AgentWatchedRoot,
};
use umh_identity::{
    normalize_agent_pair_code, session_key_fingerprint, AgentEnrollmentReceipt,
    AgentEnrollmentRequest, AgentTransportMode, AgentWatchedRootSummary,
};

const PAIRING_STATE_FILE: &str = "agent_pairing.json";

/// Runtime settings controlling `umh-host --role StorageAgent` enrollment and sync loops.
#[derive(Debug, Clone)]
pub struct StorageAgentConfig {
    /// Target Primary Hub base URL (e.g. `https://hub.tailnet.ts.net` or `http://192.168.1.10:8080`).
    pub hub_url: String,
    /// Optional `XXXX-XXXX` one-time pairing code supplied for initial enrollment.
    pub pair_code: Option<String>,
    /// Friendly StorageAgent node display name.
    pub agent_name: String,
    /// Optional peer HTTP/HTTPS URL where direct streaming clients can connect (Subphase 3.1.2).
    pub advertise_endpoint: Option<String>,
    /// Optional Tailscale MagicDNS node FQDN when mTLS/Tailscale transport is active.
    pub tailscale_node: Option<String>,
    /// Watched local folder descriptors to index incrementally.
    pub watched_roots: Vec<AgentWatchedRoot>,
    /// Interval between mutual-auth heartbeats and incremental folder scans in seconds.
    pub heartbeat_interval_secs: u64,
}

/// Persisted Primary Hub mutual-authentication binding saved inside `UMH_DATA_DIR/agent_pairing.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedAgentPairing {
    /// Enrolled Primary Hub base URL.
    pub hub_url: String,
    /// Canonical Primary Hub DeviceId.
    pub hub_device_id: String,
    /// Verified Primary Hub visual fingerprint (`UMH-DEV-...`).
    pub hub_visual_fingerprint: String,
    /// Primary Hub Ed25519 verifying public key in lowercase hex.
    pub hub_ed25519_public_hex: String,
    /// Primary Hub X25519 agreement public key in lowercase hex.
    pub hub_x25519_public_hex: String,
    /// Negotiated transport identity (`noise_x25519` or `tailscale_mtls`).
    pub transport: AgentTransportMode,
    /// Derived X25519 session key fingerprint (`16` hex chars) confirming mutual key agreement.
    pub mutual_session_key_id: String,
    /// Bearer session token issued by Primary Hub during enrollment.
    pub session_token: String,
    /// Negotiated heartbeat interval in seconds.
    pub heartbeat_interval_secs: u64,
    /// Enrollment timestamp in Unix seconds.
    pub enrolled_at_sec: u64,
}

/// Outcome of a single incremental scan + hub sync cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentSyncCycleOutcome {
    /// Monotonic local index sequence counter pushed/checked.
    pub sequence_no: u64,
    /// Number of incremental upsert/delete deltas sent (0 if directory tree unchanged after boot).
    pub deltas_pushed: usize,
    /// Total files tracked locally across watched folders.
    pub tracked_files: usize,
    /// Deterministic BLAKE3 digest over sorted tracked files.
    pub root_digest_hex: String,
}

fn load_persisted_pairing(data_dir: &Path) -> Option<PersistedAgentPairing> {
    let raw = fs::read_to_string(data_dir.join(PAIRING_STATE_FILE)).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_persisted_pairing(data_dir: &Path, pairing: &PersistedAgentPairing) -> Result<(), String> {
    let _ = fs::create_dir_all(data_dir);
    let path = data_dir.join(PAIRING_STATE_FILE);
    let payload = serde_json::to_string_pretty(pairing)
        .map_err(|e| format!("Failed serializing agent pairing state: {e}"))?;
    fs::write(&path, payload).map_err(|e| format!("Failed saving {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

async fn post_json_to_hub(
    url: &str,
    body_json: &[u8],
    agent_device_id: &str,
    bearer_token: Option<&str>,
) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("curl");
    cmd.arg("-fsS")
        .arg("-X")
        .arg("POST")
        .arg("--max-time")
        .arg("15")
        .arg("-H")
        .arg("Content-Type: application/json")
        .arg("-H")
        .arg(format!("X-UMH-Agent-Device-Id: {agent_device_id}"));
    if let Some(tok) = bearer_token {
        cmd.arg("-H").arg(format!("Authorization: Bearer {tok}"));
    }
    cmd.arg("--data-binary")
        .arg("@-")
        .arg(url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed spawning curl for hub request {url}: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(body_json)
            .await
            .map_err(|e| format!("Failed streaming JSON to curl for {url}: {e}"))?;
        let _ = stdin.shutdown().await;
    }

    let output = tokio::time::timeout(Duration::from_secs(20), child.wait_with_output())
        .await
        .map_err(|_| format!("Timed out calling Primary Hub endpoint {url}"))?
        .map_err(|e| format!("HTTP execution failed for {url}: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!(
            "Primary Hub {url} returned {}: {stderr}",
            output.status
        ));
    }
    Ok(output.stdout)
}

/// Ensures the `StorageAgent` is mutually paired with its Primary Hub via `XXXX-XXXX` code,
/// verifying the Hub's Ed25519 signature and deriving the mutual Noise/X25519 session key.
pub async fn ensure_agent_enrolled(
    cfg: &StorageAgentConfig,
    agent_keypair: &DeviceIdentityKeypair,
    data_dir: &Path,
) -> Result<PersistedAgentPairing, String> {
    let clean_hub = cfg.hub_url.trim().trim_end_matches('/');
    if clean_hub.is_empty() {
        return Err("StorageAgent requires --hub <URL> or UMH_HUB_URL".to_string());
    }

    if cfg.pair_code.is_none() {
        if let Some(existing) = load_persisted_pairing(data_dir) {
            if existing.hub_url.trim_end_matches('/') == clean_hub {
                return Ok(existing);
            }
        }
        return Err(
            "StorageAgent is not yet paired with this Hub; supply --pair-code XXXX-XXXX (or UMH_AGENT_PAIR_CODE)"
                .to_string(),
        );
    }

    let raw_code = cfg.pair_code.as_deref().unwrap_or("");
    let normalized_code = normalize_agent_pair_code(raw_code)
        .map_err(|e| format!("Invalid StorageAgent pairing code '{raw_code}': {e}"))?;

    let watched_summaries: Vec<AgentWatchedRootSummary> = cfg
        .watched_roots
        .iter()
        .map(|r| AgentWatchedRootSummary {
            root_id: r.root_id.clone(),
            root_name: r.root_name.clone(),
        })
        .collect();

    let now_sec = unix_now_secs();
    let req = AgentEnrollmentRequest::build_signed(
        agent_keypair,
        &normalized_code,
        cfg.agent_name.clone(),
        cfg.advertise_endpoint.clone(),
        cfg.tailscale_node.clone(),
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
        return Err("Primary Hub rejected StorageAgent enrollment".to_string());
    }
    receipt
        .verify_hub_signature(&req.agent_device_id, &req.nonce_hex)
        .map_err(|e| format!("Hub receipt signature/fingerprint verification failed: {e}"))?;

    let shared_key = receipt
        .derive_mutual_session_key(
            agent_keypair,
            &receipt.hub_x25519_public_hex,
            &req.nonce_hex,
        )
        .map_err(|e| format!("X25519 mutual session key derivation failed: {e}"))?;
    let mutual_session_key_id = session_key_fingerprint(&shared_key);

    let pairing = PersistedAgentPairing {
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
    };
    save_persisted_pairing(data_dir, &pairing)?;
    Ok(pairing)
}

/// Scans watched directories incrementally and pushes any diffs plus a signed mutual-auth heartbeat
/// to the enrolled Primary Hub.
pub async fn run_agent_sync_cycle(
    cfg: &StorageAgentConfig,
    pairing: &PersistedAgentPairing,
    agent_keypair: &DeviceIdentityKeypair,
    tracker: &mut AgentLocalIndexTracker,
    started_sec: u64,
) -> Result<AgentSyncCycleOutcome, String> {
    let now_sec = unix_now_secs();
    let batch: AgentIndexDiffBatch = tracker
        .scan_and_sign_diff(agent_keypair, &cfg.watched_roots, now_sec)
        .map_err(|e| format!("Incremental local folder scan failed: {e}"))?;

    let hub_base = pairing.hub_url.trim_end_matches('/');
    let mut deltas_pushed = 0usize;
    if !batch.deltas.is_empty() || batch.sequence_no == 1 {
        let diff_url = format!("{hub_base}/api/v1/federation/agent/index-diff");
        let diff_bytes = serde_json::to_vec(&batch)
            .map_err(|e| format!("Failed serializing index diff batch: {e}"))?;
        let _ = post_json_to_hub(
            &diff_url,
            &diff_bytes,
            &batch.agent_device_id,
            Some(&pairing.session_token),
        )
        .await?;
        deltas_pushed = batch.deltas.len();
    }

    let transport_label = match &pairing.transport {
        AgentTransportMode::NoiseX25519 { .. } => "noise_x25519".to_string(),
        AgentTransportMode::TailscaleMtls { .. } => "tailscale_mtls".to_string(),
    };
    let hb = AgentHeartbeatMessage::build_signed(
        agent_keypair,
        cfg.agent_name.clone(),
        cfg.advertise_endpoint.clone(),
        cfg.tailscale_node.clone(),
        transport_label,
        tracker.sequence_no(),
        tracker.current_digest_hex().to_string(),
        cfg.watched_roots.len(),
        tracker.tracked_file_count(),
        now_sec,
        now_sec.saturating_sub(started_sec),
    );
    let hb_url = format!("{hub_base}/api/v1/federation/agent/heartbeat");
    let hb_bytes =
        serde_json::to_vec(&hb).map_err(|e| format!("Failed serializing agent heartbeat: {e}"))?;
    let _ = post_json_to_hub(
        &hb_url,
        &hb_bytes,
        &hb.agent_device_id,
        Some(&pairing.session_token),
    )
    .await?;

    Ok(AgentSyncCycleOutcome {
        sequence_no: batch.sequence_no,
        deltas_pushed,
        tracked_files: tracker.tracked_file_count(),
        root_digest_hex: batch.root_digest_hex,
    })
}

/// Spawns the `StorageAgent` background task handling enrollment, mutual-auth heartbeats,
/// and incremental local folder diff sync.
pub fn spawn_storage_agent_supervisor(
    cfg: StorageAgentConfig,
    agent_keypair: std::sync::Arc<DeviceIdentityKeypair>,
    data_dir: std::path::PathBuf,
) {
    tokio::spawn(async move {
        let started_sec = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let pairing = loop {
            match ensure_agent_enrolled(&cfg, &agent_keypair, &data_dir).await {
                Ok(p) => {
                    info!(
                        hub_device_id = %p.hub_device_id,
                        hub_fingerprint = %p.hub_visual_fingerprint,
                        session_key_id = %p.mutual_session_key_id,
                        transport = ?p.transport,
                        watched_roots = cfg.watched_roots.len(),
                        "StorageAgent paired and mutually authenticated with Primary Hub"
                    );
                    break p;
                }
                Err(err) => {
                    warn!(
                        error = %err,
                        hub_url = %cfg.hub_url,
                        "StorageAgent enrollment attempt failed; retrying in 10s"
                    );
                    tokio::time::sleep(Duration::from_secs(10)).await;
                }
            }
        };

        let interval_secs = cfg
            .heartbeat_interval_secs
            .max(5)
            .min(pairing.heartbeat_interval_secs.max(5));
        let mut tracker = AgentLocalIndexTracker::new(agent_keypair.device_id());
        let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));

        loop {
            ticker.tick().await;
            match run_agent_sync_cycle(&cfg, &pairing, &agent_keypair, &mut tracker, started_sec)
                .await
            {
                Ok(out) => {
                    info!(
                        seq = out.sequence_no,
                        deltas_pushed = out.deltas_pushed,
                        tracked_files = out.tracked_files,
                        "StorageAgent heartbeat and incremental index check acknowledged by Primary Hub"
                    );
                }
                Err(err) => {
                    warn!(error = %err, "StorageAgent heartbeat/diff push failed");
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        sync::Mutex,
    };
    use umh_federation::AgentHubIndexMirror;
    use umh_identity::AgentEnrollmentCoordinator;

    struct MockHubState {
        hub_kp: DeviceIdentityKeypair,
        coordinator: AgentEnrollmentCoordinator,
        mirror: Option<AgentHubIndexMirror>,
        heartbeats: Vec<AgentHeartbeatMessage>,
    }

    async fn spawn_mock_primary_hub(
        pair_code_out: Arc<Mutex<String>>,
    ) -> (String, Arc<Mutex<MockHubState>>) {
        let hub_kp = DeviceIdentityKeypair::generate();
        let mut coord = AgentEnrollmentCoordinator::new();
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock Hub");
        let addr = listener.local_addr().expect("addr");
        let hub_url = format!("http://{addr}");
        let ticket = coord.issue_pairing_ticket(&hub_kp, &hub_url, Some(300), unix_now_secs());
        *pair_code_out.lock().await = ticket.pair_code.clone();

        let state = Arc::new(Mutex::new(MockHubState {
            hub_kp,
            coordinator: coord,
            mirror: None,
            heartbeats: Vec::new(),
        }));
        let bg = Arc::clone(&state);

        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let st = Arc::clone(&bg);
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    let header_end;
                    loop {
                        let Ok(n) = stream.read(&mut chunk).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = pos + 4;
                            break;
                        }
                    }
                    let hdr = String::from_utf8_lossy(&buf[..header_end]).to_string();
                    let cl = hdr
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            if k.trim().eq_ignore_ascii_case("content-length") {
                                v.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0);
                    while buf.len() < header_end + cl {
                        let Ok(n) = stream.read(&mut chunk).await else {
                            break;
                        };
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                    }
                    let body = &buf[header_end..header_end + cl];
                    let path = hdr
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("");

                    let (status, resp_json) = match path {
                        "/api/v1/federation/agent/enroll" => {
                            let req: AgentEnrollmentRequest =
                                serde_json::from_slice(body).expect("parse enroll req");
                            let mut guard = st.lock().await;
                            let now = unix_now_secs();
                            let hub_kp_clone = DeviceIdentityKeypair::from_bytes(
                                &guard.hub_kp.export_private_keys().0,
                                &guard.hub_kp.export_private_keys().1,
                            );
                            let (receipt, rec) = guard
                                .coordinator
                                .redeem_enrollment(&hub_kp_clone, &req, 10, now)
                                .expect("redeem enrollment");
                            guard.mirror = Some(AgentHubIndexMirror::new(
                                rec.agent_device_id,
                                rec.ed25519_public_hex,
                            ));
                            ("200 OK", serde_json::to_vec(&receipt).expect("ser receipt"))
                        }
                        "/api/v1/federation/agent/index-diff" => {
                            let batch: AgentIndexDiffBatch =
                                serde_json::from_slice(body).expect("parse diff batch");
                            let mut guard = st.lock().await;
                            let mirror = guard.mirror.as_mut().expect("enrolled mirror");
                            let count = mirror.apply_diff_batch(&batch).expect("apply diff");
                            (
                                "200 OK",
                                serde_json::to_vec(&serde_json::json!({ "applied": count }))
                                    .expect("ser ack"),
                            )
                        }
                        "/api/v1/federation/agent/heartbeat" => {
                            let hb: AgentHeartbeatMessage =
                                serde_json::from_slice(body).expect("parse hb");
                            let mut guard = st.lock().await;
                            let pub_hex = guard
                                .coordinator
                                .get_active_agent(&hb.agent_device_id)
                                .expect("active agent")
                                .ed25519_public_hex
                                .clone();
                            hb.verify(&pub_hex).expect("verify agent hb");
                            guard.heartbeats.push(hb);
                            ("200 OK", br#"{"ok":true}"#.to_vec())
                        }
                        _ => ("404 Not Found", br#"{"error":"not_found"}"#.to_vec()),
                    };

                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                        resp_json.len()
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                    let _ = stream.write_all(&resp_json).await;
                });
            }
        });

        (hub_url, state)
    }

    #[tokio::test]
    async fn storage_agent_enrolls_via_pair_code_and_pushes_incremental_diffs_and_heartbeats() {
        let pair_code_holder = Arc::new(Mutex::new(String::new()));
        let (hub_url, hub_state) = spawn_mock_primary_hub(Arc::clone(&pair_code_holder)).await;
        let pair_code = pair_code_holder.lock().await.clone();

        let temp_root = std::env::temp_dir().join(format!(
            "umh_host_storage_agent_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let data_dir = temp_root.join("data");
        let watch_dir = temp_root.join("media");
        fs::create_dir_all(&data_dir).expect("mkdir data");
        fs::create_dir_all(&watch_dir).expect("mkdir watch");
        fs::write(watch_dir.join("film.mkv"), b"sample-video-bytes").expect("write film");

        let agent_kp = DeviceIdentityKeypair::generate();
        let cfg = StorageAgentConfig {
            hub_url: hub_url.clone(),
            pair_code: Some(pair_code),
            agent_name: "Studio-NAS-Agent".to_string(),
            advertise_endpoint: Some("http://192.168.1.99:8090".to_string()),
            tailscale_node: None,
            watched_roots: vec![AgentWatchedRoot::from_path(&watch_dir)],
            heartbeat_interval_secs: 10,
        };

        let pairing = ensure_agent_enrolled(&cfg, &agent_kp, &data_dir)
            .await
            .expect("agent enrolls cleanly");
        assert!(data_dir.join(PAIRING_STATE_FILE).exists());
        assert_eq!(
            pairing.hub_visual_fingerprint,
            hub_state.lock().await.hub_kp.visual_fingerprint()
        );

        let mut tracker = AgentLocalIndexTracker::new(agent_kp.device_id());
        let c1 = run_agent_sync_cycle(&cfg, &pairing, &agent_kp, &mut tracker, unix_now_secs())
            .await
            .expect("cycle 1");
        assert_eq!(c1.sequence_no, 1);
        assert_eq!(c1.deltas_pushed, 1);
        assert_eq!(c1.tracked_files, 1);

        // Modify directory: add second file & remove film.mkv -> pushed as incremental diff
        fs::remove_file(watch_dir.join("film.mkv")).expect("rm old");
        fs::write(watch_dir.join("photo.jpg"), b"sample-jpg").expect("write photo");
        let c2 = run_agent_sync_cycle(&cfg, &pairing, &agent_kp, &mut tracker, unix_now_secs())
            .await
            .expect("cycle 2");
        assert_eq!(c2.sequence_no, 2);
        assert_eq!(c2.deltas_pushed, 2);

        let guard = hub_state.lock().await;
        assert_eq!(guard.heartbeats.len(), 2);
        let mirror = guard.mirror.as_ref().expect("mirror initialized");
        assert_eq!(mirror.sequence_no(), 2);
        assert_eq!(mirror.entries().len(), 1);
        assert!(mirror.entries().keys().any(|(_, rel)| rel == "photo.jpg"));

        drop(guard);
        let _ = fs::remove_dir_all(&temp_root);
    }
}
