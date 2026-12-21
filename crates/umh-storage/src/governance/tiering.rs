//! Automated multi-volume storage tiering, watermark rebalancing, and quota governance (`FR-STR-001`, `FR-STR-007`).

use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{Arc, RwLock},
};

use serde::{Deserialize, Serialize};
use tracing::{info, warn};
use umh_core::error::UMHError;

/// Performance tier classification for storage volumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum StorageTier {
    /// High-performance NVMe / SSD for staging and high-speed streaming buffers.
    Tier0FastNvme = 0,
    /// Primary internal hard drive / local mechanical storage.
    Tier1LocalDisk = 1,
    /// Network-attached storage (SMB / NFS / iSCSI).
    Tier2NetworkShare = 2,
    /// High-density cold archive / backup volume.
    Tier3ColdArchive = 3,
}

/// Tiering policy configuration for automated volume balancing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TieringPolicy {
    /// High watermark usage percentage that triggers automated cold migration (e.g. 85.0%).
    pub high_watermark_pct: f64,
    /// Target low watermark percentage to achieve after migration (e.g. 70.0%).
    pub low_watermark_pct: f64,
    /// Inactivity threshold in seconds before file is classified as cold (default: 30 days = 2,592,000s).
    pub cold_inactivity_threshold_sec: u64,
    /// Minimum file size eligible for automated migration (default: 10 MB).
    pub min_migration_size_bytes: u64,
}

impl Default for TieringPolicy {
    fn default() -> Self {
        Self {
            high_watermark_pct: 85.0,
            low_watermark_pct: 70.0,
            cold_inactivity_threshold_sec: 30 * 86400, // 30 days
            min_migration_size_bytes: 10 * 1024 * 1024, // 10 MB
        }
    }
}

/// Record of an automated migration action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TieringMigrationAction {
    /// Relative path of file.
    pub relative_path: String,
    /// Source root ID.
    pub source_root_id: String,
    /// Source tier.
    pub source_tier: StorageTier,
    /// Target root ID.
    pub target_root_id: String,
    /// Target tier.
    pub target_tier: StorageTier,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Verified BLAKE3 checksum.
    pub content_hash_blake3: String,
    /// Timestamp of migration in Unix seconds.
    pub migrated_at_sec: u64,
}

/// Quota enforcement state for a storage root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootQuotaState {
    /// Storage root identifier.
    pub root_id: String,
    /// Maximum allowed storage capacity in bytes (if constrained).
    pub quota_bytes: Option<u64>,
    /// Currently used storage in bytes.
    pub used_bytes: u64,
    /// Soft quota warning percentage (default: 80.0%).
    pub soft_warning_pct: u8,
    /// Soft warning triggered.
    pub soft_warning_triggered: bool,
    /// Hard quota reached; writes blocked.
    pub hard_limit_reached: bool,
}

/// Tiering candidate file metadata.
#[derive(Debug, Clone)]
pub struct TieringCandidate {
    /// Relative path within root.
    pub relative_path: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Last access or modification timestamp in Unix seconds.
    pub last_accessed_sec: u64,
}

/// Automated storage tiering, multi-volume balancing, and quota governance engine.
pub struct TieringEngine {
    policy: TieringPolicy,
    quota_states: Arc<RwLock<HashMap<String, RootQuotaState>>>,
}

impl TieringEngine {
    /// Constructs a new tiering engine with policy.
    #[must_use]
    pub fn new(policy: TieringPolicy) -> Self {
        Self {
            policy,
            quota_states: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Registers or updates quota constraints for a storage root.
    pub fn set_root_quota(&self, root_id: &str, quota_bytes: Option<u64>, current_used_bytes: u64) {
        let soft_warning_pct = 80;
        let mut soft_warning_triggered = false;
        let mut hard_limit_reached = false;

        if let Some(quota) = quota_bytes {
            if quota > 0 {
                let usage_pct = (current_used_bytes as f64 / quota as f64) * 100.0;
                if usage_pct >= soft_warning_pct as f64 {
                    soft_warning_triggered = true;
                }
                if current_used_bytes >= quota {
                    hard_limit_reached = true;
                }
            }
        }

        let state = RootQuotaState {
            root_id: root_id.to_string(),
            quota_bytes,
            used_bytes: current_used_bytes,
            soft_warning_pct,
            soft_warning_triggered,
            hard_limit_reached,
        };

        let mut map = self
            .quota_states
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.insert(root_id.to_string(), state);
    }

    /// Checks whether an impending write of `write_size_bytes` is authorized by quota.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` with quota rejection if hard limit is exceeded.
    pub fn verify_write_quota(&self, root_id: &str, write_size_bytes: u64) -> Result<(), UMHError> {
        let map = self
            .quota_states
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(state) = map.get(root_id) {
            if let Some(quota) = state.quota_bytes {
                let projected_bytes = state.used_bytes + write_size_bytes;
                if projected_bytes > quota {
                    warn!(
                        root = %root_id,
                        used = state.used_bytes,
                        requested = write_size_bytes,
                        quota = quota,
                        "STORAGE HARD QUOTA EXCEEDED - WRITE REJECTED"
                    );
                    return Err(UMHError::StorageIo(format!(
                        "Hard quota exceeded on root '{root_id}': used {} + {} exceeds quota {}",
                        state.used_bytes, write_size_bytes, quota
                    )));
                }
            }
        }
        Ok(())
    }

    /// Records an authorized write, updating used bytes and recalculating warning states.
    pub fn record_write(&self, root_id: &str, written_bytes: u64) {
        let mut map = self
            .quota_states
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(state) = map.get_mut(root_id) {
            state.used_bytes += written_bytes;
            if let Some(quota) = state.quota_bytes {
                if quota > 0 {
                    let pct = (state.used_bytes as f64 / quota as f64) * 100.0;
                    state.soft_warning_triggered = pct >= state.soft_warning_pct as f64;
                    state.hard_limit_reached = state.used_bytes >= quota;
                }
            }
        }
    }

    /// Records file deletion or migration release, decrementing used bytes.
    pub fn record_release(&self, root_id: &str, released_bytes: u64) {
        let mut map = self
            .quota_states
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(state) = map.get_mut(root_id) {
            state.used_bytes = state.used_bytes.saturating_sub(released_bytes);
            if let Some(quota) = state.quota_bytes {
                if quota > 0 {
                    let pct = (state.used_bytes as f64 / quota as f64) * 100.0;
                    state.soft_warning_triggered = pct >= state.soft_warning_pct as f64;
                    state.hard_limit_reached = state.used_bytes >= quota;
                }
            }
        }
    }

    /// Gets current quota state for a root.
    #[must_use]
    pub fn get_quota_state(&self, root_id: &str) -> Option<RootQuotaState> {
        let map = self
            .quota_states
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.get(root_id).cloned()
    }

    /// Checks if a root needs tiering rebalance based on watermark policy.
    #[must_use]
    pub fn is_rebalance_needed(&self, used_bytes: u64, total_capacity_bytes: u64) -> bool {
        if total_capacity_bytes == 0 {
            return false;
        }
        let current_pct = (used_bytes as f64 / total_capacity_bytes as f64) * 100.0;
        current_pct >= self.policy.high_watermark_pct
    }

    /// Rebalances a high-watermark source root to a target lower-tier root.
    ///
    /// Migrates oldest cold candidate files until source root reaches target low watermark.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` on migration or checksum failure.
    #[allow(clippy::too_many_arguments)]
    pub fn rebalance_volume(
        &self,
        source_root_id: &str,
        source_root_path: &Path,
        source_tier: StorageTier,
        target_root_id: &str,
        target_root_path: &Path,
        target_tier: StorageTier,
        mut candidates: Vec<TieringCandidate>,
        current_used_bytes: u64,
        total_capacity_bytes: u64,
        now_sec: u64,
    ) -> Result<Vec<TieringMigrationAction>, UMHError> {
        if !self.is_rebalance_needed(current_used_bytes, total_capacity_bytes) {
            return Ok(Vec::new());
        }

        let target_bytes =
            ((self.policy.low_watermark_pct / 100.0) * total_capacity_bytes as f64) as u64;
        let mut bytes_to_free = current_used_bytes.saturating_sub(target_bytes);

        // Sort candidates by access recency: oldest first
        candidates.sort_by_key(|c| c.last_accessed_sec);

        let mut executed_actions = Vec::new();

        for candidate in candidates {
            if bytes_to_free == 0 {
                break;
            }

            // Verify cold threshold
            let age_sec = now_sec.saturating_sub(candidate.last_accessed_sec);
            if age_sec < self.policy.cold_inactivity_threshold_sec
                && candidate.size_bytes < self.policy.min_migration_size_bytes
            {
                continue;
            }

            let source_file_path = source_root_path.join(&candidate.relative_path);
            let target_file_path = target_root_path.join(&candidate.relative_path);

            if !source_file_path.is_file() {
                continue;
            }

            // Create target parent directory
            if let Some(parent) = target_file_path.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    UMHError::StorageIo(format!(
                        "Failed to create target dir {}: {e}",
                        parent.display()
                    ))
                })?;
            }

            // Copy to target staging file
            let target_staging = target_file_path.with_extension("umh_tier_staging");
            fs::copy(&source_file_path, &target_staging).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed to copy to target staging {}: {e}",
                    target_staging.display()
                ))
            })?;

            // Cryptographically verify BLAKE3 hash match
            let src_bytes = fs::read(&source_file_path).map_err(|e| {
                UMHError::StorageIo(format!("Failed reading source for verification: {e}"))
            })?;
            let target_bytes = fs::read(&target_staging).map_err(|e| {
                UMHError::StorageIo(format!("Failed reading target for verification: {e}"))
            })?;
            let hash_source = hex::encode(blake3::hash(&src_bytes).as_bytes());
            let hash_target = hex::encode(blake3::hash(&target_bytes).as_bytes());

            if hash_source != hash_target {
                let _ = fs::remove_file(&target_staging);
                return Err(UMHError::StorageIo(format!(
                    "Checksum mismatch during tiering migration of {}",
                    candidate.relative_path
                )));
            }

            // Commit target file
            fs::rename(&target_staging, &target_file_path).map_err(|e| {
                UMHError::StorageIo(format!("Failed to commit migrated target file: {e}"))
            })?;

            // Remove source file to free space on higher-performance tier
            fs::remove_file(&source_file_path).map_err(|e| {
                UMHError::StorageIo(format!("Failed to remove migrated source file: {e}"))
            })?;

            // Update quota records
            self.record_release(source_root_id, candidate.size_bytes);
            self.record_write(target_root_id, candidate.size_bytes);

            bytes_to_free = bytes_to_free.saturating_sub(candidate.size_bytes);

            info!(
                file = %candidate.relative_path,
                source_tier = ?source_tier,
                target_tier = ?target_tier,
                size_bytes = candidate.size_bytes,
                "TIERING MIGRATION COMPLETED"
            );

            executed_actions.push(TieringMigrationAction {
                relative_path: candidate.relative_path,
                source_root_id: source_root_id.to_string(),
                source_tier,
                target_root_id: target_root_id.to_string(),
                target_tier,
                size_bytes: candidate.size_bytes,
                content_hash_blake3: hash_source,
                migrated_at_sec: now_sec,
            });
        }

        Ok(executed_actions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    #[test]
    fn test_quota_governance_soft_and_hard_limits() {
        let engine = TieringEngine::new(TieringPolicy::default());

        // 100 MB quota, 50 MB initial used
        engine.set_root_quota("root_nvme", Some(100 * 1024 * 1024), 50 * 1024 * 1024);

        let state1 = engine.get_quota_state("root_nvme").unwrap();
        assert!(!state1.soft_warning_triggered);
        assert!(!state1.hard_limit_reached);

        // Authorized write of 35 MB (total 85 MB -> soft warning triggered, >= 80%)
        assert!(engine
            .verify_write_quota("root_nvme", 35 * 1024 * 1024)
            .is_ok());
        engine.record_write("root_nvme", 35 * 1024 * 1024);

        let state2 = engine.get_quota_state("root_nvme").unwrap();
        assert!(state2.soft_warning_triggered);
        assert!(!state2.hard_limit_reached);

        // Attempt write of 20 MB (total 105 MB -> exceeds 100 MB hard limit)
        let err = engine
            .verify_write_quota("root_nvme", 20 * 1024 * 1024)
            .unwrap_err();
        assert!(matches!(err, UMHError::StorageIo(_)));

        // Release 40 MB -> soft warning cleared
        engine.record_release("root_nvme", 40 * 1024 * 1024);
        let state3 = engine.get_quota_state("root_nvme").unwrap();
        assert!(!state3.soft_warning_triggered);
    }

    #[test]
    fn test_automated_tiering_rebalance() {
        let temp_dir =
            std::env::temp_dir().join(format!("umh_test_tiering_{}", std::process::id()));
        let source_dir = temp_dir.join("source_nvme");
        let target_dir = temp_dir.join("target_archive");
        let _ = fs::create_dir_all(&source_dir);
        let _ = fs::create_dir_all(&target_dir);

        // Setup test files on source
        let file_path = source_dir.join("cold_archive_media.mp4");
        let payload = vec![0x99u8; 12 * 1024 * 1024]; // 12 MB
        let mut f = File::create(&file_path).unwrap();
        f.write_all(&payload).unwrap();
        drop(f);

        let policy = TieringPolicy {
            high_watermark_pct: 80.0,
            low_watermark_pct: 50.0,
            cold_inactivity_threshold_sec: 1000,
            min_migration_size_bytes: 1024,
        };
        let engine = TieringEngine::new(policy);

        engine.set_root_quota("source_nvme", Some(20 * 1024 * 1024), 18 * 1024 * 1024); // 90% full
        engine.set_root_quota("target_archive", Some(100 * 1024 * 1024), 0);

        let candidates = vec![TieringCandidate {
            relative_path: "cold_archive_media.mp4".to_string(),
            size_bytes: 12 * 1024 * 1024,
            last_accessed_sec: 1_000_000, // Very cold
        }];

        let actions = engine
            .rebalance_volume(
                "source_nvme",
                &source_dir,
                StorageTier::Tier0FastNvme,
                "target_archive",
                &target_dir,
                StorageTier::Tier3ColdArchive,
                candidates,
                18 * 1024 * 1024,
                20 * 1024 * 1024,
                1_010_000,
            )
            .unwrap();

        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].relative_path, "cold_archive_media.mp4");

        // Verify file removed from source and present on target
        assert!(!file_path.exists());
        let migrated_file = target_dir.join("cold_archive_media.mp4");
        assert!(migrated_file.is_file());
        assert_eq!(fs::read(migrated_file).unwrap().len(), 12 * 1024 * 1024);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
