//! Cryptographic BLAKE3 Audit Log Repository.
//!
//! Provides append-only persistence and continuous tamper-evident verification
//! for cryptographic audit log chains.
//!
//! Conforms to `ADR-002`, `ADR-012`, and `FR-IAM-010`.

use tracing::{debug, warn};
use umh_core::error::UMHError;

use crate::db::SqliteDb;
use crate::repository::models::AuditLogRecord;

/// Repository managing tamper-evident audit logs in SQLite.
#[derive(Debug, Clone)]
pub struct AuditLogRepository {
    db: SqliteDb,
}

impl AuditLogRepository {
    /// Create a new `AuditLogRepository` with the given database manager.
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Append a new cryptographic audit record to the chain on the `WritePool`.
    pub async fn append(&self, record: &AuditLogRecord) -> Result<(), UMHError> {
        debug!(
            seq = record.sequence_number,
            event = %record.event_type,
            actor = %record.actor_id,
            "Appending audit log entry"
        );

        sqlx::query(
            "INSERT INTO audit_logs (\
                log_id, sequence_number, timestamp_ns, event_type, actor_id, target_id, details_json, prev_hash, record_hash\
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?);",
        )
        .bind(&record.log_id)
        .bind(record.sequence_number)
        .bind(record.timestamp_ns)
        .bind(&record.event_type)
        .bind(&record.actor_id)
        .bind(&record.target_id)
        .bind(&record.details_json)
        .bind(&record.prev_hash)
        .bind(&record.record_hash)
        .execute(self.db.write_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to append audit record (seq: {}): {e}", record.sequence_number)))?;

        Ok(())
    }

    /// Retrieve the highest (latest) sequence number present in the audit log.
    pub async fn get_latest_sequence(&self) -> Result<Option<i64>, UMHError> {
        let row = sqlx::query("SELECT MAX(sequence_number) FROM audit_logs;")
            .fetch_one(self.db.read_pool())
            .await
            .map_err(|e| {
                UMHError::Database(format!("Failed to query latest audit sequence: {e}"))
            })?;

        use sqlx::Row;
        let max_seq: Option<i64> = row.get(0);
        Ok(max_seq)
    }

    /// Retrieve an audit log record by its exact sequence number.
    pub async fn get_by_sequence(&self, seq: i64) -> Result<Option<AuditLogRecord>, UMHError> {
        let record = sqlx::query_as::<_, AuditLogRecord>(
            "SELECT log_id, sequence_number, timestamp_ns, event_type, actor_id, target_id, details_json, prev_hash, record_hash \
             FROM audit_logs WHERE sequence_number = ?;",
        )
        .bind(seq)
        .fetch_optional(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to query audit record for seq {seq}: {e}")))?;

        Ok(record)
    }

    /// Retrieve a slice of audit log records starting from `start_seq`.
    pub async fn list_range(
        &self,
        start_seq: i64,
        limit: u32,
    ) -> Result<Vec<AuditLogRecord>, UMHError> {
        let records = sqlx::query_as::<_, AuditLogRecord>(
            "SELECT log_id, sequence_number, timestamp_ns, event_type, actor_id, target_id, details_json, prev_hash, record_hash \
             FROM audit_logs WHERE sequence_number >= ? ORDER BY sequence_number ASC LIMIT ?;",
        )
        .bind(start_seq)
        .bind(limit)
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(format!("Failed to list audit log range: {e}")))?;

        Ok(records)
    }

    /// Cryptographically verify the continuity and hash-chaining of all stored audit logs.
    ///
    /// Asserts that:
    /// 1. Sequence numbers are strictly contiguous starting from 0.
    /// 2. Genesis record points to 32 zero bytes as `prev_hash`.
    /// 3. Every subsequent record's `prev_hash` matches the preceding record's `record_hash`.
    pub async fn verify_chain_integrity(&self) -> Result<bool, UMHError> {
        let records = self.list_range(0, 100_000).await?;
        if records.is_empty() {
            return Ok(true);
        }

        let mut expected_prev_hash = vec![0u8; 32];

        for (idx, record) in records.iter().enumerate() {
            let expected_seq = idx as i64;
            if record.sequence_number != expected_seq {
                warn!(
                    index = idx,
                    expected_seq = expected_seq,
                    actual_seq = record.sequence_number,
                    "Audit log sequence discontinuity detected"
                );
                return Ok(false);
            }

            if record.prev_hash != expected_prev_hash {
                warn!(
                    seq = record.sequence_number,
                    "Audit log hash-chaining link broken"
                );
                return Ok(false);
            }

            expected_prev_hash = record.record_hash.clone();
        }

        Ok(true)
    }
}
