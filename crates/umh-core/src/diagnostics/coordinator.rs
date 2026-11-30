//! Central system administration and diagnostics coordinator.
//!
//! Governed by: FR-ADM-001, FR-HOST-002, FR-HOST-003, ADR-001, UMH-ARCH-BASELINE-V1.0
//!
//! Unifies the real-time system diagnostics engine, self-healing watchdog daemon,
//! multi-node cluster health aggregator, disaster recovery manager, and cryptographic audit query engine.

#![forbid(unsafe_code)]

use crate::error::UMHError;
use std::sync::{Arc, RwLock};

use super::{
    audit_query::{
        AuditLogQueryFilter, AuditQueryEngine, AuditQueryResult, AuditSummary,
        AuditVerificationReport, DiagnosticAuditRecord,
    },
    cluster::{ClusterHealthAggregator, ClusterLink, ClusterNodeDescriptor, ClusterTopologyMap},
    disaster_recovery::{DisasterRecoveryManager, RestoreValidationReport},
    system_diag::{
        DiagnosticsRawInputs, DiagnosticsThresholds, SystemDiagnosticsEngine,
        SystemDiagnosticsSnapshot,
    },
    watchdog::{
        SelfHealingWatchdog, StagingFileMetadata, WatchdogConfig, WatchdogReport,
        WatchdogSessionTracker,
    },
};

/// Master coordinator managing system diagnostics, self-healing, cluster topology, and disaster recovery.
#[derive(Debug, Clone)]
pub struct DiagnosticsCoordinator {
    local_node_id: String,
    system_engine: SystemDiagnosticsEngine,
    watchdog: SelfHealingWatchdog,
    session_tracker: Arc<RwLock<WatchdogSessionTracker>>,
    cluster_aggregator: Arc<RwLock<ClusterHealthAggregator>>,
    disaster_recovery: DisasterRecoveryManager,
    audit_query: AuditQueryEngine,
}

impl DiagnosticsCoordinator {
    /// Creates a new diagnostics coordinator bound to the specified local node identifier.
    #[must_use]
    pub fn new(local_node_id: String) -> Self {
        let cluster_agg = ClusterHealthAggregator::new(local_node_id.clone());
        Self {
            local_node_id,
            system_engine: SystemDiagnosticsEngine::new(),
            watchdog: SelfHealingWatchdog::new(),
            session_tracker: Arc::new(RwLock::new(WatchdogSessionTracker::new())),
            cluster_aggregator: Arc::new(RwLock::new(cluster_agg)),
            disaster_recovery: DisasterRecoveryManager::new(),
            audit_query: AuditQueryEngine::new(),
        }
    }

    /// Creates a new diagnostics coordinator with customized thresholds and watchdog configuration.
    #[must_use]
    pub fn with_options(
        local_node_id: String,
        thresholds: DiagnosticsThresholds,
        watchdog_config: WatchdogConfig,
    ) -> Self {
        let cluster_agg = ClusterHealthAggregator::new(local_node_id.clone());
        Self {
            local_node_id,
            system_engine: SystemDiagnosticsEngine::with_thresholds(thresholds),
            watchdog: SelfHealingWatchdog::with_config(watchdog_config),
            session_tracker: Arc::new(RwLock::new(WatchdogSessionTracker::new())),
            cluster_aggregator: Arc::new(RwLock::new(cluster_agg)),
            disaster_recovery: DisasterRecoveryManager::new(),
            audit_query: AuditQueryEngine::new(),
        }
    }

    /// Returns the local node ID.
    #[must_use]
    pub fn local_node_id(&self) -> &str {
        &self.local_node_id
    }

    // -------------------------------------------------------------------------
    // 1. System Diagnostics Engine
    // -------------------------------------------------------------------------

    /// Evaluates current raw host telemetry and returns a comprehensive health snapshot.
    #[must_use]
    pub fn evaluate_system(
        &self,
        timestamp_ms: u64,
        inputs: &DiagnosticsRawInputs,
    ) -> SystemDiagnosticsSnapshot {
        self.system_engine.evaluate(timestamp_ms, inputs)
    }

    // -------------------------------------------------------------------------
    // 2. Self-Healing Watchdog Daemon
    // -------------------------------------------------------------------------

    /// Records or refreshes a heartbeat for an active transcode session.
    pub fn record_transcode_heartbeat(
        &self,
        session_id: &str,
        timestamp_ms: u64,
        scratch_bytes: u64,
    ) {
        if let Ok(mut tracker) = self.session_tracker.write() {
            tracker.record_heartbeat(session_id, timestamp_ms, scratch_bytes);
        }
    }

    /// Removes a completed transcode session from watchdog tracking.
    pub fn remove_transcode_session(&self, session_id: &str) {
        if let Ok(mut tracker) = self.session_tracker.write() {
            tracker.remove_session(session_id);
        }
    }

    /// Executes an autonomous watchdog maintenance sweep.
    #[must_use]
    pub fn run_watchdog_sweep(
        &self,
        sweep_id: String,
        current_time_ms: u64,
        staging_files: &[StagingFileMetadata],
    ) -> WatchdogReport {
        let active_transcodes = if let Ok(tracker) = self.session_tracker.read() {
            tracker.active_sessions()
        } else {
            Vec::new()
        };

        let report =
            self.watchdog
                .run_sweep(sweep_id, current_time_ms, &active_transcodes, staging_files);

        // Prune reaped transcode sessions from tracker
        if let Ok(mut tracker) = self.session_tracker.write() {
            for intervention in &report.interventions {
                if let super::watchdog::WatchdogInterventionType::ReapedStalledTranscode {
                    ref session_id,
                    ..
                } = intervention.action
                {
                    tracker.remove_session(session_id);
                }
            }
        }

        report
    }

    // -------------------------------------------------------------------------
    // 3. Multi-Node Cluster Health Aggregator
    // -------------------------------------------------------------------------

    /// Registers or updates an enrolled cluster node descriptor.
    pub fn register_cluster_node(&self, node: ClusterNodeDescriptor) {
        if let Ok(mut cluster) = self.cluster_aggregator.write() {
            cluster.register_or_update_node(node);
        }
    }

    /// Records or updates an active network link between two nodes.
    pub fn record_cluster_link(&self, link: ClusterLink) {
        if let Ok(mut cluster) = self.cluster_aggregator.write() {
            cluster.record_link(link);
        }
    }

    /// Evaluates distributed cluster health and constructs the topology map.
    #[must_use]
    pub fn cluster_topology(&self, current_time_ms: u64) -> ClusterTopologyMap {
        if let Ok(cluster) = self.cluster_aggregator.read() {
            cluster.evaluate_cluster_health(current_time_ms)
        } else {
            ClusterTopologyMap {
                generated_at_ms: current_time_ms,
                local_node_id: self.local_node_id.clone(),
                nodes: Vec::new(),
                links: Vec::new(),
                mesh_density_score: 0.0,
                partition_groups: Vec::new(),
                average_latency_ms: 0.0,
                health_summary: "Lock poisoned: unable to read cluster aggregator".to_string(),
            }
        }
    }

    // -------------------------------------------------------------------------
    // 4. Automated Point-in-Time Disaster Recovery
    // -------------------------------------------------------------------------

    /// Packs system artifacts into an immutable disaster recovery `.umh-bundle`.
    ///
    /// # Errors
    /// Returns `UMHError::System` on serialization failure.
    pub fn create_backup(
        &self,
        bundle_id: &str,
        primary_hub_id: &str,
        software_version: &str,
        artifacts: &[(&str, &[u8])],
        created_at_utc_ms: u64,
    ) -> Result<Vec<u8>, UMHError> {
        self.disaster_recovery.create_bundle(
            bundle_id,
            primary_hub_id,
            software_version,
            artifacts,
            created_at_utc_ms,
        )
    }

    /// Verifies an immutable disaster recovery `.umh-bundle`.
    ///
    /// # Errors
    /// Returns `UMHError::System` if verification encounters a severe error.
    pub fn verify_backup(&self, bundle_bytes: &[u8]) -> Result<RestoreValidationReport, UMHError> {
        self.disaster_recovery.verify_bundle(bundle_bytes)
    }

    // -------------------------------------------------------------------------
    // 5. Cryptographic Audit Log Query & Compliance Export
    // -------------------------------------------------------------------------

    /// Queries audit records with filtering and pagination.
    #[must_use]
    pub fn query_audit(
        &self,
        records: &[DiagnosticAuditRecord],
        filter: &AuditLogQueryFilter,
    ) -> AuditQueryResult {
        self.audit_query.filter_records(records, filter)
    }

    /// Summarizes an audit log slice.
    #[must_use]
    pub fn summarize_audit(&self, records: &[DiagnosticAuditRecord]) -> AuditSummary {
        self.audit_query.summarize(records)
    }

    /// Verifies cryptographic hash-chain continuity from genesis to head.
    #[must_use]
    pub fn verify_audit_chain(
        &self,
        records: &[DiagnosticAuditRecord],
        genesis_hash_hex: &str,
    ) -> AuditVerificationReport {
        self.audit_query
            .verify_chain_integrity(records, genesis_hash_hex)
    }

    /// Exports audit records in RFC 4180 CSV format.
    #[must_use]
    pub fn export_audit_csv(&self, records: &[DiagnosticAuditRecord]) -> String {
        self.audit_query.export_csv(records)
    }

    /// Exports audit records in JSON format.
    ///
    /// # Errors
    /// Returns `UMHError::System` on serialization failure.
    pub fn export_audit_json(&self, records: &[DiagnosticAuditRecord]) -> Result<String, UMHError> {
        self.audit_query.export_json(records)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_diagnostics_coordinator_lifecycle() {
        let coordinator = DiagnosticsCoordinator::new("hub_local_1".to_string());
        let now_ms = 1700000000000;

        // 1. Evaluate system health
        let inputs = DiagnosticsRawInputs::default();
        let snapshot = coordinator.evaluate_system(now_ms, &inputs);
        assert!(snapshot.overall_status.is_healthy());

        // 2. Track heartbeat and run sweep
        coordinator.record_transcode_heartbeat("sess_active", now_ms - 2000, 1024);
        let sweep_report = coordinator.run_watchdog_sweep("sw_1".to_string(), now_ms, &[]);
        assert_eq!(
            sweep_report.status,
            crate::diagnostics::WatchdogStatus::Nominal
        );

        // 3. Cluster topology
        let topology = coordinator.cluster_topology(now_ms);
        assert_eq!(topology.local_node_id, "hub_local_1");

        // 4. Disaster recovery
        let bundle = coordinator
            .create_backup(
                "b_01",
                "hub_local_1",
                "0.1.0",
                &[("test.txt", b"hello")],
                now_ms,
            )
            .expect("backup creation should succeed");
        let val_report = coordinator
            .verify_backup(&bundle)
            .expect("verify should pass");
        assert!(val_report.is_valid);
    }
}
