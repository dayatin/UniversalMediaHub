//! `umh-api`: HTTP REST API, WebSocket real-time streams, and web asset serving for Universal Media Hub (`FR-HOST-001`, `ADR-001`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod assets;
pub mod backup;
pub mod config;
pub mod middleware;
pub mod persistence;
pub mod router;
pub mod routes;
pub mod server;
pub mod state;
pub mod telemetry;
pub mod ws;

pub use assets::{static_asset_handler, WebAssets};

pub use backup::{
    create_encrypted_host_backup, list_backup_snapshots, prune_old_backups,
    restore_encrypted_host_backup, spawn_backup_scheduler, verify_encrypted_backup_archive,
    BackupScheduleConfig, BackupSnapshotMetadata, EncryptedBackupResult,
    RestoreFromEncryptedReport,
};
pub use config::{ApiServerConfig, NodeRole};
pub use middleware::error::{ApiError, ApiErrorDetail, ApiErrorResponse};
pub use router::build_router;
pub use routes::health::{HealthStatusResponse, LivenessResponse, ReadinessResponse};
pub use routes::metrics::{generate_prometheus_metrics, PROMETHEUS_CONTENT_TYPE};
pub use routes::system::{PingResponse, SystemCapabilities, SystemInfoResponse};
pub use server::{default_shutdown_signal, ApiServer};
pub use state::AppState;
pub use telemetry::{
    read_process_resource_metrics, send_otlp_http_batch, spawn_otlp_exporter, TelemetryCounters,
};
pub use ws::WsHub;
