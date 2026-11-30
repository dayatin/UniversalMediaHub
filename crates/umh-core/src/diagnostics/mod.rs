//! Diagnostics, self-healing, cluster topology, disaster recovery, and audit query subsystem.
//!
//! Governed by: FR-ADM-001, FR-HOST-002, FR-HOST-003, ADR-001, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

/// Cryptographic audit log query, tamper verification, and compliance export engine.
pub mod audit_query;

/// Multi-node cluster health aggregator and topology visualizer.
pub mod cluster;

/// Central system administration coordinator uniting all diagnostic subsystems.
pub mod coordinator;

/// Automated point-in-time disaster recovery and system snapshot engine.
pub mod disaster_recovery;

/// Real-time system diagnostics engine and process supervisor telemetry.
pub mod system_diag;

/// Automated self-healing watchdog daemon.
pub mod watchdog;

pub use audit_query::{
    AuditLogQueryFilter, AuditQueryEngine, AuditQueryResult, AuditSummary, AuditVerificationReport,
    DiagnosticAuditRecord,
};
pub use cluster::{
    ClusterHealthAggregator, ClusterLink, ClusterNodeDescriptor, ClusterTopologyMap,
    ConnectionTier, NodeHealthState, NodeRole,
};
pub use coordinator::DiagnosticsCoordinator;
pub use disaster_recovery::{
    BackupArtifactEntry, BackupManifest, DisasterRecoveryManager, RestoreValidationReport,
    BACKUP_CONTAINER_MAGIC,
};
pub use system_diag::{
    ComponentHealth, DiagnosticsRawInputs, DiagnosticsThresholds, SystemDiagnosticsEngine,
    SystemDiagnosticsSnapshot, SystemHealthStatus,
};
pub use watchdog::{
    SelfHealingWatchdog, StagingFileMetadata, TranscodeHeartbeatEntry, WatchdogConfig,
    WatchdogIntervention, WatchdogInterventionType, WatchdogReport, WatchdogSessionTracker,
    WatchdogStatus,
};
