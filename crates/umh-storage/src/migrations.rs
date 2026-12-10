//! Database Schema Migration Engine with Pre-Flight Safety Checks & Rolling-Upgrade Snapshots.
//!
//! Embeds versioned SQL schema migrations and provides transactional execution
//! at boot time using `sqlx::migrate!`, pre-flight integrity + downgrade validation,
//! and automatic pre-upgrade `VACUUM INTO` snapshot capture (`Subphase 7.1.2`).
//!
//! Conforms to `ADR-002`, `FR-HOST-002`, and `FR-HOST-003`.

use serde::{Deserialize, Serialize};
use sqlx::migrate::Migrator;
use sqlx::sqlite::SqlitePool;
use sqlx::Row;
use std::path::Path;
use tracing::{info, warn};
use umh_core::error::UMHError;

/// Embedded SQL migrations compiled directly into the binary.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Report returned by [`run_preflight_checks`] before executing schema upgrades.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationPreflightReport {
    /// Highest currently applied schema version in `_sqlx_migrations` (or `0` if fresh DB).
    pub current_version: i64,
    /// Target highest schema version embedded in this binary.
    pub target_version: i64,
    /// Number of pending migrations waiting to apply.
    pub pending_migrations: usize,
    /// Whether SQLite `PRAGMA quick_check(10)` succeeded.
    pub integrity_ok: bool,
    /// Optional automatic snapshot path created via `VACUUM INTO` before upgrading an existing DB.
    pub pre_upgrade_snapshot: Option<String>,
}

/// Inspects database integrity, applied versions, and pending upgrades without modifying schema.
///
/// Rejects corrupted databases or unsafe downgrades where the database already contains a
/// migration version newer than [`MIGRATOR`] supports.
pub async fn inspect_migration_preflight(
    pool: &SqlitePool,
) -> Result<MigrationPreflightReport, UMHError> {
    let quick_row = sqlx::query("PRAGMA quick_check(10);")
        .fetch_one(pool)
        .await
        .map_err(|e| UMHError::Database(format!("Pre-flight quick_check failed: {e}")))?;
    let quick_result: String = quick_row
        .try_get(0)
        .map_err(|e| UMHError::Database(format!("Pre-flight quick_check parse failed: {e}")))?;
    if quick_result != "ok" {
        return Err(UMHError::Database(format!(
            "Pre-flight integrity check failed: {quick_result}"
        )));
    }

    let table_exists: i64 = sqlx::query(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='_sqlx_migrations';",
    )
    .fetch_one(pool)
    .await
    .map_err(|e| UMHError::Database(format!("Pre-flight schema inspection failed: {e}")))?
    .get(0);

    let applied_versions: Vec<i64> = if table_exists > 0 {
        sqlx::query("SELECT version FROM _sqlx_migrations WHERE success = 1 ORDER BY version ASC;")
            .fetch_all(pool)
            .await
            .map_err(|e| UMHError::Database(format!("Failed reading _sqlx_migrations: {e}")))?
            .into_iter()
            .filter_map(|row| row.try_get::<i64, _>(0).ok())
            .collect()
    } else {
        Vec::new()
    };

    let current_version = applied_versions.last().copied().unwrap_or(0);
    let target_version = MIGRATOR.iter().map(|m| m.version).max().unwrap_or(0);

    if current_version > target_version {
        return Err(UMHError::Database(format!(
            "Unsafe database downgrade detected: database schema version {current_version} exceeds binary target {target_version}"
        )));
    }

    let pending_migrations = MIGRATOR
        .iter()
        .filter(|m| !applied_versions.contains(&m.version))
        .count();

    Ok(MigrationPreflightReport {
        current_version,
        target_version,
        pending_migrations,
        integrity_ok: true,
        pre_upgrade_snapshot: None,
    })
}

/// Runs pre-flight checks and optionally captures an atomic `VACUUM INTO` snapshot when
/// upgrading an existing non-empty database with pending migrations.
pub async fn run_preflight_checks(
    pool: &SqlitePool,
    db_path: Option<&Path>,
) -> Result<MigrationPreflightReport, UMHError> {
    let mut report = inspect_migration_preflight(pool).await?;

    if report.pending_migrations > 0 && report.current_version > 0 {
        if let Some(path) = db_path {
            if let Some(file_name) = path.file_name().and_then(|s| s.to_str()) {
                let snap_name = format!("{file_name}.pre-upgrade-v{}.bak", report.current_version);
                let snap_path = path.with_file_name(snap_name);
                if snap_path.exists() {
                    let _ = std::fs::remove_file(&snap_path);
                }
                let path_str = snap_path.to_string_lossy().replace('\\', "/");
                let escaped = path_str.replace('\'', "''");
                let sql = format!("VACUUM INTO '{escaped}';");
                sqlx::query(&sql).execute(pool).await.map_err(|e| {
                    UMHError::Database(format!(
                        "Failed creating pre-upgrade snapshot at {path_str}: {e}"
                    ))
                })?;
                info!(
                    snapshot = %path_str,
                    from_version = report.current_version,
                    to_version = report.target_version,
                    "Captured pre-upgrade SQLite rollback snapshot"
                );
                report.pre_upgrade_snapshot = Some(path_str);
            }
        } else {
            warn!(
                "Pending schema upgrade detected without disk path; skipping file snapshot capture"
            );
        }
    }

    Ok(report)
}

/// Execute all pending embedded migrations on the provided connection pool.
///
/// Migrations are executed within a transaction. Checks cryptographic checksums
/// to ensure schema migration integrity.
pub async fn run_migrations(pool: &SqlitePool) -> Result<(), UMHError> {
    info!("Running database schema migrations...");
    let _report = inspect_migration_preflight(pool).await?;
    MIGRATOR
        .run(pool)
        .await
        .map_err(|e| UMHError::Database(format!("Database schema migration failed: {e}")))?;
    info!("All database schema migrations applied successfully");
    Ok(())
}
