//! Cryptographic audit log query, tamper verification, and compliance export engine.
//!
//! Governed by: FR-ADM-001, FR-IAM-010, NFR-SEC-002, ADR-001, ADR-012, UMH-ARCH-BASELINE-V1.0
//!
//! Provides rich filtering, hash-chain integrity verification, and multi-format compliance exports
//! (RFC 4180 CSV and JSON) across the append-only BLAKE3 audit log ledger.

#![forbid(unsafe_code)]

use crate::error::UMHError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Normalized record representation of a cryptographic audit log event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticAuditRecord {
    /// Monotonically incrementing sequence number (0, 1, 2, ...).
    pub sequence_number: u64,
    /// UTC timestamp of event occurrence in epoch milliseconds.
    pub timestamp_utc_ms: u64,
    /// Actor category ("System", "Account", "Device", "Anonymous").
    pub actor_type: String,
    /// Specific account ID or device ID, if applicable.
    pub actor_id: Option<String>,
    /// Classification name of the security or storage event.
    pub event_type: String,
    /// URN of the targeted resource (e.g., "urn:umh:storage:root:1").
    pub resource_urn: String,
    /// Hex-encoded BLAKE3 hash of the preceding record in the chain.
    pub prev_hash_hex: String,
    /// Hex-encoded BLAKE3 hash of this record.
    pub entry_hash_hex: String,
    /// Result outcome ("Success", "Denied", "Error").
    pub outcome: String,
    /// Contextual JSON payload with event parameters.
    pub details_json: String,
}

/// Multi-dimensional search filter for querying the audit ledger.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditLogQueryFilter {
    /// Filter by actor category (case-insensitive substring or exact match).
    pub actor_type: Option<String>,
    /// Filter by specific actor account ID or device ID.
    pub actor_id: Option<String>,
    /// Filter by event classification name (e.g. "AuthLoginSuccess").
    pub event_type: Option<String>,
    /// Filter by resource URN prefix (e.g., "urn:umh:storage:").
    pub resource_urn_prefix: Option<String>,
    /// Filter by outcome ("Success", "Denied", "Error").
    pub outcome: Option<String>,
    /// Minimum timestamp in epoch milliseconds (inclusive).
    pub start_time_ms: Option<u64>,
    /// Maximum timestamp in epoch milliseconds (inclusive).
    pub end_time_ms: Option<u64>,
    /// Minimum sequence number (inclusive).
    pub start_seq: Option<u64>,
    /// Maximum number of matching records to return (defaults to 50, max 200).
    pub limit: Option<usize>,
    /// Pagination offset within matching records.
    pub offset: Option<usize>,
}

/// Result returned from an audit log query execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditQueryResult {
    /// Filtered subset of records matching the query parameters.
    pub records: Vec<DiagnosticAuditRecord>,
    /// Total count of records matching the criteria across the entire ledger.
    pub total_matching: usize,
    /// Number of records returned in this page.
    pub returned_count: usize,
    /// Whether additional matching records exist beyond this page.
    pub has_more: bool,
}

/// High-level statistical summary of an audit ledger slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditSummary {
    /// Total number of evaluated audit events.
    pub total_records: usize,
    /// Epoch timestamp of the earliest recorded event.
    pub earliest_timestamp_ms: Option<u64>,
    /// Epoch timestamp of the latest recorded event.
    pub latest_timestamp_ms: Option<u64>,
    /// Aggregate breakdown by event classification.
    pub events_by_type: HashMap<String, usize>,
    /// Aggregate breakdown by outcome.
    pub events_by_outcome: HashMap<String, usize>,
}

/// Verification report validating cryptographic integrity of an audit chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditVerificationReport {
    /// Whether the hash chain is 100% unbroken and sequentially intact.
    pub is_valid: bool,
    /// Total number of consecutive records successfully verified.
    pub total_records_checked: usize,
    /// Sequence number of the first invalid or broken record, if any.
    pub broken_sequence_number: Option<u64>,
    /// Diagnostic description if verification failed.
    pub failure_reason: Option<String>,
}

/// Query and compliance export engine for the cryptographic audit log.
#[derive(Debug, Clone, Default)]
pub struct AuditQueryEngine;

impl AuditQueryEngine {
    /// Creates a new audit query engine instance.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Evaluates a query filter against an audit records collection.
    #[must_use]
    pub fn filter_records(
        &self,
        records: &[DiagnosticAuditRecord],
        filter: &AuditLogQueryFilter,
    ) -> AuditQueryResult {
        let matching: Vec<&DiagnosticAuditRecord> = records
            .iter()
            .filter(|r| {
                if let Some(ref actor_type) = filter.actor_type {
                    if !r.actor_type.eq_ignore_ascii_case(actor_type) {
                        return false;
                    }
                }
                if let Some(ref actor_id) = filter.actor_id {
                    match &r.actor_id {
                        Some(id) if id == actor_id => {}
                        _ => return false,
                    }
                }
                if let Some(ref event_type) = filter.event_type {
                    if &r.event_type != event_type {
                        return false;
                    }
                }
                if let Some(ref prefix) = filter.resource_urn_prefix {
                    if !r.resource_urn.starts_with(prefix) {
                        return false;
                    }
                }
                if let Some(ref outcome) = filter.outcome {
                    if !r.outcome.eq_ignore_ascii_case(outcome) {
                        return false;
                    }
                }
                if let Some(start_ts) = filter.start_time_ms {
                    if r.timestamp_utc_ms < start_ts {
                        return false;
                    }
                }
                if let Some(end_ts) = filter.end_time_ms {
                    if r.timestamp_utc_ms > end_ts {
                        return false;
                    }
                }
                if let Some(start_seq) = filter.start_seq {
                    if r.sequence_number < start_seq {
                        return false;
                    }
                }
                true
            })
            .collect();

        let total_matching = matching.len();
        let offset = filter.offset.unwrap_or(0);
        let limit = filter.limit.unwrap_or(50).clamp(1, 200);

        let paged: Vec<DiagnosticAuditRecord> = matching
            .into_iter()
            .skip(offset)
            .take(limit)
            .cloned()
            .collect();

        let returned_count = paged.len();
        let has_more = offset + returned_count < total_matching;

        AuditQueryResult {
            records: paged,
            total_matching,
            returned_count,
            has_more,
        }
    }

    /// Computes statistical metrics across a collection of audit records.
    #[must_use]
    pub fn summarize(&self, records: &[DiagnosticAuditRecord]) -> AuditSummary {
        let mut events_by_type = HashMap::new();
        let mut events_by_outcome = HashMap::new();
        let mut earliest = None;
        let mut latest = None;

        for r in records {
            *events_by_type.entry(r.event_type.clone()).or_insert(0) += 1;
            *events_by_outcome.entry(r.outcome.clone()).or_insert(0) += 1;

            earliest =
                Some(earliest.map_or(r.timestamp_utc_ms, |min: u64| min.min(r.timestamp_utc_ms)));
            latest =
                Some(latest.map_or(r.timestamp_utc_ms, |max: u64| max.max(r.timestamp_utc_ms)));
        }

        AuditSummary {
            total_records: records.len(),
            earliest_timestamp_ms: earliest,
            latest_timestamp_ms: latest,
            events_by_type,
            events_by_outcome,
        }
    }

    /// Verifies sequence continuity and hash-chain linkage against an expected genesis hash.
    #[must_use]
    #[allow(clippy::explicit_counter_loop)]
    pub fn verify_chain_integrity(
        &self,
        records: &[DiagnosticAuditRecord],
        genesis_hash_hex: &str,
    ) -> AuditVerificationReport {
        if records.is_empty() {
            return AuditVerificationReport {
                is_valid: true,
                total_records_checked: 0,
                broken_sequence_number: None,
                failure_reason: None,
            };
        }

        let mut expected_prev_hash = genesis_hash_hex.to_string();
        let mut expected_seq: u64 = 0;
        let mut prev_ts: u64 = 0;

        for (idx, record) in records.iter().enumerate() {
            // 1. Verify sequence monotonicity
            if record.sequence_number != expected_seq {
                return AuditVerificationReport {
                    is_valid: false,
                    total_records_checked: idx,
                    broken_sequence_number: Some(record.sequence_number),
                    failure_reason: Some(format!(
                        "Sequence gap detected: expected seq #{expected_seq}, found #{}",
                        record.sequence_number
                    )),
                };
            }

            // 2. Verify timestamp monotonicity (clocks may not roll backwards)
            if record.timestamp_utc_ms < prev_ts {
                return AuditVerificationReport {
                    is_valid: false,
                    total_records_checked: idx,
                    broken_sequence_number: Some(record.sequence_number),
                    failure_reason: Some(format!(
                        "Timestamp rollback detected at seq #{}: prev_ts={prev_ts}, curr_ts={}",
                        record.sequence_number, record.timestamp_utc_ms
                    )),
                };
            }

            // 3. Verify previous hash chaining
            if !record
                .prev_hash_hex
                .eq_ignore_ascii_case(&expected_prev_hash)
            {
                return AuditVerificationReport {
                    is_valid: false,
                    total_records_checked: idx,
                    broken_sequence_number: Some(record.sequence_number),
                    failure_reason: Some(format!(
                        "Cryptographic hash chain broken at seq #{}: expected prev_hash={}, stored={}",
                        record.sequence_number, expected_prev_hash, record.prev_hash_hex
                    )),
                };
            }

            expected_prev_hash = record.entry_hash_hex.clone();
            prev_ts = record.timestamp_utc_ms;
            expected_seq += 1;
        }

        AuditVerificationReport {
            is_valid: true,
            total_records_checked: records.len(),
            broken_sequence_number: None,
            failure_reason: None,
        }
    }

    /// Exports audit records in RFC 4180 CSV format.
    #[must_use]
    pub fn export_csv(&self, records: &[DiagnosticAuditRecord]) -> String {
        let mut csv = String::new();
        // CSV Header
        csv.push_str("sequence_number,timestamp_utc_ms,actor_type,actor_id,event_type,resource_urn,prev_hash_hex,entry_hash_hex,outcome,details_json\r\n");

        for r in records {
            let actor_id_str = r.actor_id.as_deref().unwrap_or("");
            // Escape details_json per RFC 4180: double internal quotes
            let escaped_details = r.details_json.replace('"', "\"\"");

            let line = format!(
                "{},{},\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\r\n",
                r.sequence_number,
                r.timestamp_utc_ms,
                r.actor_type,
                actor_id_str,
                r.event_type,
                r.resource_urn,
                r.prev_hash_hex,
                r.entry_hash_hex,
                r.outcome,
                escaped_details
            );
            csv.push_str(&line);
        }

        csv
    }

    /// Exports audit records as formatted JSON.
    ///
    /// # Errors
    /// Returns `UMHError::System` on serialization failure.
    pub fn export_json(&self, records: &[DiagnosticAuditRecord]) -> Result<String, UMHError> {
        serde_json::to_string_pretty(records).map_err(|e| {
            UMHError::Internal(format!("Failed to serialize audit records to JSON: {e}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_records() -> Vec<DiagnosticAuditRecord> {
        vec![
            DiagnosticAuditRecord {
                sequence_number: 0,
                timestamp_utc_ms: 1700000000000,
                actor_type: "Account".to_string(),
                actor_id: Some("acc_admin_1".to_string()),
                event_type: "AuthLoginSuccess".to_string(),
                resource_urn: "urn:umh:auth:session".to_string(),
                prev_hash_hex: "0000genesis".to_string(),
                entry_hash_hex: "1111entry".to_string(),
                outcome: "Success".to_string(),
                details_json: "{\"ip\":\"127.0.0.1\"}".to_string(),
            },
            DiagnosticAuditRecord {
                sequence_number: 1,
                timestamp_utc_ms: 1700000010000,
                actor_type: "Account".to_string(),
                actor_id: Some("acc_admin_1".to_string()),
                event_type: "StorageRootAdded".to_string(),
                resource_urn: "urn:umh:storage:root:1".to_string(),
                prev_hash_hex: "1111entry".to_string(),
                entry_hash_hex: "2222entry".to_string(),
                outcome: "Success".to_string(),
                details_json: "{\"path\":\"/media\"}".to_string(),
            },
            DiagnosticAuditRecord {
                sequence_number: 2,
                timestamp_utc_ms: 1700000020000,
                actor_type: "System".to_string(),
                actor_id: None,
                event_type: "DeviceRevoked".to_string(),
                resource_urn: "urn:umh:device:dev_bad".to_string(),
                prev_hash_hex: "2222entry".to_string(),
                entry_hash_hex: "3333entry".to_string(),
                outcome: "Denied".to_string(),
                details_json: "{\"reason\":\"invalid_signature\"}".to_string(),
            },
        ]
    }

    #[test]
    fn test_audit_query_filtering_and_pagination() {
        let engine = AuditQueryEngine::new();
        let records = sample_records();

        // Query by event_type
        let filter = AuditLogQueryFilter {
            event_type: Some("StorageRootAdded".to_string()),
            ..Default::default()
        };
        let res = engine.filter_records(&records, &filter);
        assert_eq!(res.total_matching, 1);
        assert_eq!(res.records[0].sequence_number, 1);

        // Query by actor_type
        let filter_acc = AuditLogQueryFilter {
            actor_type: Some("Account".to_string()),
            ..Default::default()
        };
        let res_acc = engine.filter_records(&records, &filter_acc);
        assert_eq!(res_acc.total_matching, 2);

        // Pagination test
        let filter_page = AuditLogQueryFilter {
            limit: Some(1),
            offset: Some(1),
            ..Default::default()
        };
        let res_page = engine.filter_records(&records, &filter_page);
        assert_eq!(res_page.total_matching, 3);
        assert_eq!(res_page.returned_count, 1);
        assert_eq!(res_page.records[0].sequence_number, 1);
        assert!(res_page.has_more);
    }

    #[test]
    fn test_audit_chain_verification_and_tamper_detection() {
        let engine = AuditQueryEngine::new();
        let records = sample_records();

        // 1. Verify clean chain
        let report = engine.verify_chain_integrity(&records, "0000genesis");
        assert!(report.is_valid);
        assert_eq!(report.total_records_checked, 3);

        // 2. Tamper with a hash
        let mut tampered = records.clone();
        tampered[1].prev_hash_hex = "broken_link".to_string();
        let tampered_report = engine.verify_chain_integrity(&tampered, "0000genesis");
        assert!(!tampered_report.is_valid);
        assert_eq!(tampered_report.broken_sequence_number, Some(1));
        assert!(tampered_report
            .failure_reason
            .unwrap()
            .contains("hash chain broken"));
    }

    #[test]
    fn test_audit_csv_and_json_export() {
        let engine = AuditQueryEngine::new();
        let records = sample_records();

        let csv = engine.export_csv(&records);
        assert!(csv.starts_with("sequence_number,timestamp_utc_ms"));
        assert!(csv.contains("\"AuthLoginSuccess\""));
        assert!(csv.contains("{\"\"ip\"\":\"\"127.0.0.1\"\"}")); // RFC 4180 double-quote escaping check

        let json = engine
            .export_json(&records)
            .expect("JSON export should succeed");
        assert!(json.contains("\"sequence_number\": 0"));
    }
}
