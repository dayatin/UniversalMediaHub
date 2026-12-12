//! `umh-agent` Incremental Local Folder Indexing, Signed Diff Push & Mutual-Auth Heartbeat (`Subphase 3.1.1`).
//!
//! Enables a lightweight `StorageAgent` node (`umh-host --role StorageAgent`) to walk watched local
//! directories incrementally without following symlinks, compute streaming BLAKE3 file checksums only
//! on new or modified files, emit Ed25519-signed [`AgentIndexDiffBatch`] deltas, and prove live
//! availability via signed [`AgentHeartbeatMessage`] frames.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use umh_crypto::identity::DeviceIdentityKeypair;

use crate::error::{FederationError, FederationResult};

/// Maximum single file read buffer used for streaming BLAKE3 computation (`64 KiB`).
const HASH_READ_BUF_BYTES: usize = 64 * 1024;

/// Local directory exposed by a `StorageAgent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentWatchedRoot {
    /// Deterministic root identifier scoped to this agent.
    pub root_id: String,
    /// Human-readable display name.
    pub root_name: String,
    /// Local filesystem directory path watched by the agent.
    pub local_path: PathBuf,
}

impl AgentWatchedRoot {
    /// Constructs an [`AgentWatchedRoot`] with a stable deterministic ID derived from the canonical path.
    #[must_use]
    pub fn from_path(path: impl Into<PathBuf>) -> Self {
        let local_path = path.into();
        let canonical = fs::canonicalize(&local_path).unwrap_or_else(|_| local_path.clone());
        let raw_name = local_path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("storage")
            .to_string();
        let hash = blake3::hash(canonical.to_string_lossy().as_bytes());
        let short_hex = hex::encode(&hash.as_bytes()[..4]);
        let slug: String = raw_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let root_id = format!("agent-{}-{short_hex}", slug.trim_matches('-'));
        Self {
            root_id,
            root_name: raw_name,
            local_path,
        }
    }
}

/// Snapshot metadata for an individual file indexed by a `StorageAgent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStorageFileEntry {
    /// Forward-slash relative path within its watched root.
    pub relative_path: String,
    /// File length in bytes.
    pub size_bytes: u64,
    /// Last modification timestamp in Unix seconds.
    pub modified_unix_secs: u64,
    /// BLAKE3 digest in lowercase hex (`64` chars).
    pub blake3_hash: String,
    /// True if entry denotes a folder (only files are emitted by default).
    pub is_directory: bool,
}

/// Incremental mutation kind inside an [`AgentIndexDiffBatch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentIndexDiffKind {
    /// File added or modified since the previous sequence.
    Upsert,
    /// File removed from the watched root since the previous sequence.
    Delete,
}

/// Single incremental delta entry belonging to a watched root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentIndexDiffEntry {
    /// Source watched root ID on the agent.
    pub root_id: String,
    /// Friendly root label.
    pub root_name: String,
    /// Change kind (`upsert` or `delete`).
    pub kind: AgentIndexDiffKind,
    /// Affected file metadata.
    pub entry: AgentStorageFileEntry,
}

/// Signed incremental local folder index delta batch pushed from `StorageAgent` to Primary Hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentIndexDiffBatch {
    /// Canonical agent DeviceId.
    pub agent_device_id: String,
    /// Monotonically increasing sequence counter starting at `1`.
    pub sequence_no: u64,
    /// Root state digest prior to applying [`Self::deltas`].
    pub prev_digest_hex: String,
    /// Root state digest after applying [`Self::deltas`].
    pub root_digest_hex: String,
    /// Batch generation timestamp in Unix seconds.
    pub timestamp_sec: u64,
    /// Total file entries tracked by the agent after this batch.
    pub total_tracked_files: usize,
    /// Incremental adds, updates, and deletions since `sequence_no - 1`.
    pub deltas: Vec<AgentIndexDiffEntry>,
    /// Ed25519 signature computed over [`Self::signing_digest`].
    pub signature_hex: String,
}

impl AgentIndexDiffBatch {
    /// Computes the deterministic BLAKE3 digest signed by the agent's Ed25519 keypair.
    #[must_use]
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"UMH_AGENT_DIFF_V1:");
        hasher.update(self.agent_device_id.as_bytes());
        hasher.update(b":");
        hasher.update(&self.sequence_no.to_be_bytes());
        hasher.update(b":");
        hasher.update(self.prev_digest_hex.as_bytes());
        hasher.update(b":");
        hasher.update(self.root_digest_hex.as_bytes());
        hasher.update(b":");
        hasher.update(&self.timestamp_sec.to_be_bytes());
        hasher.update(b":");
        hasher.update(&(self.total_tracked_files as u64).to_be_bytes());
        for d in &self.deltas {
            hasher.update(b"|");
            hasher.update(d.root_id.as_bytes());
            hasher.update(match d.kind {
                AgentIndexDiffKind::Upsert => b"+",
                AgentIndexDiffKind::Delete => b"-",
            });
            hasher.update(d.entry.relative_path.as_bytes());
            hasher.update(b":");
            hasher.update(d.entry.blake3_hash.as_bytes());
            hasher.update(&d.entry.size_bytes.to_be_bytes());
        }
        *hasher.finalize().as_bytes()
    }

    /// Signs the batch using the agent's long-term Ed25519 keypair.
    pub fn sign(&mut self, keypair: &DeviceIdentityKeypair) {
        let digest = self.signing_digest();
        self.signature_hex = hex::encode(keypair.sign(&digest));
    }

    /// Verifies the batch Ed25519 signature against the enrolled agent's public key hex.
    ///
    /// # Errors
    /// Returns `FederationError::SignatureInvalid` if verification fails.
    pub fn verify(&self, agent_ed25519_public_hex: &str) -> FederationResult<()> {
        let pub_bytes = decode_fixed_hex::<32>(agent_ed25519_public_hex)?;
        let sig_bytes = decode_fixed_hex::<64>(&self.signature_hex)?;
        let digest = self.signing_digest();
        DeviceIdentityKeypair::verify(&pub_bytes, &digest, &sig_bytes)
            .map_err(|e| FederationError::SignatureInvalid(e.to_string()))
    }
}

/// Signed mutual-authentication heartbeat published periodically by a `StorageAgent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentHeartbeatMessage {
    /// Canonical agent DeviceId.
    pub agent_device_id: String,
    /// Agent display name.
    pub agent_name: String,
    /// Optional local/Tailscale HTTP URL where direct peer streaming connects.
    pub advertise_endpoint: Option<String>,
    /// Agent X25519 agreement public key in hex.
    pub x25519_public_hex: String,
    /// Optional Tailscale MagicDNS node FQDN.
    pub tailscale_node: Option<String>,
    /// Negotiated transport identity label (`noise_x25519` or `tailscale_mtls`).
    pub transport_mode: String,
    /// Latest local index sequence number.
    pub sequence_no: u64,
    /// Current deterministic BLAKE3 digest of all watched local files.
    pub root_digest_hex: String,
    /// Number of watched local directories.
    pub watched_root_count: usize,
    /// Number of tracked files across all watched directories.
    pub tracked_file_count: usize,
    /// Current agent clock in Unix seconds.
    pub timestamp_sec: u64,
    /// Agent process uptime in seconds.
    pub uptime_secs: u64,
    /// Ed25519 signature computed over [`Self::signing_digest`].
    pub signature_hex: String,
}

impl AgentHeartbeatMessage {
    /// Computes the deterministic BLAKE3 digest signed by the agent's Ed25519 keypair.
    #[must_use]
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"UMH_AGENT_HEARTBEAT_V1:");
        hasher.update(self.agent_device_id.as_bytes());
        hasher.update(b":");
        hasher.update(self.agent_name.as_bytes());
        hasher.update(b":");
        hasher.update(self.x25519_public_hex.as_bytes());
        hasher.update(b":");
        hasher.update(self.transport_mode.as_bytes());
        hasher.update(b":");
        hasher.update(&self.sequence_no.to_be_bytes());
        hasher.update(b":");
        hasher.update(self.root_digest_hex.as_bytes());
        hasher.update(b":");
        hasher.update(&self.timestamp_sec.to_be_bytes());
        hasher.update(b":");
        hasher.update(&self.uptime_secs.to_be_bytes());
        *hasher.finalize().as_bytes()
    }

    /// Builds and signs a heartbeat message from live agent identity and index telemetry.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn build_signed(
        agent_keypair: &DeviceIdentityKeypair,
        agent_name: String,
        advertise_endpoint: Option<String>,
        tailscale_node: Option<String>,
        transport_mode: String,
        sequence_no: u64,
        root_digest_hex: String,
        watched_root_count: usize,
        tracked_file_count: usize,
        timestamp_sec: u64,
        uptime_secs: u64,
    ) -> Self {
        let pub_id = agent_keypair.public_identity();
        let mut msg = Self {
            agent_device_id: pub_id.device_id,
            agent_name,
            advertise_endpoint,
            x25519_public_hex: hex::encode(pub_id.agreement_public),
            tailscale_node,
            transport_mode,
            sequence_no,
            root_digest_hex,
            watched_root_count,
            tracked_file_count,
            timestamp_sec,
            uptime_secs,
            signature_hex: String::new(),
        };
        let digest = msg.signing_digest();
        msg.signature_hex = hex::encode(agent_keypair.sign(&digest));
        msg
    }

    /// Verifies the heartbeat Ed25519 signature against the enrolled agent's public key hex.
    ///
    /// # Errors
    /// Returns `FederationError::SignatureInvalid` if signature verification fails.
    pub fn verify(&self, agent_ed25519_public_hex: &str) -> FederationResult<()> {
        let pub_bytes = decode_fixed_hex::<32>(agent_ed25519_public_hex)?;
        let sig_bytes = decode_fixed_hex::<64>(&self.signature_hex)?;
        let digest = self.signing_digest();
        DeviceIdentityKeypair::verify(&pub_bytes, &digest, &sig_bytes)
            .map_err(|e| FederationError::SignatureInvalid(e.to_string()))
    }
}

/// Computes a deterministic Merkle-like BLAKE3 digest over the sorted tracked file state.
#[must_use]
pub fn compute_agent_index_digest(
    entries: &BTreeMap<(String, String), (String, AgentStorageFileEntry)>,
) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"UMH_AGENT_ROOT_DIGEST_V1:");
    for ((root_id, rel_path), (_root_name, entry)) in entries {
        hasher.update(root_id.as_bytes());
        hasher.update(b"/");
        hasher.update(rel_path.as_bytes());
        hasher.update(b":");
        hasher.update(entry.blake3_hash.as_bytes());
        hasher.update(&entry.size_bytes.to_be_bytes());
        hasher.update(&entry.modified_unix_secs.to_be_bytes());
        hasher.update(b"\n");
    }
    hex::encode(hasher.finalize().as_bytes())
}

/// Incremental folder scanner & state tracker executed by `umh-host --role StorageAgent`.
#[derive(Debug, Clone)]
pub struct AgentLocalIndexTracker {
    agent_device_id: String,
    sequence_no: u64,
    current_digest_hex: String,
    entries: BTreeMap<(String, String), (String, AgentStorageFileEntry)>,
}

impl AgentLocalIndexTracker {
    /// Initializes an empty incremental folder index tracker for `agent_device_id`.
    #[must_use]
    pub fn new(agent_device_id: String) -> Self {
        let entries = BTreeMap::new();
        let current_digest_hex = compute_agent_index_digest(&entries);
        Self {
            agent_device_id,
            sequence_no: 0,
            current_digest_hex,
            entries,
        }
    }

    /// Current monotonically increasing sequence counter (`0` prior to first scan).
    #[must_use]
    pub fn sequence_no(&self) -> u64 {
        self.sequence_no
    }

    /// Current deterministic BLAKE3 digest of all tracked files.
    #[must_use]
    pub fn current_digest_hex(&self) -> &str {
        &self.current_digest_hex
    }

    /// Number of tracked files currently indexed across watched folders.
    #[must_use]
    pub fn tracked_file_count(&self) -> usize {
        self.entries.len()
    }

    /// Incrementally scans `roots` without following symlinks and signs an [`AgentIndexDiffBatch`].
    ///
    /// Unchanged files (same `size_bytes` and `modified_unix_secs`) reuse their previously computed
    /// BLAKE3 hash without re-reading disk contents.
    ///
    /// # Errors
    /// Returns `FederationError::Internal` if filesystem traversal fails critically.
    pub fn scan_and_sign_diff(
        &mut self,
        agent_keypair: &DeviceIdentityKeypair,
        roots: &[AgentWatchedRoot],
        now_sec: u64,
    ) -> FederationResult<AgentIndexDiffBatch> {
        let mut next_entries: BTreeMap<(String, String), (String, AgentStorageFileEntry)> =
            BTreeMap::new();
        let mut seen_keys: HashSet<(String, String)> = HashSet::new();
        let mut deltas: Vec<AgentIndexDiffEntry> = Vec::new();

        for root in roots {
            if !root.local_path.exists() {
                continue;
            }
            let mut queue: VecDeque<PathBuf> = VecDeque::new();
            queue.push_back(root.local_path.clone());

            while let Some(dir_path) = queue.pop_front() {
                let Ok(read_dir) = fs::read_dir(&dir_path) else {
                    continue;
                };
                for entry_res in read_dir {
                    let Ok(dir_entry) = entry_res else {
                        continue;
                    };
                    let path = dir_entry.path();
                    let file_name = dir_entry.file_name();
                    let name_lossy = file_name.to_string_lossy();
                    if name_lossy.starts_with(".umh-") || name_lossy == ".git" {
                        continue;
                    }

                    // Physical containment: refuse to follow symbolic links or junctions.
                    let Ok(sym_meta) = fs::symlink_metadata(&path) else {
                        continue;
                    };
                    if sym_meta.file_type().is_symlink() {
                        continue;
                    }

                    if sym_meta.is_dir() {
                        queue.push_back(path);
                        continue;
                    }
                    if !sym_meta.is_file() {
                        continue;
                    }

                    let Ok(rel) = path.strip_prefix(&root.local_path) else {
                        continue;
                    };
                    let rel_str = rel
                        .iter()
                        .map(|comp| comp.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/");
                    if rel_str.is_empty() {
                        continue;
                    }

                    let size_bytes = sym_meta.len();
                    let modified_unix_secs = sym_meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_secs());

                    let key = (root.root_id.clone(), rel_str.clone());
                    seen_keys.insert(key.clone());

                    let reuse_existing = self.entries.get(&key).and_then(|(_, prev)| {
                        if prev.size_bytes == size_bytes
                            && prev.modified_unix_secs == modified_unix_secs
                        {
                            Some(prev.clone())
                        } else {
                            None
                        }
                    });

                    let entry = match reuse_existing {
                        Some(existing) => existing,
                        None => {
                            let blake3_hash = stream_blake3_hex(&path)?;
                            let item = AgentStorageFileEntry {
                                relative_path: rel_str,
                                size_bytes,
                                modified_unix_secs,
                                blake3_hash,
                                is_directory: false,
                            };
                            deltas.push(AgentIndexDiffEntry {
                                root_id: root.root_id.clone(),
                                root_name: root.root_name.clone(),
                                kind: AgentIndexDiffKind::Upsert,
                                entry: item.clone(),
                            });
                            item
                        }
                    };

                    next_entries.insert(key, (root.root_name.clone(), entry));
                }
            }
        }

        for (old_key, (old_root_name, old_entry)) in &self.entries {
            if !seen_keys.contains(old_key) {
                deltas.push(AgentIndexDiffEntry {
                    root_id: old_key.0.clone(),
                    root_name: old_root_name.clone(),
                    kind: AgentIndexDiffKind::Delete,
                    entry: old_entry.clone(),
                });
            }
        }

        let prev_digest_hex = self.current_digest_hex.clone();
        let root_digest_hex = compute_agent_index_digest(&next_entries);
        self.entries = next_entries;
        self.current_digest_hex = root_digest_hex.clone();
        self.sequence_no = self.sequence_no.saturating_add(1);

        let mut batch = AgentIndexDiffBatch {
            agent_device_id: self.agent_device_id.clone(),
            sequence_no: self.sequence_no,
            prev_digest_hex,
            root_digest_hex,
            timestamp_sec: now_sec,
            total_tracked_files: self.entries.len(),
            deltas,
            signature_hex: String::new(),
        };
        batch.sign(agent_keypair);
        Ok(batch)
    }
}

/// Primary Hub replica state reconstructing an enrolled agent's remote index strictly from signed diffs.
#[derive(Debug, Clone)]
pub struct AgentHubIndexMirror {
    agent_device_id: String,
    agent_ed25519_public_hex: String,
    sequence_no: u64,
    root_digest_hex: String,
    entries: BTreeMap<(String, String), (String, AgentStorageFileEntry)>,
}

impl AgentHubIndexMirror {
    /// Initializes an empty Hub-side index mirror bound to an enrolled agent's Ed25519 public key.
    #[must_use]
    pub fn new(agent_device_id: String, agent_ed25519_public_hex: String) -> Self {
        let entries = BTreeMap::new();
        let root_digest_hex = compute_agent_index_digest(&entries);
        Self {
            agent_device_id,
            agent_ed25519_public_hex,
            sequence_no: 0,
            root_digest_hex,
            entries,
        }
    }

    /// Verifies and applies an incoming [`AgentIndexDiffBatch`] atomically.
    ///
    /// Enforces Ed25519 signature authenticity, monotonic sequence continuity (`expected sequence_no + 1`),
    /// `prev_digest_hex` matching, and post-apply `root_digest_hex` integrity.
    ///
    /// # Errors
    /// Returns `FederationError` if signature, sequence, or digest verification fails.
    pub fn apply_diff_batch(&mut self, batch: &AgentIndexDiffBatch) -> FederationResult<usize> {
        if batch.agent_device_id != self.agent_device_id {
            return Err(FederationError::SignatureInvalid(
                "Agent diff batch device_id mismatch".to_string(),
            ));
        }
        batch.verify(&self.agent_ed25519_public_hex)?;

        let expected_seq = self.sequence_no.saturating_add(1);
        if batch.sequence_no != expected_seq {
            return Err(FederationError::Internal(format!(
                "Agent index sequence mismatch: expected {expected_seq}, got {}",
                batch.sequence_no
            )));
        }
        if batch.prev_digest_hex != self.root_digest_hex {
            return Err(FederationError::Internal(
                "Agent diff prev_digest_hex mismatch".to_string(),
            ));
        }

        let mut staged = self.entries.clone();
        for delta in &batch.deltas {
            let key = (delta.root_id.clone(), delta.entry.relative_path.clone());
            match delta.kind {
                AgentIndexDiffKind::Upsert => {
                    staged.insert(key, (delta.root_name.clone(), delta.entry.clone()));
                }
                AgentIndexDiffKind::Delete => {
                    staged.remove(&key);
                }
            }
        }

        let computed = compute_agent_index_digest(&staged);
        if computed != batch.root_digest_hex {
            return Err(FederationError::SignatureInvalid(
                "Agent diff post-apply root_digest_hex mismatch".to_string(),
            ));
        }

        self.entries = staged;
        self.sequence_no = batch.sequence_no;
        self.root_digest_hex = computed;
        Ok(batch.deltas.len())
    }

    /// Lists all files currently mirrored for this `StorageAgent`.
    #[must_use]
    pub fn entries(&self) -> &BTreeMap<(String, String), (String, AgentStorageFileEntry)> {
        &self.entries
    }

    /// Returns the latest verified sequence counter.
    #[must_use]
    pub fn sequence_no(&self) -> u64 {
        self.sequence_no
    }
}

fn stream_blake3_hex(path: &Path) -> FederationResult<String> {
    let mut file = File::open(path).map_err(|e| {
        FederationError::Internal(format!(
            "Failed opening '{}' for BLAKE3 scan: {e}",
            path.display()
        ))
    })?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; HASH_READ_BUF_BYTES];
    loop {
        let n = file.read(&mut buf).map_err(|e| {
            FederationError::Internal(format!(
                "Failed reading '{}' during BLAKE3 scan: {e}",
                path.display()
            ))
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize().as_bytes()))
}

fn decode_fixed_hex<const N: usize>(raw: &str) -> FederationResult<[u8; N]> {
    let bytes = hex::decode(raw.trim())
        .map_err(|e| FederationError::SignatureInvalid(format!("Malformed hex string: {e}")))?;
    if bytes.len() != N {
        return Err(FederationError::SignatureInvalid(format!(
            "Invalid hex byte length: expected {N}, got {}",
            bytes.len()
        )));
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// Current Unix epoch seconds helper.
#[must_use]
pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incremental_tracker_emits_upserts_noops_and_deletes_verified_by_hub() {
        let agent_kp = DeviceIdentityKeypair::generate();
        let agent_pub_hex = hex::encode(agent_kp.signing_public());
        let root_dir = std::env::temp_dir().join(format!(
            "umh_agent_sync_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let sub_dir = root_dir.join("Shows");
        fs::create_dir_all(&sub_dir).expect("mkdir");
        let f1 = root_dir.join("movie.mkv");
        let f2 = sub_dir.join("ep01.mkv");
        fs::write(&f1, b"fake-mkv-payload-one").expect("write f1");
        fs::write(&f2, b"fake-ep-payload-two").expect("write f2");

        let watched = vec![AgentWatchedRoot::from_path(&root_dir)];
        let mut tracker = AgentLocalIndexTracker::new(agent_kp.device_id());
        let mut mirror = AgentHubIndexMirror::new(agent_kp.device_id(), agent_pub_hex.clone());

        // Scan 1: initial add of 2 files
        let b1 = tracker
            .scan_and_sign_diff(&agent_kp, &watched, 1_750_000_000)
            .expect("scan 1");
        assert_eq!(b1.sequence_no, 1);
        assert_eq!(b1.deltas.len(), 2);
        assert!(b1
            .deltas
            .iter()
            .all(|d| d.kind == AgentIndexDiffKind::Upsert));
        assert_eq!(mirror.apply_diff_batch(&b1).expect("apply 1"), 2);
        assert_eq!(mirror.entries().len(), 2);

        // Scan 2: unchanged folder emits 0 deltas while advancing signed sequence digest cleanly
        let b2 = tracker
            .scan_and_sign_diff(&agent_kp, &watched, 1_750_000_015)
            .expect("scan 2");
        assert_eq!(b2.sequence_no, 2);
        assert!(b2.deltas.is_empty());
        assert_eq!(mirror.apply_diff_batch(&b2).expect("apply 2"), 0);

        // Scan 3: delete ep01.mkv and add poster.jpg
        fs::remove_file(&f2).expect("remove f2");
        let f3 = root_dir.join("poster.jpg");
        fs::write(&f3, b"jpeg-bytes").expect("write f3");
        let b3 = tracker
            .scan_and_sign_diff(&agent_kp, &watched, 1_750_000_030)
            .expect("scan 3");
        assert_eq!(b3.sequence_no, 3);
        assert_eq!(b3.deltas.len(), 2);
        assert!(b3
            .deltas
            .iter()
            .any(|d| d.kind == AgentIndexDiffKind::Delete
                && d.entry.relative_path == "Shows/ep01.mkv"));
        assert!(
            b3.deltas
                .iter()
                .any(|d| d.kind == AgentIndexDiffKind::Upsert
                    && d.entry.relative_path == "poster.jpg")
        );
        assert_eq!(mirror.apply_diff_batch(&b3).expect("apply 3"), 2);
        assert_eq!(mirror.entries().len(), 2);

        // Heartbeat verification
        let hb = AgentHeartbeatMessage::build_signed(
            &agent_kp,
            "Home-PC-Agent".to_string(),
            Some("https://home.tailnet.ts.net".to_string()),
            Some("home.tailnet.ts.net".to_string()),
            "tailscale_mtls".to_string(),
            tracker.sequence_no(),
            tracker.current_digest_hex().to_string(),
            watched.len(),
            tracker.tracked_file_count(),
            1_750_000_031,
            31,
        );
        hb.verify(&agent_pub_hex).expect("heartbeat verifies");

        let _ = fs::remove_dir_all(&root_dir);
    }
}
