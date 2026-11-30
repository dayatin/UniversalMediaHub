//! SQLite WAL Checkpoint Manager & Maintenance Pipeline.
//!
//! Provides background and proactive WAL flushing to prevent unbounded WAL growth.
//! Conforms to `ADR-002` and `NFR-REL-001`.

use tracing::{debug, info};
use umh_core::error::UMHError;

use crate::db::{SqliteDb, WalCheckpointMode, WalCheckpointResult};

/// Coordinator for SQLite Write-Ahead Log checkpoints and maintenance.
#[derive(Debug, Clone)]
pub struct WalCheckpointManager {
    db: SqliteDb,
}

impl WalCheckpointManager {
    /// Create a new `WalCheckpointManager` for the given database instance.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Execute a non-blocking passive WAL checkpoint.
    pub async fn checkpoint_passive(&self) -> Result<WalCheckpointResult, UMHError> {
        self.db.wal_checkpoint(WalCheckpointMode::Passive).await
    }

    /// Execute a full WAL checkpoint and truncate the WAL file back to 0 bytes.
    pub async fn checkpoint_truncate(&self) -> Result<WalCheckpointResult, UMHError> {
        info!("Executing truncate WAL checkpoint to reclaim disk space");
        self.db.wal_checkpoint(WalCheckpointMode::Truncate).await
    }

    /// Proactively inspects the WAL frame count and executes a truncate checkpoint
    /// if the log exceeds `max_wal_pages`.
    pub async fn checkpoint_if_exceeds(
        &self,
        max_wal_pages: i32,
    ) -> Result<Option<WalCheckpointResult>, UMHError> {
        let passive = self.checkpoint_passive().await?;
        if passive.log_pages >= max_wal_pages {
            debug!(
                current_pages = passive.log_pages,
                threshold = max_wal_pages,
                "WAL pages exceeded threshold; executing truncate checkpoint"
            );
            let truncate = self.checkpoint_truncate().await?;
            Ok(Some(truncate))
        } else {
            Ok(None)
        }
    }
}
