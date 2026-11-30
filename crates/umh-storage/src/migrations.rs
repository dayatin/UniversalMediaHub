//! Database Schema Migration Engine.
//!
//! Embeds versioned SQL schema migrations and provides transactional execution
//! at boot time using `sqlx::migrate!`.
//!
//! Conforms to `ADR-002`, `FR-HOST-002`, and `FR-HOST-003`.

use sqlx::migrate::Migrator;
use sqlx::sqlite::SqlitePool;
use tracing::info;
use umh_core::error::UMHError;

/// Embedded SQL migrations compiled directly into the binary.
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Execute all pending embedded migrations on the provided connection pool.
///
/// Migrations are executed within a transaction. Checks cryptographic checksums
/// to ensure schema migration integrity.
pub async fn run_migrations(pool: &SqlitePool) -> Result<(), UMHError> {
    info!("Running database schema migrations...");
    MIGRATOR
        .run(pool)
        .await
        .map_err(|e| UMHError::Database(format!("Database schema migration failed: {e}")))?;
    info!("All database schema migrations applied successfully");
    Ok(())
}
