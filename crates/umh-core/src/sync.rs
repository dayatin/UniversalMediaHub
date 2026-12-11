//! Cross-Device BLAKE3 Chunk-Delta Folder Synchronization Primitives (`Subphase 5.2.2`).
//!
//! Provides deterministic chunking, single-pass full + per-chunk BLAKE3 digests,
//! delta upload operation planning, safe `.conflict` filename generation, and wire
//! contracts shared across `umh-api`, `umh-sdk`, and `umh-cli`.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Default BLAKE3 chunk size for folder delta sync (`64 KiB`).
pub const DEFAULT_SYNC_CHUNK_SIZE: usize = 64 * 1024;

/// Minimum configurable chunk size (`4 KiB`).
pub const MIN_SYNC_CHUNK_SIZE: usize = 4 * 1024;

/// Maximum configurable chunk size (`1 MiB`).
pub const MAX_SYNC_CHUNK_SIZE: usize = 1024 * 1024;

const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes arbitrary bytes to standard padded Base64.
#[must_use]
pub fn b64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ALPHABET[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Decodes standard padded Base64 back into raw bytes.
pub fn b64_decode(input: &str) -> Result<Vec<u8>, String> {
    let bytes: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if !bytes.len().is_multiple_of(4) {
        return Err("Invalid base64 input length".to_string());
    }

    fn val(b: u8) -> Result<u8, String> {
        match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("Invalid base64 byte: {b}")),
        }
    }

    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for group in bytes.as_chunks::<4>().0 {
        let pad = usize::from(group[2] == b'=') + usize::from(group[3] == b'=');
        let c0 = u32::from(val(group[0])?);
        let c1 = u32::from(val(group[1])?);
        let c2 = if group[2] == b'=' {
            0
        } else {
            u32::from(val(group[2])?)
        };
        let c3 = if group[3] == b'=' {
            0
        } else {
            u32::from(val(group[3])?)
        };
        let triple = (c0 << 18) | (c1 << 12) | (c2 << 6) | c3;
        out.push(((triple >> 16) & 0xFF) as u8);
        if pad < 2 {
            out.push(((triple >> 8) & 0xFF) as u8);
        }
        if pad == 0 {
            out.push((triple & 0xFF) as u8);
        }
    }
    Ok(out)
}

/// Normalizes a requested chunk size cleanly within safe bounds.
#[must_use]
pub fn clamp_chunk_size(requested: Option<usize>) -> usize {
    requested
        .unwrap_or(DEFAULT_SYNC_CHUNK_SIZE)
        .clamp(MIN_SYNC_CHUNK_SIZE, MAX_SYNC_CHUNK_SIZE)
}

/// Descriptor for one fixed-size slice inside a synchronized file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncChunkMeta {
    /// Zero-based sequential chunk index.
    pub index: u32,
    /// Byte offset from the start of the file.
    pub offset: u64,
    /// Actual byte length of this chunk (`<= chunk_size`).
    pub len: u64,
    /// Lowercase hex BLAKE3 digest of this chunk's bytes.
    pub blake3: String,
}

/// Synchronizable file descriptor within a Hub storage root manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncFileEntry {
    /// Normalized VFS relative path starting with `/` (e.g. `/Docs/Notes.txt`).
    pub rel_path: String,
    /// Total file length in bytes.
    pub size_bytes: u64,
    /// Last modification timestamp in milliseconds since UNIX epoch.
    pub modified_epoch_ms: u64,
    /// Full-file BLAKE3 lowercase hex digest.
    pub file_blake3: String,
    /// Chunk size used to produce `chunks`.
    pub chunk_size: usize,
    /// Ordered BLAKE3 chunk map enabling byte-level delta diffs.
    pub chunks: Vec<SyncChunkMeta>,
}

/// Complete manifest of files available for synchronization under `(root_id, prefix)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncManifest {
    /// Target Hub storage root identifier.
    pub root_id: String,
    /// Human-readable root display name.
    pub root_name: String,
    /// Subdirectory prefix scoped by this manifest (e.g. `/` or `/Work`).
    pub prefix: String,
    /// Chunk granularity in bytes used across entries.
    pub chunk_size: usize,
    /// Snapshot timestamp in seconds since UNIX epoch.
    pub generated_at_sec: u64,
    /// Access policy string (`ReadWrite` or `ReadOnly`).
    pub access_mode: String,
    /// Sorted list of regular files beneath `(root_id, prefix)`.
    pub files: Vec<SyncFileEntry>,
}

/// Individual reconstruction operation inside a client-to-Hub delta upload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SyncDeltaOp {
    /// Reuses an existing unchanged byte range on the destination Hub file verified by BLAKE3.
    ReuseExisting {
        /// Byte offset within the current remote file on the Hub.
        source_offset: u64,
        /// Byte length of the matched slice.
        len: u64,
        /// Expected BLAKE3 hex digest of the reused slice.
        blake3: String,
    },
    /// Uploads only the newly created or modified chunk bytes.
    Inline {
        /// Plaintext chunk byte count.
        len: u64,
        /// BLAKE3 hex digest of the decoded chunk.
        blake3: String,
        /// Base64-encoded chunk bytes.
        data_base64: String,
    },
}

/// Request payload for `POST /api/v1/sync/delta`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncDeltaUploadRequest {
    /// Target Hub storage root ID.
    pub root_id: String,
    /// Target relative VFS path inside `root_id` (e.g. `/Projects/Spec.bin`).
    pub rel_path: String,
    /// Expected reconstructed total file size in bytes.
    pub total_size_bytes: u64,
    /// Chunk size used when computing `ops`.
    pub chunk_size: usize,
    /// Optional BLAKE3 digest of the remote baseline the client modified (`None` for brand-new files).
    #[serde(default)]
    pub expected_base_blake3: Option<String>,
    /// Final full-file BLAKE3 digest after applying `ops`.
    pub final_blake3: String,
    /// Friendly device slug included in conflict filenames (e.g. `laptop-01`).
    #[serde(default)]
    pub device_id: Option<String>,
    /// Ordered reconstruction operations assembling the destination file.
    pub ops: Vec<SyncDeltaOp>,
}

/// Result returned by `POST /api/v1/sync/delta`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyncDeltaUploadResponse {
    /// `"synced"`, `"unchanged"`, or `"conflict_preserved"`.
    pub status: String,
    /// Target storage root ID.
    pub root_id: String,
    /// Requested logical VFS path.
    pub rel_path: String,
    /// Concrete VFS path written (differs from `rel_path` when a conflict copy was created).
    pub written_path: String,
    /// Path of the preserved `.conflict` copy if concurrent modifications diverged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict_path: Option<String>,
    /// Literal inline delta bytes received over HTTP/relay.
    pub bytes_transferred: u64,
    /// Existing Hub bytes reused cleanly without network transfer.
    pub bytes_reused: u64,
    /// Total final file size in bytes.
    pub total_size_bytes: u64,
    /// Percentage of total bytes avoided via BLAKE3 delta reuse (`0.0..=100.0`).
    pub bandwidth_savings_percent: f64,
    /// Verified final BLAKE3 hex digest of the written file.
    pub file_blake3: String,
}

/// One downloaded chunk slice returned by `GET /api/v1/sync/delta`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncChunkData {
    /// Chunk index inside the remote file.
    pub index: u32,
    /// Byte offset inside the remote file.
    pub offset: u64,
    /// Plaintext byte length of this chunk.
    pub len: u64,
    /// Verified BLAKE3 hex digest of the decoded chunk.
    pub blake3: String,
    /// Base64-encoded chunk bytes.
    pub data_base64: String,
}

/// Response returned by `GET /api/v1/sync/delta` when pulling selective changed chunks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncDeltaPullResponse {
    /// Source storage root ID.
    pub root_id: String,
    /// Relative VFS path on the Hub.
    pub rel_path: String,
    /// Total file size on the Hub.
    pub total_size_bytes: u64,
    /// Full-file BLAKE3 hex digest on the Hub.
    pub file_blake3: String,
    /// Chunk granularity used for `chunks`.
    pub chunk_size: usize,
    /// Total decoded bytes returned across the requested chunks.
    pub bytes_transferred: u64,
    /// Requested changed chunks in ascending index order.
    pub chunks: Vec<SyncChunkData>,
}

/// Computed client-side delta upload plan before transmission.
#[derive(Debug, Clone)]
pub struct ComputedDeltaPlan {
    /// Full-file BLAKE3 hex digest of the local file.
    pub final_blake3: String,
    /// Total size of the local file in bytes.
    pub total_size_bytes: u64,
    /// Bytes matched against existing remote chunks (reused cleanly).
    pub bytes_reused: u64,
    /// Bytes requiring inline transmission over the network.
    pub bytes_transferred: u64,
    /// Percentage of network bytes saved (`0.0..=100.0`).
    pub bandwidth_savings_percent: f64,
    /// Reconstruction operations for `SyncDeltaUploadRequest`.
    pub ops: Vec<SyncDeltaOp>,
}

/// Streams a local file in `chunk_size` pieces in a single pass, returning
/// `(total_bytes, full_file_blake3_hex, per_chunk_metadata)` with O(chunk_size) RAM.
pub fn compute_file_manifest_chunks(
    path: &Path,
    chunk_size: usize,
) -> std::io::Result<(u64, String, Vec<SyncChunkMeta>)> {
    let cs = clamp_chunk_size(Some(chunk_size));
    let mut file = File::open(path)?;
    let mut full_hasher = blake3::Hasher::new();
    let mut chunks = Vec::new();
    let mut buf = vec![0u8; cs];
    let mut offset = 0u64;
    let mut index = 0u32;

    loop {
        let mut filled = 0usize;
        while filled < cs {
            let n = file.read(&mut buf[filled..])?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        if filled == 0 {
            break;
        }
        let slice = &buf[..filled];
        full_hasher.update(slice);
        let chunk_hex = blake3::hash(slice).to_hex().to_string();
        chunks.push(SyncChunkMeta {
            index,
            offset,
            len: filled as u64,
            blake3: chunk_hex,
        });
        offset += filled as u64;
        index = index.saturating_add(1);
    }

    Ok((offset, full_hasher.finalize().to_hex().to_string(), chunks))
}

/// Computes an optimal BLAKE3 delta upload plan for `local_path` against an optional remote `SyncFileEntry`.
pub fn build_delta_upload_plan(
    local_path: &Path,
    remote_entry: Option<&SyncFileEntry>,
    chunk_size: usize,
) -> std::io::Result<ComputedDeltaPlan> {
    let cs = clamp_chunk_size(Some(chunk_size));
    let (total_size_bytes, final_blake3, local_chunks) =
        compute_file_manifest_chunks(local_path, cs)?;

    let mut remote_by_hash: HashMap<&str, &SyncChunkMeta> = HashMap::new();
    if let Some(remote) = remote_entry {
        for c in &remote.chunks {
            remote_by_hash.entry(c.blake3.as_str()).or_insert(c);
        }
    }

    let mut file = File::open(local_path)?;
    let mut ops = Vec::with_capacity(local_chunks.len().max(1));
    let mut bytes_reused = 0u64;
    let mut bytes_transferred = 0u64;

    for lc in &local_chunks {
        if let Some(rc) = remote_by_hash.get(lc.blake3.as_str()) {
            if rc.len == lc.len {
                bytes_reused += lc.len;
                ops.push(SyncDeltaOp::ReuseExisting {
                    source_offset: rc.offset,
                    len: lc.len,
                    blake3: lc.blake3.clone(),
                });
                continue;
            }
        }

        let mut raw = vec![0u8; lc.len as usize];
        file.seek(SeekFrom::Start(lc.offset))?;
        file.read_exact(&mut raw)?;
        bytes_transferred += lc.len;
        ops.push(SyncDeltaOp::Inline {
            len: lc.len,
            blake3: lc.blake3.clone(),
            data_base64: b64_encode(&raw),
        });
    }

    let bandwidth_savings_percent = if total_size_bytes > 0 {
        ((bytes_reused as f64 / total_size_bytes as f64) * 1000.0).round() / 10.0
    } else {
        100.0
    };

    Ok(ComputedDeltaPlan {
        final_blake3,
        total_size_bytes,
        bytes_reused,
        bytes_transferred,
        bandwidth_savings_percent,
        ops,
    })
}

/// Formats a collision-safe `.conflict` copy path preserving extension cleanly.
///
/// Example: `("/Docs/Plan.md", "laptop-1", 1770000123)` -> `"/Docs/Plan.conflict.laptop-1.1770000123.md"`.
#[must_use]
pub fn format_conflict_filename(rel_path: &str, device_label: &str, epoch_secs: u64) -> String {
    let norm = rel_path.trim().replace('\\', "/");
    let safe_dev: String = device_label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .take(24)
        .collect();
    let dev = if safe_dev.is_empty() {
        "device"
    } else {
        safe_dev.as_str()
    };

    let (dir, filename) = match norm.rsplit_once('/') {
        Some((d, f)) => (d, f),
        None => ("", norm.as_str()),
    };

    let tagged = match filename.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => {
            format!("{stem}.conflict.{dev}.{epoch_secs}.{ext}")
        }
        _ => format!("{filename}.conflict.{dev}.{epoch_secs}"),
    };

    if dir.is_empty() || dir == "/" {
        format!("/{tagged}")
    } else {
        format!("{}/{tagged}", dir.trim_end_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base64_roundtrip_vectors() {
        for sample in [
            b"".as_slice(),
            b"f",
            b"fo",
            b"foo",
            b"foob",
            b"fooba",
            b"foobar",
            &[0x00, 0xFF, 0x7A, 0x80, 0x1B, 0xFE],
        ] {
            let enc = b64_encode(sample);
            let dec = b64_decode(&enc).expect("decode valid base64");
            assert_eq!(dec.as_slice(), sample);
        }
    }

    #[test]
    fn test_delta_plan_achieves_high_bandwidth_savings_on_partial_edit() {
        let dir = std::env::temp_dir().join(format!("umh_sync_plan_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let original_path = dir.join("dataset.bin");
        let modified_path = dir.join("dataset_edited.bin");

        // 1 MiB file = 16 x 64 KiB chunks
        let mut data = vec![0u8; 1024 * 1024];
        for (i, b) in data.iter_mut().enumerate() {
            *b = ((i * 31 + 7) % 251) as u8;
        }
        std::fs::write(&original_path, &data).unwrap();

        let (orig_size, orig_hash, orig_chunks) =
            compute_file_manifest_chunks(&original_path, DEFAULT_SYNC_CHUNK_SIZE).unwrap();
        let remote_entry = SyncFileEntry {
            rel_path: "/dataset.bin".to_string(),
            size_bytes: orig_size,
            modified_epoch_ms: 1_770_000_000_000,
            file_blake3: orig_hash,
            chunk_size: DEFAULT_SYNC_CHUNK_SIZE,
            chunks: orig_chunks,
        };

        // Edit only 256 bytes inside chunk #5
        let edit_offset = 5 * DEFAULT_SYNC_CHUNK_SIZE + 128;
        for b in &mut data[edit_offset..edit_offset + 256] {
            *b ^= 0xAA;
        }
        std::fs::write(&modified_path, &data).unwrap();

        let plan =
            build_delta_upload_plan(&modified_path, Some(&remote_entry), DEFAULT_SYNC_CHUNK_SIZE)
                .unwrap();

        assert_eq!(plan.total_size_bytes, 1024 * 1024);
        assert_eq!(plan.bytes_transferred, DEFAULT_SYNC_CHUNK_SIZE as u64);
        assert_eq!(plan.bytes_reused, (15 * DEFAULT_SYNC_CHUNK_SIZE) as u64);
        assert!(
            plan.bandwidth_savings_percent >= 90.0,
            "expected >= 90% savings, got {}",
            plan.bandwidth_savings_percent
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_conflict_filename_formatting() {
        assert_eq!(
            format_conflict_filename("/Projects/Budget.xlsx", "MacBook Pro", 1770000123),
            "/Projects/Budget.conflict.MacBook-Pro.1770000123.xlsx"
        );
        assert_eq!(
            format_conflict_filename("README", "dev/01", 42),
            "/README.conflict.dev-01.42"
        );
    }
}
