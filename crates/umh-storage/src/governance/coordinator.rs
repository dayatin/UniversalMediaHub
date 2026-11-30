//! Central storage governance coordinator with playback yielding and resource throttling (`FR-STR-001`, `FR-STR-007`, `NFR-RES-003`).

use std::{
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

use serde::{Deserialize, Serialize};
use tracing::info;
use umh_core::error::UMHError;

use crate::governance::{
    archive::{ArchiveManifest, ArchivePackager},
    dedup::{DedupConfig, DedupStatistics, DeduplicationEngine},
    health::DriveHealthMonitor,
    scrubber::{BitRotScrubber, ScrubProgress, ScrubberConfig},
    tiering::{TieringEngine, TieringPolicy},
};

/// Consolidated storage governance dashboard overview.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageGovernanceDashboard {
    /// Total storage roots under active governance.
    pub roots_count: usize,
    /// Active playback streams currently throttling background storage tasks.
    pub active_playback_sessions: usize,
    /// Is background I/O currently throttled.
    pub is_throttled: bool,
    /// Current or most recent scrub progress.
    pub scrub_progress: ScrubProgress,
    /// Deduplication summary statistics.
    pub dedup_statistics: DedupStatistics,
}

/// Central storage governance coordinator orchestrating scrubbing, deduplication, tiering, and drive health.
pub struct StorageGovernanceCoordinator {
    scrubber: Arc<BitRotScrubber>,
    dedup: Arc<DeduplicationEngine>,
    tiering: Arc<TieringEngine>,
    health: Arc<DriveHealthMonitor>,
    active_playback_count: Arc<AtomicUsize>,
}

impl Default for StorageGovernanceCoordinator {
    fn default() -> Self {
        Self::new(
            ScrubberConfig::default(),
            DedupConfig::default(),
            TieringPolicy::default(),
        )
    }
}

impl StorageGovernanceCoordinator {
    /// Constructs a new central governance coordinator.
    #[must_use]
    pub fn new(
        scrubber_config: ScrubberConfig,
        dedup_config: DedupConfig,
        tiering_policy: TieringPolicy,
    ) -> Self {
        Self {
            scrubber: Arc::new(BitRotScrubber::new(scrubber_config)),
            dedup: Arc::new(DeduplicationEngine::new(dedup_config)),
            tiering: Arc::new(TieringEngine::new(tiering_policy)),
            health: Arc::new(DriveHealthMonitor::new()),
            active_playback_count: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Access the bit-rot scrubber.
    #[must_use]
    pub fn scrubber(&self) -> &BitRotScrubber {
        &self.scrubber
    }

    /// Access the deduplication engine.
    #[must_use]
    pub fn dedup(&self) -> &DeduplicationEngine {
        &self.dedup
    }

    /// Access the tiering and quota engine.
    #[must_use]
    pub fn tiering(&self) -> &TieringEngine {
        &self.tiering
    }

    /// Access the drive health monitor.
    #[must_use]
    pub fn health(&self) -> &DriveHealthMonitor {
        &self.health
    }

    /// Notifies the coordinator that a media playback session has started.
    ///
    /// Automatically applies I/O rate-limiting on background scrubbing and rebalancing.
    pub fn notify_playback_started(&self) {
        let prev = self.active_playback_count.fetch_add(1, Ordering::SeqCst);
        if prev == 0 {
            info!("Media playback session started: throttling storage governance I/O");
            self.scrubber.set_throttled(true);
        }
    }

    /// Notifies the coordinator that a media playback session has terminated.
    ///
    /// Restores full background throughput when all active streams have ceased.
    pub fn notify_playback_stopped(&self) {
        let prev = self.active_playback_count.fetch_sub(1, Ordering::SeqCst);
        if prev <= 1 {
            info!("All media playback sessions ceased: restoring full storage governance I/O");
            self.scrubber.set_throttled(false);
        }
    }

    /// Checks whether background storage governance is currently throttled by media playback.
    #[must_use]
    pub fn is_throttled(&self) -> bool {
        self.active_playback_count.load(Ordering::SeqCst) > 0
    }

    /// Queries the consolidated governance dashboard state.
    pub fn get_dashboard_summary(&self, roots_count: usize) -> StorageGovernanceDashboard {
        let active_playback_sessions = self.active_playback_count.load(Ordering::SeqCst);
        let is_throttled = active_playback_sessions > 0;
        let scrub_progress = self.scrubber.get_progress();
        let dedup_statistics = self.dedup.get_statistics();

        StorageGovernanceDashboard {
            roots_count,
            active_playback_sessions,
            is_throttled,
            scrub_progress,
            dedup_statistics,
        }
    }

    /// Creates an immutable cold storage archive package.
    pub fn export_cold_archive(
        &self,
        root_dir: &Path,
        files_to_archive: &[String],
        destination_path: &Path,
        description: impl Into<String>,
        now_sec: u64,
    ) -> Result<ArchiveManifest, UMHError> {
        ArchivePackager::create_archive(
            root_dir,
            files_to_archive,
            destination_path,
            description,
            now_sec,
        )
    }

    /// Verifies the cryptographic integrity of an archive package.
    pub fn verify_cold_archive(&self, archive_path: &Path) -> Result<ArchiveManifest, UMHError> {
        ArchivePackager::verify_archive(archive_path)
    }

    /// Restores files from an archive package into a target storage root.
    pub fn restore_cold_archive(
        &self,
        archive_path: &Path,
        target_restore_dir: &Path,
    ) -> Result<usize, UMHError> {
        ArchivePackager::extract_archive(archive_path, target_restore_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_playback_yielding_throttle_state_transitions() {
        let coordinator = StorageGovernanceCoordinator::default();

        assert!(!coordinator.is_throttled());

        // Stream 1 starts
        coordinator.notify_playback_started();
        assert!(coordinator.is_throttled());

        // Stream 2 starts
        coordinator.notify_playback_started();
        assert!(coordinator.is_throttled());

        // Stream 1 stops
        coordinator.notify_playback_stopped();
        assert!(coordinator.is_throttled(), "Still throttled by stream 2");

        // Stream 2 stops
        coordinator.notify_playback_stopped();
        assert!(!coordinator.is_throttled(), "Throttling removed");
    }
}
