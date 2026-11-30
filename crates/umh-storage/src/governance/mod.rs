//! Storage governance subsystem: bit-rot scrubber, deduplication, tiering, health diagnostics, and cold archiving.

pub mod archive;
pub mod coordinator;
pub mod dedup;
pub mod health;
pub mod scrubber;
pub mod tiering;

pub use archive::{ArchiveFileEntry, ArchiveManifest, ArchivePackager};
pub use coordinator::{StorageGovernanceCoordinator, StorageGovernanceDashboard};
pub use dedup::{
    ContentBlobRecord, DedupAction, DedupConfig, DedupStatistics, DeduplicationEngine,
    DuplicateCandidate,
};
pub use health::{
    DriveHealthMonitor, SmartHealthStatus, VolumeDiagnosticReport, VolumeHealthRating,
};
pub use scrubber::{
    BitRotScrubber, FileIntegrityReport, HealingStatus, IntegrityStatus, ScrubProgress,
    ScrubberConfig,
};
pub use tiering::{
    RootQuotaState, StorageTier, TieringCandidate, TieringEngine, TieringMigrationAction,
    TieringPolicy,
};
