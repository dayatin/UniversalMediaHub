//! Dual-Pool SQLite WAL Connection Engine & Configuration.
//!
//! Implements `ADR-002` (Dual-Pool SQLite WAL Concurrency Model) and conforms to `FR-HOST-002`,
//! `NFR-PERF-001`, and `NFR-REL-001`.
//!
//! Segregates database operations into two independent pools:
//! 1. `ReadPool`: Up to 16 concurrent read-only connections with `PRAGMA query_only = ON`.
//! 2. `WritePool`: Strictly 1 serialized read-write connection with `busy_timeout = 5000ms`.
//!
//! In SQLite Write-Ahead Logging (WAL) mode, readers never block writers, and writers
//! never block readers. Segregating into a single dedicated writer guarantees that
//! write-write contention (`SQLITE_BUSY`) is mathematically impossible.

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use sqlx::pool::PoolConnection;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions, SqliteSynchronous,
};
use sqlx::Sqlite;
use tracing::{debug, info};
use umh_core::error::UMHError;

/// Default maximum concurrent read connections for the `ReadPool`.
pub const DEFAULT_MAX_READ_CONNECTIONS: u32 = 16;

/// Default minimum read connections maintained in `ReadPool`.
pub const DEFAULT_MIN_READ_CONNECTIONS: u32 = 1;

/// Strictly enforced maximum write connections for `WritePool` (`ADR-002`).
pub const STRICT_MAX_WRITE_CONNECTIONS: u32 = 1;

/// Default busy timeout for acquiring OS file locks (5,000 milliseconds).
pub const DEFAULT_BUSY_TIMEOUT: Duration = Duration::from_millis(5000);

/// Default connection acquire timeout from the pool (5,000 milliseconds).
pub const DEFAULT_ACQUIRE_TIMEOUT: Duration = Duration::from_millis(5000);

/// Default idle connection timeout before harvesting (10 minutes).
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(600);

/// Default maximum connection lifetime (30 minutes).
pub const DEFAULT_MAX_LIFETIME: Duration = Duration::from_secs(1800);

/// Default memory-mapped I/O size (256 MB = 268,435,456 bytes).
pub const DEFAULT_MMAP_SIZE_BYTES: i64 = 268_435_456;

/// Default page cache size (-32,000 kibibytes = ~32 MB). Negative values denote KiB.
pub const DEFAULT_CACHE_SIZE_PAGES: i64 = -32_000;

/// Default WAL autocheckpoint threshold (1,000 pages = ~4 MB with 4KB pages).
pub const DEFAULT_WAL_AUTOCHECKPOINT_PAGES: u32 = 1000;

/// Configuration for SQLite Dual-Pool connection engines.
#[derive(Debug, Clone)]
pub struct DbConfig {
    /// Connection URL or filesystem path (e.g. `sqlite://umh.db`, `umh.db`, `sqlite::memory:`).
    pub database_url: String,
    /// Maximum concurrent read connections (up to 16).
    pub max_read_connections: u32,
    /// Minimum warm read connections.
    pub min_read_connections: u32,
    /// Maximum write connections (strictly 1).
    pub max_write_connections: u32,
    /// Connection acquisition timeout from pool.
    pub acquire_timeout: Duration,
    /// SQLite busy handler timeout before returning `SQLITE_BUSY`.
    pub busy_timeout: Duration,
    /// Idle connection reap timeout.
    pub idle_timeout: Option<Duration>,
    /// Maximum connection lifetime before recycling.
    pub max_lifetime: Option<Duration>,
    /// Memory-mapped I/O byte size (`PRAGMA mmap_size`).
    pub mmap_size_bytes: i64,
    /// Cache size in KiB (negative) or pages (positive) (`PRAGMA cache_size`).
    pub cache_size_pages: i64,
    /// Autocheckpoint threshold in pages (`PRAGMA wal_autocheckpoint`).
    pub wal_autocheckpoint_pages: u32,
    /// Create the database file if it does not already exist.
    pub create_if_missing: bool,
}

impl Default for DbConfig {
    fn default() -> Self {
        Self {
            database_url: "sqlite://umh.db".to_string(),
            max_read_connections: DEFAULT_MAX_READ_CONNECTIONS,
            min_read_connections: DEFAULT_MIN_READ_CONNECTIONS,
            max_write_connections: STRICT_MAX_WRITE_CONNECTIONS,
            acquire_timeout: DEFAULT_ACQUIRE_TIMEOUT,
            busy_timeout: DEFAULT_BUSY_TIMEOUT,
            idle_timeout: Some(DEFAULT_IDLE_TIMEOUT),
            max_lifetime: Some(DEFAULT_MAX_LIFETIME),
            mmap_size_bytes: DEFAULT_MMAP_SIZE_BYTES,
            cache_size_pages: DEFAULT_CACHE_SIZE_PAGES,
            wal_autocheckpoint_pages: DEFAULT_WAL_AUTOCHECKPOINT_PAGES,
            create_if_missing: true,
        }
    }
}

impl DbConfig {
    /// Create a database configuration pointing to a local filesystem file path.
    pub fn from_file(path: impl AsRef<Path>) -> Self {
        let normalized = path.as_ref().to_string_lossy().replace('\\', "/");
        let database_url = if normalized.starts_with("sqlite:") {
            normalized
        } else {
            format!("sqlite://{normalized}")
        };
        Self {
            database_url,
            ..Default::default()
        }
    }

    /// Create an isolated in-memory shared database configuration for high-speed testing.
    ///
    /// Uses SQLite URI syntax `mode=memory&cache=shared` so that both read and write pools
    /// share the same in-memory database instance.
    pub fn in_memory_shared(db_name: &str) -> Self {
        Self {
            database_url: format!("sqlite://file:{db_name}?mode=memory&cache=shared"),
            ..Default::default()
        }
    }

    /// Configure maximum concurrent read connections (capped between 1 and 64).
    pub fn with_max_read_connections(mut self, max: u32) -> Self {
        self.max_read_connections = max.clamp(1, 64);
        self
    }

    /// Configure acquire timeout.
    pub fn with_acquire_timeout(mut self, timeout: Duration) -> Self {
        self.acquire_timeout = timeout;
        self
    }

    /// Configure busy timeout.
    pub fn with_busy_timeout(mut self, timeout: Duration) -> Self {
        self.busy_timeout = timeout;
        self
    }

    /// Build the base `SqliteConnectOptions` parsed from `database_url`.
    fn build_connect_options(&self) -> Result<SqliteConnectOptions, UMHError> {
        let opts = if self.database_url.starts_with("sqlite:") {
            SqliteConnectOptions::from_str(&self.database_url).map_err(|e| {
                UMHError::Database(format!("Invalid SQLite URL '{}': {e}", self.database_url))
            })?
        } else {
            SqliteConnectOptions::new().filename(&self.database_url)
        };
        Ok(opts)
    }

    /// Build write connection options applying all mandatory WAL and performance PRAGMAs.
    pub(crate) fn build_write_options(&self) -> Result<SqliteConnectOptions, UMHError> {
        let opts = self
            .build_connect_options()?
            .create_if_missing(self.create_if_missing)
            .read_only(false)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(self.busy_timeout)
            .pragma("query_only", "OFF")
            .pragma("mmap_size", self.mmap_size_bytes.to_string())
            .pragma("cache_size", self.cache_size_pages.to_string())
            .pragma(
                "wal_autocheckpoint",
                self.wal_autocheckpoint_pages.to_string(),
            )
            .pragma("temp_store", "MEMORY");

        Ok(opts)
    }

    /// Build read connection options with `PRAGMA query_only = ON` and `read_only = true`.
    pub(crate) fn build_read_options(&self) -> Result<SqliteConnectOptions, UMHError> {
        let opts = self
            .build_connect_options()?
            .create_if_missing(false)
            .read_only(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(self.busy_timeout)
            .pragma("query_only", "ON")
            .pragma("mmap_size", self.mmap_size_bytes.to_string())
            .pragma("cache_size", self.cache_size_pages.to_string())
            .pragma(
                "wal_autocheckpoint",
                self.wal_autocheckpoint_pages.to_string(),
            )
            .pragma("temp_store", "MEMORY");

        Ok(opts)
    }
}

/// Real-time connection pool metrics snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolStats {
    /// Total connections currently held in ReadPool.
    pub read_pool_size: u32,
    /// Idle read connections currently available.
    pub read_pool_idle: usize,
    /// Total connections currently held in WritePool (always 0 or 1).
    pub write_pool_size: u32,
    /// Idle write connections currently available (0 or 1).
    pub write_pool_idle: usize,
}

/// Dual connection pool segregating concurrent reads from serialized writes.
#[derive(Debug, Clone)]
pub struct DualPool {
    read_pool: SqlitePool,
    write_pool: SqlitePool,
    config: DbConfig,
}

impl DualPool {
    /// Initialize both SQLite connection pools according to `ADR-002`.
    ///
    /// 1. Connects the serialized `WritePool` first with `create_if_missing` to ensure
    ///    database file creation, WAL mode activation, and schema accessibility.
    /// 2. Connects the concurrent `ReadPool` with `PRAGMA query_only = ON` and `read_only(true)`.
    pub async fn connect(config: DbConfig) -> Result<Self, UMHError> {
        info!(
            database_url = %config.database_url,
            max_read = config.max_read_connections,
            max_write = config.max_write_connections,
            "Initializing SQLite Dual-Pool connection engine (ADR-002)"
        );

        // 1. Establish serialized WritePool first
        let write_options = config.build_write_options()?;
        let mut write_pool_builder = SqlitePoolOptions::new()
            .max_connections(STRICT_MAX_WRITE_CONNECTIONS)
            .min_connections(1)
            .acquire_timeout(config.acquire_timeout);

        if let Some(idle) = config.idle_timeout {
            write_pool_builder = write_pool_builder.idle_timeout(idle);
        }
        if let Some(lifetime) = config.max_lifetime {
            write_pool_builder = write_pool_builder.max_lifetime(lifetime);
        }

        let write_pool = write_pool_builder
            .connect_with(write_options)
            .await
            .map_err(|e| UMHError::Database(format!("Failed to connect WritePool: {e}")))?;

        debug!("WritePool initialized successfully with strictly 1 serialized connection");

        // 2. Establish concurrent ReadPool
        let read_options = config.build_read_options()?;
        let mut read_pool_builder = SqlitePoolOptions::new()
            .max_connections(config.max_read_connections)
            .min_connections(config.min_read_connections)
            .acquire_timeout(config.acquire_timeout);

        if let Some(idle) = config.idle_timeout {
            read_pool_builder = read_pool_builder.idle_timeout(idle);
        }
        if let Some(lifetime) = config.max_lifetime {
            read_pool_builder = read_pool_builder.max_lifetime(lifetime);
        }

        let read_pool = read_pool_builder
            .connect_with(read_options)
            .await
            .map_err(|e| UMHError::Database(format!("Failed to connect ReadPool: {e}")))?;

        debug!(
            max_connections = config.max_read_connections,
            "ReadPool initialized successfully with query_only=ON"
        );

        Ok(Self {
            read_pool,
            write_pool,
            config,
        })
    }

    /// Access reference to the concurrent `ReadPool`.
    #[inline]
    pub fn read(&self) -> &SqlitePool {
        &self.read_pool
    }

    /// Access reference to the strictly serialized `WritePool`.
    #[inline]
    pub fn write(&self) -> &SqlitePool {
        &self.write_pool
    }

    /// Acquire a dedicated connection from the concurrent `ReadPool`.
    pub async fn acquire_read(&self) -> Result<PoolConnection<Sqlite>, UMHError> {
        self.read_pool
            .acquire()
            .await
            .map_err(|e| UMHError::Database(format!("Failed to acquire read connection: {e}")))
    }

    /// Acquire the single serialized connection from `WritePool`.
    pub async fn acquire_write(&self) -> Result<PoolConnection<Sqlite>, UMHError> {
        self.write_pool
            .acquire()
            .await
            .map_err(|e| UMHError::Database(format!("Failed to acquire write connection: {e}")))
    }

    /// Get real-time connection pool allocation statistics.
    pub fn stats(&self) -> PoolStats {
        PoolStats {
            read_pool_size: self.read_pool.size(),
            read_pool_idle: self.read_pool.num_idle(),
            write_pool_size: self.write_pool.size(),
            write_pool_idle: self.write_pool.num_idle(),
        }
    }

    /// Get active database configuration.
    pub fn config(&self) -> &DbConfig {
        &self.config
    }

    /// Close both connection pools gracefully.
    pub async fn close(&self) {
        info!("Closing SQLite Dual-Pool connection engine");
        self.read_pool.close().await;
        self.write_pool.close().await;
    }
}
