//! Bounded LRU disk-backed transcode segment cache (`Subphase 3.1.2`, `NFR-RES-004`).
//!
//! Caches transcoded HLS MPEG-TS segments keyed by media/version/audio/offset/tier/segment
//! under `<scratch_root>/transcode_cache`, enforcing a strict configurable byte cap from
//! `UMH_TRANSCODE_CACHE_MB` (capped at `MAX_TRANSCODE_CACHE_MB` = 512 MB by default).

#![forbid(unsafe_code)]

use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tracing::{debug, warn};

/// Default LRU transcode segment cache budget in megabytes (`256 MB`).
pub const DEFAULT_TRANSCODE_CACHE_MB: u64 = 256;

/// Hard default ceiling for host transcode segment cache (`512 MB`, `< 512 MB` scratch budget).
pub const MAX_TRANSCODE_CACHE_MB: u64 = 512;

/// Configuration for [`TranscodeSegmentCache`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentCacheConfig {
    /// Directory housing `.ts` cached segments on disk.
    pub cache_dir: PathBuf,
    /// Maximum total bytes retained across all cached segments (`0` disables caching).
    pub max_bytes: u64,
}

impl SegmentCacheConfig {
    /// Builds configuration from `scratch_root`, honoring `UMH_TRANSCODE_CACHE_MB`.
    pub fn from_scratch_root(scratch_root: &Path) -> Self {
        let max_mb = std::env::var("UMH_TRANSCODE_CACHE_MB")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(|mb| mb.min(MAX_TRANSCODE_CACHE_MB))
            .unwrap_or(DEFAULT_TRANSCODE_CACHE_MB);

        Self {
            cache_dir: scratch_root.join("transcode_cache"),
            max_bytes: max_mb.saturating_mul(1024 * 1024),
        }
    }

    /// Creates an explicit byte-budget configuration (primarily for isolated tests/benchmarks).
    pub fn with_max_bytes(cache_dir: PathBuf, max_bytes: u64) -> Self {
        Self {
            cache_dir,
            max_bytes,
        }
    }
}

/// Live telemetry snapshot for [`TranscodeSegmentCache`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SegmentCacheStats {
    /// Configured maximum cache quota in bytes.
    pub max_bytes: u64,
    /// Total disk bytes currently held in cache.
    pub current_bytes: u64,
    /// Count of cached segment files.
    pub entry_count: usize,
    /// Total segment cache hits served without hitting live session / FFmpeg.
    pub hits: u64,
    /// Total segment cache misses.
    pub misses: u64,
    /// Number of cold/old entries evicted under LRU pressure.
    pub evictions: u64,
}

#[derive(Debug, Clone)]
struct CacheEntry {
    file_path: PathBuf,
    size_bytes: u64,
    last_used_seq: u64,
}

#[derive(Debug)]
struct LruCacheInner {
    entries: HashMap<String, CacheEntry>,
    total_bytes: u64,
    access_seq: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
}

/// Bounded LRU segment cache persisting `.ts` slices inside `cache_dir`.
#[derive(Debug)]
pub struct TranscodeSegmentCache {
    config: SegmentCacheConfig,
    inner: Mutex<LruCacheInner>,
}

impl TranscodeSegmentCache {
    /// Constructs a new bounded cache, ensuring `cache_dir` exists when enabled.
    pub fn new(config: SegmentCacheConfig) -> Self {
        if config.max_bytes > 0 {
            if let Err(e) = std::fs::create_dir_all(&config.cache_dir) {
                warn!(
                    dir = %config.cache_dir.display(),
                    error = %e,
                    "Could not create transcode segment cache directory"
                );
            }
        }
        Self {
            config,
            inner: Mutex::new(LruCacheInner {
                entries: HashMap::new(),
                total_bytes: 0,
                access_seq: 0,
                hits: 0,
                misses: 0,
                evictions: 0,
            }),
        }
    }

    /// Returns the cache directory path.
    pub fn cache_dir(&self) -> &Path {
        &self.config.cache_dir
    }

    /// Looks up a cached segment by logical key and updates LRU recency on hit.
    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        if self.config.max_bytes == 0 {
            return None;
        }
        let path_opt = {
            let mut guard = self.inner.lock().ok()?;
            guard.access_seq = guard.access_seq.saturating_add(1);
            let seq = guard.access_seq;
            if let Some(entry) = guard.entries.get_mut(key) {
                entry.last_used_seq = seq;
                Some(entry.file_path.clone())
            } else {
                guard.misses = guard.misses.saturating_add(1);
                None
            }
        };

        let path = path_opt?;
        match std::fs::read(&path) {
            Ok(bytes) if !bytes.is_empty() => {
                if let Ok(mut guard) = self.inner.lock() {
                    guard.hits = guard.hits.saturating_add(1);
                }
                Some(bytes)
            }
            _ => {
                // Reclaim dangling metadata if file was removed externally
                if let Ok(mut guard) = self.inner.lock() {
                    if let Some(removed) = guard.entries.remove(key) {
                        guard.total_bytes = guard.total_bytes.saturating_sub(removed.size_bytes);
                    }
                    guard.misses = guard.misses.saturating_add(1);
                }
                None
            }
        }
    }

    /// Inserts or refreshes a segment in cache, evicting LRU entries to enforce `max_bytes`.
    pub fn put(&self, key: &str, bytes: &[u8]) {
        if self.config.max_bytes == 0 || bytes.is_empty() {
            return;
        }
        let byte_len = bytes.len() as u64;
        if byte_len > self.config.max_bytes {
            return;
        }

        let disk_name = format!("{}.ts", hash_key_hex(key));
        let target_path = self.config.cache_dir.join(&disk_name);
        if std::fs::create_dir_all(&self.config.cache_dir).is_err() {
            return;
        }
        let tmp_path = self.config.cache_dir.join(format!("{disk_name}.tmp"));
        if std::fs::write(&tmp_path, bytes).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
            return;
        }
        if std::fs::rename(&tmp_path, &target_path).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
            return;
        }

        let Ok(mut guard) = self.inner.lock() else {
            return;
        };

        if let Some(existing) = guard.entries.remove(key) {
            guard.total_bytes = guard.total_bytes.saturating_sub(existing.size_bytes);
        }

        while guard.total_bytes.saturating_add(byte_len) > self.config.max_bytes {
            let oldest_key = guard
                .entries
                .iter()
                .min_by_key(|(_, e)| e.last_used_seq)
                .map(|(k, _)| k.clone());
            let Some(victim_key) = oldest_key else {
                break;
            };
            if let Some(victim) = guard.entries.remove(&victim_key) {
                guard.total_bytes = guard.total_bytes.saturating_sub(victim.size_bytes);
                guard.evictions = guard.evictions.saturating_add(1);
                let _ = std::fs::remove_file(&victim.file_path);
                debug!(
                    evicted_bytes = victim.size_bytes,
                    remaining_bytes = guard.total_bytes,
                    "Evicted LRU transcode segment to stay under byte budget"
                );
            }
        }

        guard.access_seq = guard.access_seq.saturating_add(1);
        let seq = guard.access_seq;
        guard.entries.insert(
            key.to_string(),
            CacheEntry {
                file_path: target_path,
                size_bytes: byte_len,
                last_used_seq: seq,
            },
        );
        guard.total_bytes = guard.total_bytes.saturating_add(byte_len);
    }

    /// Removes all cached segments from disk and returns reclaimed bytes.
    pub fn clear(&self) -> u64 {
        let Ok(mut guard) = self.inner.lock() else {
            return 0;
        };
        let reclaimed = guard.total_bytes;
        for (_, entry) in guard.entries.drain() {
            let _ = std::fs::remove_file(&entry.file_path);
        }
        guard.total_bytes = 0;
        reclaimed
    }

    /// Returns a snapshot of cache usage and hit/miss/eviction statistics.
    pub fn stats(&self) -> SegmentCacheStats {
        let Ok(guard) = self.inner.lock() else {
            return SegmentCacheStats {
                max_bytes: self.config.max_bytes,
                current_bytes: 0,
                entry_count: 0,
                hits: 0,
                misses: 0,
                evictions: 0,
            };
        };
        SegmentCacheStats {
            max_bytes: self.config.max_bytes,
            current_bytes: guard.total_bytes,
            entry_count: guard.entries.len(),
            hits: guard.hits,
            misses: guard.misses,
            evictions: guard.evictions,
        }
    }
}

/// Computes a deterministic 128-bit FNV-1a hex digest safe for filenames.
fn hash_key_hex(key: &str) -> String {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0xaf63_bd4c_8601_b7df;
    for &b in key.as_bytes() {
        h1 ^= u64::from(b);
        h1 = h1.wrapping_mul(0x0100_0000_01b3);
        h2 ^= u64::from(b).wrapping_add(0x9e);
        h2 = h2.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h1:016x}{h2:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_cache_dir(suffix: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "umh_seg_cache_test_{}_{}_{suffix}",
            std::process::id(),
            rand::random::<u32>()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn test_segment_cache_lru_eviction_and_recency_promotion() {
        let dir = temp_cache_dir("lru");
        // Budget allows 2 segments of 100 bytes each cleanly
        let cache =
            TranscodeSegmentCache::new(SegmentCacheConfig::with_max_bytes(dir.clone(), 220));

        assert!(cache.get("seg0").is_none());
        let b0 = vec![0x47u8; 100];
        let b1 = vec![0x48u8; 100];
        let b2 = vec![0x49u8; 100];

        cache.put("seg0", &b0);
        cache.put("seg1", &b1);
        assert_eq!(cache.stats().current_bytes, 200);
        assert_eq!(cache.stats().entry_count, 2);

        // Promote seg0 to MRU; seg1 is now LRU
        assert_eq!(cache.get("seg0").as_deref(), Some(b0.as_slice()));

        // Insert seg2 -> must evict seg1 (LRU), preserving seg0 and seg2 <= 220 bytes
        cache.put("seg2", &b2);
        let st = cache.stats();
        assert_eq!(st.current_bytes, 200);
        assert_eq!(st.entry_count, 2);
        assert_eq!(st.evictions, 1);
        assert!(cache.get("seg1").is_none());
        assert_eq!(cache.get("seg0").as_deref(), Some(b0.as_slice()));
        assert_eq!(cache.get("seg2").as_deref(), Some(b2.as_slice()));

        let cleared = cache.clear();
        assert_eq!(cleared, 200);
        assert_eq!(cache.stats().current_bytes, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
