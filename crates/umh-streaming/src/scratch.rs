//! Transcode scratch directory manager and disk quota enforcement (`NFR-RES-004`, `FR-STM-005`).
//!
//! Enforces:
//! - Strict $\le 4\text{ GB}$ maximum aggregate host scratch disk quota (`NFR-RES-004`).
//! - Ephemeral session directory isolation (`<scratch_root>/<session_id>`).
//! - Automatic garbage collection of orphaned or abandoned session scratch trees.
//! - Sliding window segment eviction when session scratch exceeds limits.

#![forbid(unsafe_code)]

use crate::error::Result;
use std::path::{Path, PathBuf};
use tracing::{debug, info, warn};

/// Default maximum allowable aggregate transcode scratch disk quota: 4 GB (`NFR-RES-004`).
pub const DEFAULT_MAX_TOTAL_SCRATCH_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// Default maximum allowable scratch disk quota per individual session: 1.5 GB.
pub const DEFAULT_MAX_SESSION_SCRATCH_BYTES: u64 = 1536 * 1024 * 1024;

/// Configuration parameters for the transcode scratch manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScratchConfig {
    /// Root filesystem path hosting all ephemeral transcode scratch directories.
    pub scratch_root: PathBuf,
    /// Host ceiling for aggregate scratch bytes across all active transcodes.
    pub max_total_scratch_bytes: u64,
    /// Ceiling for a single streaming session's scratch storage.
    pub max_session_scratch_bytes: u64,
}

impl Default for ScratchConfig {
    fn default() -> Self {
        let scratch_root = std::env::var("UMH_SCRATCH_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir().join("umh_transcode_scratch"));

        Self {
            scratch_root,
            max_total_scratch_bytes: DEFAULT_MAX_TOTAL_SCRATCH_BYTES,
            max_session_scratch_bytes: DEFAULT_MAX_SESSION_SCRATCH_BYTES,
        }
    }
}

/// Central supervisor managing transcode scratch files, directories, and quotas.
pub struct ScratchManager {
    config: ScratchConfig,
}

impl ScratchManager {
    /// Constructs a new scratch manager with custom configuration.
    pub fn new(config: ScratchConfig) -> Self {
        Self { config }
    }

    /// Constructs a scratch manager with default system temp paths and 4 GB quota.
    pub fn with_default_limits() -> Self {
        Self::new(ScratchConfig::default())
    }

    /// Returns the scratch root path.
    pub fn scratch_root(&self) -> &Path {
        &self.config.scratch_root
    }

    /// Returns the maximum total scratch bytes quota.
    pub fn max_total_scratch_bytes(&self) -> u64 {
        self.config.max_total_scratch_bytes
    }

    /// Returns the isolated directory path for a given session ID.
    pub fn session_dir(&self, session_id: &str) -> PathBuf {
        self.config.scratch_root.join(session_id)
    }

    /// Initializes and returns the isolated scratch directory for a session.
    pub fn create_session_scratch(&self, session_id: &str) -> Result<PathBuf> {
        let dir = self.session_dir(session_id);
        if !dir.exists() {
            std::fs::create_dir_all(&dir)?;
            debug!(session_id = %session_id, dir = %dir.display(), "Created session scratch directory");
        }
        Ok(dir)
    }

    /// Removes and purges all files within a session's scratch directory.
    pub fn clean_session_scratch(&self, session_id: &str) -> Result<()> {
        let dir = self.session_dir(session_id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
            info!(session_id = %session_id, dir = %dir.display(), "Purged session scratch directory");
        }
        Ok(())
    }

    /// Calculates total scratch disk bytes currently consumed across all sessions.
    pub fn measure_total_usage_bytes(&self) -> Result<u64> {
        let root = &self.config.scratch_root;
        if !root.exists() {
            return Ok(0);
        }
        measure_dir_size_recursive(root)
    }

    /// Calculates scratch disk bytes consumed by a specific session.
    pub fn measure_session_usage_bytes(&self, session_id: &str) -> Result<u64> {
        let dir = self.session_dir(session_id);
        if !dir.exists() {
            return Ok(0);
        }
        measure_dir_size_recursive(&dir)
    }

    /// Validates whether allocating the requested byte budget would exceed the 4 GB quota.
    pub fn check_quota_available(&self, needed_bytes: u64) -> Result<bool> {
        let current = self.measure_total_usage_bytes()?;
        if current + needed_bytes > self.config.max_total_scratch_bytes {
            warn!(
                current_bytes = current,
                needed_bytes = needed_bytes,
                max_bytes = self.config.max_total_scratch_bytes,
                "Scratch disk quota would be exceeded"
            );
            return Ok(false);
        }
        Ok(true)
    }

    /// Garbage collects any scratch directories belonging to sessions that are no longer active.
    pub fn purge_orphaned_sessions(&self, active_session_ids: &[String]) -> Result<usize> {
        let root = &self.config.scratch_root;
        if !root.exists() {
            return Ok(0);
        }

        let mut purged_count = 0;
        let entries = std::fs::read_dir(root)?;

        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                if let Some(dir_name) = path.file_name().and_then(|n| n.to_str()) {
                    // Only manage session directories
                    if dir_name.starts_with("sess_")
                        && !active_session_ids.iter().any(|id| id == dir_name)
                    {
                        warn!(dir = %path.display(), "Purging orphaned transcode scratch directory");
                        let _ = std::fs::remove_dir_all(&path);
                        purged_count += 1;
                    }
                }
            }
        }

        if purged_count > 0 {
            info!(
                purged = purged_count,
                "Orphaned transcode scratch directories purged"
            );
        }

        Ok(purged_count)
    }

    /// Evicts the oldest segments from a session's directory, keeping at most `max_to_keep`.
    pub fn evict_oldest_segments(&self, session_id: &str, max_to_keep: usize) -> Result<usize> {
        let dir = self.session_dir(session_id);
        if !dir.exists() {
            return Ok(0);
        }

        let mut segment_files = Vec::new();
        let entries = std::fs::read_dir(&dir)?;

        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if ext == "m4s" || ext == "ts" {
                        let mtime = entry.metadata()?.modified().ok();
                        segment_files.push((path, mtime));
                    }
                }
            }
        }

        if segment_files.len() <= max_to_keep {
            return Ok(0);
        }

        // Sort by modified time ascending (oldest first)
        segment_files.sort_by_key(|a| a.1);

        let evict_count = segment_files.len() - max_to_keep;
        let mut evicted = 0;

        for (path, _) in segment_files.into_iter().take(evict_count) {
            debug!(path = %path.display(), "Evicting old HLS segment to enforce sliding window");
            if std::fs::remove_file(&path).is_ok() {
                evicted += 1;
            }
        }

        Ok(evicted)
    }

    /// Configuration settings reference.
    pub fn config(&self) -> &ScratchConfig {
        &self.config
    }
}

/// Recursively measures byte size of all files in a directory.
fn measure_dir_size_recursive(dir: &Path) -> Result<u64> {
    let mut total = 0;
    if !dir.is_dir() {
        return Ok(0);
    }

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            total += measure_dir_size_recursive(&path)?;
        } else if path.is_file() {
            total += entry.metadata()?.len();
        }
    }

    Ok(total)
}
