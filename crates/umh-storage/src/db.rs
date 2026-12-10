//! High-Level SQLite Database Manager, WAL Operations & Health Verification.
//!
//! Provides the primary database abstraction for Universal Media Hub, orchestrating
//! the dual connection pools (`ReadPool` and `WritePool`), executing health checks
//! (`PRAGMA quick_check`), WAL checkpoints, and lock-free online backups (`VACUUM INTO`).
//!
//! Conforms to `ADR-002`, `FR-HOST-002`, `NFR-PERF-001`, and `NFR-REL-001`.

use std::path::Path;

use sqlx::pool::PoolConnection;
use sqlx::sqlite::SqlitePool;
use sqlx::{Row, Sqlite, Transaction};
use tracing::{debug, error, info, warn};
use umh_core::error::UMHError;

use crate::pool::{DbConfig, DualPool, PoolStats};

/// WAL checkpoint mode for SQLite Write-Ahead Logging maintenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalCheckpointMode {
    /// Non-blocking passive checkpoint: checkpoints as many frames as possible without waiting.
    Passive,
    /// Blocks until any concurrent readers finish reading existing frames, then checkpoints.
    Full,
    /// Blocks until concurrent readers finish, then restarts the log file from frame 1.
    Restart,
    /// Blocks until readers finish, checkpoints all frames, and truncates WAL file to 0 bytes.
    Truncate,
}

impl WalCheckpointMode {
    /// Return the PRAGMA argument string.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Passive => "PASSIVE",
            Self::Full => "FULL",
            Self::Restart => "RESTART",
            Self::Truncate => "TRUNCATE",
        }
    }
}

/// Result of an SQLite WAL checkpoint operation (`PRAGMA wal_checkpoint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalCheckpointResult {
    /// 0 if checkpoint completed cleanly, 1 if blocked by busy concurrent readers/writers.
    pub busy: i32,
    /// Total number of pages currently in the Write-Ahead Log.
    pub log_pages: i32,
    /// Number of pages successfully checkpointed to the main database file.
    pub checkpointed_pages: i32,
}

/// Primary SQLite database manager for Universal Media Hub.
#[derive(Debug, Clone)]
pub struct SqliteDb {
    pools: DualPool,
}

impl SqliteDb {
    /// Connect to an SQLite database with the given configuration.
    pub async fn connect(config: DbConfig) -> Result<Self, UMHError> {
        let pools = DualPool::connect(config).await?;
        Ok(Self { pools })
    }

    /// Open or create an SQLite database file at the specified filesystem path.
    pub async fn open_file(path: impl AsRef<Path>) -> Result<Self, UMHError> {
        let config = DbConfig::from_file(path);
        Self::connect(config).await
    }

    /// Open an isolated in-memory shared SQLite database for testing or ephemeral caching.
    pub async fn open_in_memory(name: &str) -> Result<Self, UMHError> {
        let config = DbConfig::in_memory_shared(name);
        Self::connect(config).await
    }

    /// Open or create an SQLite database file and immediately execute pre-flight checks + migrations.
    pub async fn open_and_migrate(path: impl AsRef<Path>) -> Result<Self, UMHError> {
        let p = path.as_ref();
        let db = Self::open_file(p).await?;
        let _ = crate::migrations::run_preflight_checks(db.pools.write(), Some(p)).await?;
        db.run_migrations().await?;
        Ok(db)
    }

    /// Run read-only rolling-upgrade pre-flight schema checks without modifying tables.
    pub async fn preflight_check(
        &self,
    ) -> Result<crate::migrations::MigrationPreflightReport, UMHError> {
        crate::migrations::inspect_migration_preflight(self.pools.write()).await
    }

    /// Execute all pending embedded migrations on the `WritePool`.
    pub async fn run_migrations(&self) -> Result<(), UMHError> {
        crate::migrations::run_migrations(self.pools.write()).await
    }

    /// Access reference to the concurrent `ReadPool` (up to 16 connections, `query_only = ON`).
    #[inline]
    pub fn read_pool(&self) -> &SqlitePool {
        self.pools.read()
    }

    /// Access reference to the strictly serialized `WritePool` (1 connection, read-write).
    #[inline]
    pub fn write_pool(&self) -> &SqlitePool {
        self.pools.write()
    }

    /// Acquire a dedicated read-only connection from `ReadPool`.
    pub async fn acquire_read(&self) -> Result<PoolConnection<Sqlite>, UMHError> {
        self.pools.acquire_read().await
    }

    /// Acquire the single serialized write connection from `WritePool`.
    pub async fn acquire_write(&self) -> Result<PoolConnection<Sqlite>, UMHError> {
        self.pools.acquire_write().await
    }

    /// Begin a new serialized transaction on the `WritePool`.
    pub async fn begin_write(&self) -> Result<Transaction<'static, Sqlite>, UMHError> {
        self.pools
            .write()
            .begin()
            .await
            .map_err(|e| UMHError::Database(format!("Failed to begin write transaction: {e}")))
    }

    /// Execute a fast boot-time integrity probe (`PRAGMA quick_check(10)`).
    ///
    /// Verifies B-tree structure, page headers, and cell pointer arrays.
    /// Returns `Ok(true)` if integrity is sound ("ok"), or `Ok(false)` if corruption is found.
    /// Conforms to `NFR-REL-001` sub-second recovery and boot sanity validation.
    pub async fn quick_check(&self) -> Result<bool, UMHError> {
        debug!("Executing SQLite quick_check probe");
        let row = sqlx::query("PRAGMA quick_check(10);")
            .fetch_one(self.pools.write())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to execute PRAGMA quick_check: {e}"))
            })?;

        let result: String = row
            .try_get(0)
            .map_err(|e| UMHError::Database(format!("Failed to parse quick_check output: {e}")))?;

        if result == "ok" {
            debug!("SQLite quick_check passed: database structure is healthy");
            Ok(true)
        } else {
            warn!(result = %result, "SQLite quick_check reported integrity warning");
            Ok(false)
        }
    }

    /// Execute a comprehensive database integrity check (`PRAGMA integrity_check(10)`).
    ///
    /// Deeply inspects all indexes, table rows, and page allocations.
    pub async fn integrity_check(&self) -> Result<bool, UMHError> {
        debug!("Executing deep SQLite integrity_check probe");
        let row = sqlx::query("PRAGMA integrity_check(10);")
            .fetch_one(self.pools.write())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to execute PRAGMA integrity_check: {e}"))
            })?;

        let result: String = row.try_get(0).map_err(|e| {
            UMHError::Database(format!("Failed to parse integrity_check output: {e}"))
        })?;

        if result == "ok" {
            info!("SQLite integrity_check passed: zero corruption detected");
            Ok(true)
        } else {
            error!(result = %result, "SQLite integrity_check reported corruption");
            Ok(false)
        }
    }

    /// Execute an explicit WAL checkpoint on the `WritePool`.
    ///
    /// Transmits WAL pages back into the main database file according to the requested mode.
    pub async fn wal_checkpoint(
        &self,
        mode: WalCheckpointMode,
    ) -> Result<WalCheckpointResult, UMHError> {
        let query_str = format!("PRAGMA wal_checkpoint({});", mode.as_str());
        debug!(mode = mode.as_str(), "Executing WAL checkpoint");

        let row = sqlx::query(&query_str)
            .fetch_one(self.pools.write())
            .await
            .map_err(|e| {
                UMHError::Database(format!("WAL checkpoint ({}) failed: {e}", mode.as_str()))
            })?;

        let busy: i32 = row.try_get(0).map_err(|e| {
            UMHError::Database(format!("Failed to parse wal_checkpoint busy column: {e}"))
        })?;
        let log_pages: i32 = row.try_get(1).map_err(|e| {
            UMHError::Database(format!("Failed to parse wal_checkpoint log column: {e}"))
        })?;
        let checkpointed_pages: i32 = row.try_get(2).map_err(|e| {
            UMHError::Database(format!(
                "Failed to parse wal_checkpoint checkpointed column: {e}"
            ))
        })?;

        let result = WalCheckpointResult {
            busy,
            log_pages,
            checkpointed_pages,
        };

        debug!(
            busy = result.busy,
            log_pages = result.log_pages,
            checkpointed = result.checkpointed_pages,
            "WAL checkpoint completed"
        );

        Ok(result)
    }

    /// Execute a lock-free online hot backup using SQLite `VACUUM INTO 'path'`.
    ///
    /// Copies the active database into a clean snapshot target file without interrupting
    /// concurrent readers or writers (`ADR-002`, `FR-HOST-002`).
    pub async fn vacuum_into(&self, backup_path: impl AsRef<Path>) -> Result<(), UMHError> {
        let path_str = backup_path.as_ref().to_string_lossy().replace('\\', "/");
        // Escape any single quotes for SQL literal safety
        let escaped_path = path_str.replace('\'', "''");
        let query_str = format!("VACUUM INTO '{escaped_path}';");

        info!(target_backup = %path_str, "Initiating lock-free online SQLite backup via VACUUM INTO");

        sqlx::query(&query_str)
            .execute(self.pools.write())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Online backup via VACUUM INTO failed: {e}"))
            })?;

        info!(target_backup = %path_str, "Online SQLite backup completed successfully");
        Ok(())
    }

    /// Retrieve active connection pool metrics.
    pub fn stats(&self) -> PoolStats {
        self.pools.stats()
    }

    /// Retrieve active database configuration.
    pub fn config(&self) -> &DbConfig {
        self.pools.config()
    }

    /// Close both connection pools gracefully.
    pub async fn close(&self) {
        self.pools.close().await;
    }
}
