//! Cross-device BLAKE3 chunk-delta folder sync engine for `umh-sdk` & `umh-cli sync` (`Subphase 5.2.2`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{Result as SdkResult, SdkError, UmhClient};
use serde::{Deserialize, Serialize};
use umh_core::sync::{
    b64_decode, b64_encode, build_delta_upload_plan, clamp_chunk_size,
    compute_file_manifest_chunks, format_conflict_filename, SyncDeltaOp, SyncDeltaUploadRequest,
    SyncFileEntry,
};

const SYNC_STATE_FILENAME: &str = ".umh-sync-state.json";

/// Direction policy for `umh-cli sync` and SDK folder synchronization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncDirection {
    /// Push local changes & conflicts to the Hub only.
    Push,
    /// Pull remote changes & conflicts from the Hub only.
    Pull,
    /// Synchronize both directions with BLAKE3 delta transfers and `.conflict` preservation.
    Bidirectional,
}

/// Configuration parameters controlling one sync pass.
#[derive(Debug, Clone)]
pub struct SyncRunConfig {
    /// Target Hub enrolled storage root ID.
    pub root_id: String,
    /// Local directory path to synchronize.
    pub local_dir: PathBuf,
    /// Virtual subdirectory prefix within `root_id` (default `/`).
    pub prefix: String,
    /// Device label embedded in conflict copies (e.g. `laptop-01`).
    pub device_id: String,
    /// Chunk granularity in bytes (`DEFAULT_SYNC_CHUNK_SIZE` = 64 KiB).
    pub chunk_size: usize,
    /// Sync direction (`Bidirectional` default).
    pub direction: SyncDirection,
    /// Preview actions without writing files or pushing chunks.
    pub dry_run: bool,
}

/// Summary metrics emitted after completing a `umh-cli sync` run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SyncSummary {
    /// Files skipped because local and remote BLAKE3 digests matched.
    pub files_unchanged: usize,
    /// Files uploaded to the Hub via chunk-delta transfer.
    pub files_pushed: usize,
    /// Files downloaded from the Hub via selective changed-chunk transfer.
    pub files_pulled: usize,
    /// Concurrent edit conflicts safely preserved with `.conflict` copies.
    pub conflicts_preserved: usize,
    /// Total logical file bytes synchronized.
    pub total_logical_bytes: u64,
    /// Literal network chunk bytes transmitted (`push` + `pull`).
    pub total_bytes_transferred: u64,
    /// Bytes reused locally or remotely without network transmission.
    pub total_bytes_reused: u64,
    /// Effective percentage of network bandwidth saved (`0.0..=100.0`).
    pub bandwidth_savings_percent: f64,
    /// Recorded conflict filenames created on Hub/local.
    pub conflict_paths: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct LocalSyncState {
    baselines: HashMap<String, String>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn load_local_state(local_dir: &Path) -> LocalSyncState {
    let p = local_dir.join(SYNC_STATE_FILENAME);
    match fs::read(&p) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => LocalSyncState::default(),
    }
}

fn save_local_state(local_dir: &Path, state: &LocalSyncState) -> std::io::Result<()> {
    let p = local_dir.join(SYNC_STATE_FILENAME);
    let data = serde_json::to_vec_pretty(state)?;
    fs::write(p, data)
}

fn normalize_prefix(raw: &str) -> String {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() || trimmed == "/" {
        "/".to_string()
    } else {
        format!("/{}", trimmed.trim_matches('/'))
    }
}

fn vfs_rel_to_local_path(local_dir: &Path, prefix: &str, vfs_rel_path: &str) -> PathBuf {
    let norm_prefix = normalize_prefix(prefix);
    let stripped = if norm_prefix == "/" {
        vfs_rel_path.trim_start_matches('/')
    } else {
        vfs_rel_path
            .strip_prefix(&norm_prefix)
            .unwrap_or(vfs_rel_path)
            .trim_start_matches('/')
    };
    let mut out = local_dir.to_path_buf();
    for seg in stripped
        .split('/')
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
    {
        out.push(seg);
    }
    out
}

fn scan_local_files(local_dir: &Path, prefix: &str) -> std::io::Result<BTreeMap<String, PathBuf>> {
    let mut map = BTreeMap::new();
    let norm_prefix = normalize_prefix(prefix);
    let mut stack = vec![(local_dir.to_path_buf(), String::new())];

    while let Some((dir, rel_sub)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for item in rd.flatten() {
            let name = item.file_name().to_string_lossy().to_string();
            if name == SYNC_STATE_FILENAME
                || name == ".umh-versions"
                || name.starts_with(".umh_sync_tmp_")
            {
                continue;
            }
            let Ok(meta) = item.metadata() else {
                continue;
            };
            let next_sub = if rel_sub.is_empty() {
                name.clone()
            } else {
                format!("{rel_sub}/{name}")
            };
            if meta.is_dir() {
                stack.push((item.path(), next_sub));
            } else if meta.is_file() {
                let vfs_path = if norm_prefix == "/" {
                    format!("/{next_sub}")
                } else {
                    format!("{norm_prefix}/{next_sub}")
                };
                map.insert(vfs_path, item.path());
            }
        }
    }
    Ok(map)
}

fn build_inline_fallback_plan(
    local_path: &Path,
    chunk_size: usize,
) -> std::io::Result<(u64, String, Vec<SyncDeltaOp>)> {
    let cs = clamp_chunk_size(Some(chunk_size));
    let (total_size, final_blake3, metas) = compute_file_manifest_chunks(local_path, cs)?;
    let mut f = File::open(local_path)?;
    let mut ops = Vec::with_capacity(metas.len().max(1));
    for m in metas {
        let mut raw = vec![0u8; m.len as usize];
        f.seek(SeekFrom::Start(m.offset))?;
        f.read_exact(&mut raw)?;
        ops.push(SyncDeltaOp::Inline {
            len: m.len,
            blake3: m.blake3,
            data_base64: b64_encode(&raw),
        });
    }
    Ok((total_size, final_blake3, ops))
}

async fn pull_remote_file_delta(
    client: &UmhClient,
    root_id: &str,
    local_path: &Path,
    remote: &SyncFileEntry,
    chunk_size: usize,
) -> SdkResult<(u64, u64)> {
    let mut local_by_hash: HashMap<String, (u64, u64)> = HashMap::new();
    let have_local = if local_path.is_file() {
        if let Ok((_, _, local_chunks)) = compute_file_manifest_chunks(local_path, chunk_size) {
            for lc in local_chunks {
                local_by_hash.insert(lc.blake3, (lc.offset, lc.len));
            }
            true
        } else {
            false
        }
    } else {
        false
    };

    let mut missing_indices = Vec::new();
    for rc in &remote.chunks {
        let matched = have_local
            && local_by_hash
                .get(&rc.blake3)
                .is_some_and(|&(_, l)| l == rc.len);
        if !matched {
            missing_indices.push(rc.index);
        }
    }

    let fetched = if missing_indices.is_empty() && !remote.chunks.is_empty() {
        Vec::new()
    } else {
        let arg = if missing_indices.is_empty() {
            None
        } else {
            Some(missing_indices.as_slice())
        };
        let pull_resp = client
            .pull_sync_chunks(root_id, &remote.rel_path, arg, Some(chunk_size))
            .await?;
        pull_resp.chunks
    };

    let mut fetched_map: HashMap<u32, Vec<u8>> = HashMap::new();
    let mut bytes_transferred = 0u64;
    let mut bytes_reused = 0u64;
    for ch in fetched {
        let decoded = b64_decode(&ch.data_base64).map_err(|e| SdkError::Http {
            status: 500,
            message: format!("Invalid remote chunk base64: {e}"),
        })?;
        bytes_transferred += decoded.len() as u64;
        fetched_map.insert(ch.index, decoded);
    }

    if let Some(parent) = local_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = local_path.with_extension("umh_sync_tmp");
    let mut out = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&tmp_path)?;
    let mut src_opt = if have_local {
        File::open(local_path).ok()
    } else {
        None
    };

    let mut hasher = blake3::Hasher::new();
    for rc in &remote.chunks {
        if let Some(bytes) = fetched_map.get(&rc.index) {
            out.write_all(bytes)?;
            hasher.update(bytes);
        } else if let Some((off, len)) = local_by_hash.get(&rc.blake3).copied() {
            let Some(ref mut sf) = src_opt else {
                return Err(SdkError::Http {
                    status: 500,
                    message: "Local baseline missing for chunk reuse".to_string(),
                });
            };
            let mut slice = vec![0u8; len as usize];
            sf.seek(SeekFrom::Start(off))?;
            sf.read_exact(&mut slice)?;
            out.write_all(&slice)?;
            hasher.update(&slice);
            bytes_reused += len;
        }
    }
    out.flush()?;
    drop(out);
    drop(src_opt);

    let got_hash = hasher.finalize().to_hex().to_string();
    if got_hash != remote.file_blake3 {
        let _ = fs::remove_file(&tmp_path);
        return Err(SdkError::Http {
            status: 500,
            message: format!(
                "Reconstructed pull digest mismatch for '{}': expected {}, got {got_hash}",
                remote.rel_path, remote.file_blake3
            ),
        });
    }

    if local_path.exists() {
        let _ = fs::remove_file(local_path);
    }
    fs::rename(&tmp_path, local_path)?;
    Ok((bytes_transferred, bytes_reused))
}

/// Synchronizes `config.local_dir` with `(config.root_id, config.prefix)` over direct HTTP or encrypted Blind Relay.
pub async fn run_folder_sync(client: &UmhClient, config: &SyncRunConfig) -> SdkResult<SyncSummary> {
    fs::create_dir_all(&config.local_dir)?;
    let chunk_size = clamp_chunk_size(Some(config.chunk_size));
    let mut state = load_local_state(&config.local_dir);

    let manifest = client
        .get_sync_manifest(&config.root_id, Some(&config.prefix), Some(chunk_size))
        .await?;
    let remote_map: BTreeMap<String, SyncFileEntry> = manifest
        .files
        .into_iter()
        .map(|f| (f.rel_path.clone(), f))
        .collect();
    let local_map = scan_local_files(&config.local_dir, &config.prefix)?;

    let mut summary = SyncSummary::default();

    for (rel_path, local_path) in &local_map {
        let (local_size, local_hash, _) = compute_file_manifest_chunks(local_path, chunk_size)?;
        let remote_opt = remote_map.get(rel_path);
        let baseline = state.baselines.get(rel_path).cloned();

        match remote_opt {
            Some(remote) if remote.file_blake3 == local_hash => {
                summary.files_unchanged += 1;
                summary.total_logical_bytes += local_size;
                summary.total_bytes_reused += local_size;
                state.baselines.insert(rel_path.clone(), local_hash);
            }
            Some(remote)
                if config.direction == SyncDirection::Pull
                    || (config.direction == SyncDirection::Bidirectional
                        && baseline.as_deref() == Some(local_hash.as_str())) =>
            {
                summary.total_logical_bytes += remote.size_bytes;
                if config.dry_run {
                    summary.files_pulled += 1;
                    continue;
                }
                let (tx, reused) =
                    pull_remote_file_delta(client, &config.root_id, local_path, remote, chunk_size)
                        .await?;
                summary.files_pulled += 1;
                summary.total_bytes_transferred += tx;
                summary.total_bytes_reused += reused;
                state
                    .baselines
                    .insert(rel_path.clone(), remote.file_blake3.clone());
            }
            Some(remote) => {
                if config.direction == SyncDirection::Pull {
                    let conflict_vfs =
                        format_conflict_filename(rel_path, &config.device_id, now_secs());
                    let conflict_local =
                        vfs_rel_to_local_path(&config.local_dir, &config.prefix, &conflict_vfs);
                    if !config.dry_run {
                        if let Some(p) = conflict_local.parent() {
                            fs::create_dir_all(p)?;
                        }
                        fs::copy(local_path, &conflict_local)?;
                        let (tx, reused) = pull_remote_file_delta(
                            client,
                            &config.root_id,
                            local_path,
                            remote,
                            chunk_size,
                        )
                        .await?;
                        summary.total_bytes_transferred += tx;
                        summary.total_bytes_reused += reused;
                        summary.files_pulled += 1;
                        state
                            .baselines
                            .insert(rel_path.clone(), remote.file_blake3.clone());
                    }
                    summary.conflicts_preserved += 1;
                    summary.conflict_paths.push(conflict_vfs);
                    continue;
                }

                let plan = build_delta_upload_plan(local_path, Some(remote), chunk_size)?;
                summary.total_logical_bytes += plan.total_size_bytes;
                if config.dry_run {
                    summary.files_pushed += 1;
                    continue;
                }

                let expected_base = baseline.clone();
                let req = SyncDeltaUploadRequest {
                    root_id: config.root_id.clone(),
                    rel_path: rel_path.clone(),
                    total_size_bytes: plan.total_size_bytes,
                    chunk_size,
                    expected_base_blake3: expected_base.clone(),
                    final_blake3: plan.final_blake3.clone(),
                    device_id: Some(config.device_id.clone()),
                    ops: plan.ops,
                };

                let resp = match client.push_sync_delta(&req).await {
                    Ok(r) => r,
                    Err(SdkError::Http { status: 409, .. }) => {
                        let (tot, fin, inline_ops) =
                            build_inline_fallback_plan(local_path, chunk_size)?;
                        let retry_req = SyncDeltaUploadRequest {
                            root_id: config.root_id.clone(),
                            rel_path: rel_path.clone(),
                            total_size_bytes: tot,
                            chunk_size,
                            expected_base_blake3: expected_base.clone(),
                            final_blake3: fin,
                            device_id: Some(config.device_id.clone()),
                            ops: inline_ops,
                        };
                        client.push_sync_delta(&retry_req).await?
                    }
                    Err(e) => return Err(e),
                };

                summary.total_bytes_transferred += resp.bytes_transferred;
                summary.total_bytes_reused += resp.bytes_reused;
                summary.files_pushed += 1;

                if resp.status == "conflict_preserved" {
                    summary.conflicts_preserved += 1;
                    if let Some(ref cpath) = resp.conflict_path {
                        summary.conflict_paths.push(cpath.clone());
                        let conflict_local =
                            vfs_rel_to_local_path(&config.local_dir, &config.prefix, cpath);
                        if let Some(p) = conflict_local.parent() {
                            fs::create_dir_all(p)?;
                        }
                        fs::copy(local_path, &conflict_local)?;
                        state
                            .baselines
                            .insert(cpath.clone(), resp.file_blake3.clone());
                    }
                    if config.direction == SyncDirection::Bidirectional {
                        let (tx, reused) = pull_remote_file_delta(
                            client,
                            &config.root_id,
                            local_path,
                            remote,
                            chunk_size,
                        )
                        .await?;
                        summary.files_pulled += 1;
                        summary.total_bytes_transferred += tx;
                        summary.total_bytes_reused += reused;
                        summary.total_logical_bytes += remote.size_bytes;
                        state
                            .baselines
                            .insert(rel_path.clone(), remote.file_blake3.clone());
                    }
                } else {
                    state.baselines.insert(rel_path.clone(), resp.file_blake3);
                }
            }
            None => {
                if config.direction == SyncDirection::Pull {
                    continue;
                }
                let plan = build_delta_upload_plan(local_path, None, chunk_size)?;
                summary.total_logical_bytes += plan.total_size_bytes;
                if config.dry_run {
                    summary.files_pushed += 1;
                    continue;
                }
                let req = SyncDeltaUploadRequest {
                    root_id: config.root_id.clone(),
                    rel_path: rel_path.clone(),
                    total_size_bytes: plan.total_size_bytes,
                    chunk_size,
                    expected_base_blake3: None,
                    final_blake3: plan.final_blake3,
                    device_id: Some(config.device_id.clone()),
                    ops: plan.ops,
                };
                let resp = client.push_sync_delta(&req).await?;
                summary.files_pushed += 1;
                summary.total_bytes_transferred += resp.bytes_transferred;
                summary.total_bytes_reused += resp.bytes_reused;
                state.baselines.insert(rel_path.clone(), resp.file_blake3);
            }
        }
    }

    if config.direction != SyncDirection::Push {
        for (rel_path, remote) in &remote_map {
            if local_map.contains_key(rel_path) {
                continue;
            }
            let local_path = vfs_rel_to_local_path(&config.local_dir, &config.prefix, rel_path);
            summary.total_logical_bytes += remote.size_bytes;
            if config.dry_run {
                summary.files_pulled += 1;
                continue;
            }
            let (tx, reused) =
                pull_remote_file_delta(client, &config.root_id, &local_path, remote, chunk_size)
                    .await?;
            summary.files_pulled += 1;
            summary.total_bytes_transferred += tx;
            summary.total_bytes_reused += reused;
            state
                .baselines
                .insert(rel_path.clone(), remote.file_blake3.clone());
        }
    }

    if !config.dry_run {
        save_local_state(&config.local_dir, &state)?;
    }

    let denom = summary.total_bytes_transferred + summary.total_bytes_reused;
    summary.bandwidth_savings_percent = if denom > 0 {
        ((summary.total_bytes_reused as f64 / denom as f64) * 1000.0).round() / 10.0
    } else {
        100.0
    };

    Ok(summary)
}
