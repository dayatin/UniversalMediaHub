//! Telemetry and Observability Primitives for Universal Media Hub.
//!
//! Governed by: FR-ADM-001, NFR-RES-001, NFR-RES-002, ADR-001, UMH-ARCH-BASELINE-V1.0
//!
//! Models real-time metrics pushed across WebSocket telemetry channels without memory leaks.

use serde::{Deserialize, Serialize};

/// Comprehensive host telemetry snapshot broadcasted to the web administrative console.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostTelemetrySnapshot {
    /// Timestamp of snapshot generation in milliseconds since UNIX epoch.
    pub timestamp_ms: u64,
    /// Operating system and hardware resource metrics.
    pub host: HostSystemMetrics,
    /// Host process RSS and Tokio runtime metrics.
    pub process: ProcessMemoryMetrics,
    /// Real-time streaming supervisor metrics.
    pub streaming: StreamingSupervisorMetrics,
    /// Network bandwidth and active socket metrics.
    pub network: NetworkMetrics,
}

/// Host-level hardware metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct HostSystemMetrics {
    /// Total CPU utilization percentage (0.0 to 100.0).
    pub cpu_total_pct: f32,
    /// Per-core CPU utilization percentage.
    pub cpu_cores_pct: Vec<f32>,
    /// Host physical RAM used in bytes.
    pub host_ram_used_bytes: u64,
    /// Host physical RAM total in bytes.
    pub host_ram_total_bytes: u64,
    /// Host storage disk read throughput in bytes per second.
    pub disk_read_bytes_per_sec: u64,
    /// Host storage disk write throughput in bytes per second.
    pub disk_write_bytes_per_sec: u64,
}

/// Host process RSS and runtime resource bounds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ProcessMemoryMetrics {
    /// Resident Set Size (RSS) memory in bytes (Verified <= 80 MB idle / <= 250 MB active).
    pub host_rss_bytes: u64,
    /// Virtual memory size in bytes.
    pub host_virtual_bytes: u64,
    /// Active Tokio tasks count.
    pub active_tokio_tasks: usize,
    /// Active SQLite connection pool count.
    pub active_db_connections: u32,
    /// Process uptime in seconds.
    pub uptime_seconds: u64,
}

/// Streaming and transcoding supervisor status.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StreamingSupervisorMetrics {
    /// Total active streaming sessions.
    pub active_sessions_count: usize,
    /// Active child transcode processes (FFmpeg).
    pub active_transcodes_count: usize,
    /// Current transcode scratch directory usage in bytes (capped at <= 4 GB).
    pub scratch_disk_used_bytes: u64,
    /// Scratch directory quota ceiling in bytes.
    pub scratch_disk_quota_bytes: u64,
    /// Hardware GPU encoder utilization percentage (None if CPU fallback).
    pub gpu_encoder_utilization_pct: Option<f32>,
}

/// Inbound and outbound network bandwidth metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NetworkMetrics {
    /// Inbound bytes received per second across all network tiers.
    pub bytes_in_per_sec: u64,
    /// Outbound bytes transmitted per second across all network tiers.
    pub bytes_out_per_sec: u64,
    /// Total active client TCP/WebSocket connections.
    pub active_connections_count: usize,
    /// Connected storage host nodes count.
    pub active_storage_nodes_count: usize,
    /// Blind relay connection status.
    pub relay_connected: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_telemetry_snapshot_serialization() {
        let snapshot = HostTelemetrySnapshot {
            timestamp_ms: 1700000000000,
            host: HostSystemMetrics {
                cpu_total_pct: 12.5,
                cpu_cores_pct: vec![10.0, 15.0],
                host_ram_used_bytes: 4_000_000_000,
                host_ram_total_bytes: 16_000_000_000,
                disk_read_bytes_per_sec: 1_048_576,
                disk_write_bytes_per_sec: 524_288,
            },
            process: ProcessMemoryMetrics {
                host_rss_bytes: 45_000_000, // 45 MB RSS (within 80 MB idle bound)
                host_virtual_bytes: 120_000_000,
                active_tokio_tasks: 24,
                active_db_connections: 4,
                uptime_seconds: 3600,
            },
            streaming: StreamingSupervisorMetrics {
                active_sessions_count: 2,
                active_transcodes_count: 1,
                scratch_disk_used_bytes: 671_088_640, // 640 MB
                scratch_disk_quota_bytes: 4_294_967_296, // 4.0 GB
                gpu_encoder_utilization_pct: Some(42.0),
            },
            network: NetworkMetrics {
                bytes_in_per_sec: 2_000_000,
                bytes_out_per_sec: 15_000_000,
                active_connections_count: 3,
                active_storage_nodes_count: 2,
                relay_connected: true,
            },
        };

        let json =
            serde_json::to_string(&snapshot).expect("Telemetry snapshot must serialize cleanly");
        assert!(json.contains("\"host_rss_bytes\":45000000"));
        assert!(json.contains("\"relay_connected\":true"));

        let deserialized: HostTelemetrySnapshot =
            serde_json::from_str(&json).expect("Telemetry snapshot must deserialize cleanly");
        assert_eq!(snapshot, deserialized);
    }
}
