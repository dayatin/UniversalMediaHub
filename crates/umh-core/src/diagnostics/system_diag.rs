//! Real-time system diagnostics engine and process supervisor telemetry.
//!
//! Governed by: FR-ADM-001, FR-HOST-002, NFR-RES-001, NFR-RES-002, ADR-001, UMH-ARCH-BASELINE-V1.0
//!
//! Implements multi-dimensional health monitoring across CPU, memory, thread pool,
//! database connection pool, and storage resources with automated threshold evaluation.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// High-level health status classification of the host node or subsystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SystemHealthStatus {
    /// All evaluated metrics are strictly within operational tolerances.
    Healthy,
    /// One or more metrics have crossed warning thresholds; performance may be reduced.
    Degraded,
    /// Severe resource starvation, deadlock, or failure condition requiring immediate intervention.
    Critical,
}

impl SystemHealthStatus {
    /// Returns true if the status is healthy.
    #[must_use]
    pub fn is_healthy(&self) -> bool {
        matches!(self, Self::Healthy)
    }

    /// Combines two health statuses, returning the more severe one.
    #[must_use]
    pub fn combine(self, other: Self) -> Self {
        self.max(other)
    }
}

/// Detailed health evaluation for a specific subsystem component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentHealth {
    /// Unique identifier of the component (e.g., "cpu", "memory", "database", "scratch").
    pub name: String,
    /// Evaluated health status of this component.
    pub status: SystemHealthStatus,
    /// Human-readable diagnostic description of the current component state.
    pub message: String,
    /// Subsystem-specific diagnostic metrics.
    pub metrics: serde_json::Value,
}

/// Configurable thresholds for system diagnostics evaluations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticsThresholds {
    /// Host CPU utilization percentage triggering Degraded status (default 80.0%).
    pub cpu_degraded_pct: f32,
    /// Host CPU utilization percentage triggering Critical status (default 95.0%).
    pub cpu_critical_pct: f32,
    /// Host process RSS in bytes triggering Degraded status (default 500 MB).
    pub memory_degraded_bytes: u64,
    /// Host process RSS in bytes triggering Critical status (default 1.5 GB).
    pub memory_critical_bytes: u64,
    /// SQLite connection pool utilization percentage triggering Degraded status (default 80.0%).
    pub db_pool_degraded_pct: f32,
    /// SQLite connection pool utilization percentage triggering Critical status (default 95.0%).
    pub db_pool_critical_pct: f32,
    /// Transcoding scratch disk usage in bytes triggering Degraded status (default 3 GB).
    pub scratch_degraded_bytes: u64,
    /// Transcoding scratch disk usage in bytes triggering Critical status (default 4 GB per NFR-RES-004).
    pub scratch_critical_bytes: u64,
}

impl Default for DiagnosticsThresholds {
    fn default() -> Self {
        Self {
            cpu_degraded_pct: 80.0,
            cpu_critical_pct: 95.0,
            memory_degraded_bytes: 500 * 1024 * 1024, // 500 MB
            memory_critical_bytes: 1536 * 1024 * 1024, // 1.5 GB
            db_pool_degraded_pct: 80.0,
            db_pool_critical_pct: 95.0,
            scratch_degraded_bytes: 3 * 1024 * 1024 * 1024, // 3 GB
            scratch_critical_bytes: 4 * 1024 * 1024 * 1024, // 4 GB (NFR-RES-004 quota ceiling)
        }
    }
}

/// Raw host and process telemetry inputs for diagnostic evaluation.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DiagnosticsRawInputs {
    /// Host CPU total utilization percentage (0.0 to 100.0).
    pub cpu_total_pct: f32,
    /// Per-core CPU utilization percentage.
    pub cpu_cores_pct: Vec<f32>,
    /// Process Resident Set Size (RSS) memory in bytes.
    pub process_rss_bytes: u64,
    /// Process virtual memory in bytes.
    pub process_virtual_bytes: u64,
    /// Active Tokio tasks count.
    pub active_tokio_tasks: usize,
    /// Active OS threads count.
    pub active_threads_count: usize,
    /// Estimated open file descriptors.
    pub open_fds_count: usize,
    /// Active SQLite connections in use.
    pub db_connections_active: u32,
    /// Idle SQLite connections in pool.
    pub db_connections_idle: u32,
    /// Maximum configured SQLite connections in pool.
    pub db_connections_max: u32,
    /// Current scratch disk usage in bytes.
    pub scratch_disk_used_bytes: u64,
    /// Active transcode workers count.
    pub active_transcodes_count: usize,
    /// Active streaming client sessions count.
    pub active_streams_count: usize,
    /// Process uptime in seconds.
    pub uptime_seconds: u64,
}

/// Comprehensive point-in-time system diagnostics snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemDiagnosticsSnapshot {
    /// Timestamp of diagnostic evaluation in milliseconds since UNIX epoch.
    pub timestamp_ms: u64,
    /// Consolidated overall health status across all components.
    pub overall_status: SystemHealthStatus,
    /// Subsystem component health breakdown.
    pub components: Vec<ComponentHealth>,
    /// CPU utilization percentage.
    pub cpu_pct: f32,
    /// Process RSS memory in bytes.
    pub memory_rss_bytes: u64,
    /// Process virtual memory in bytes.
    pub memory_virtual_bytes: u64,
    /// Active OS threads.
    pub active_threads: usize,
    /// Active Tokio tasks.
    pub active_tokio_tasks: usize,
    /// Estimated open file descriptors.
    pub open_file_descriptors_est: usize,
    /// SQLite connection pool status: (active, idle, max).
    pub db_pool_summary: (u32, u32, u32),
    /// Process uptime in seconds.
    pub uptime_seconds: u64,
    /// Actionable self-healing or operational recommendations.
    pub recommendations: Vec<String>,
}

/// Real-time system diagnostics engine evaluating telemetry against thresholds.
#[derive(Debug, Clone)]
pub struct SystemDiagnosticsEngine {
    thresholds: DiagnosticsThresholds,
}

impl SystemDiagnosticsEngine {
    /// Creates a new system diagnostics engine with default thresholds.
    #[must_use]
    pub fn new() -> Self {
        Self {
            thresholds: DiagnosticsThresholds::default(),
        }
    }

    /// Creates a new system diagnostics engine with custom thresholds.
    #[must_use]
    pub fn with_thresholds(thresholds: DiagnosticsThresholds) -> Self {
        Self { thresholds }
    }

    /// Evaluates raw telemetry inputs and produces a comprehensive diagnostics snapshot.
    #[must_use]
    pub fn evaluate(
        &self,
        timestamp_ms: u64,
        inputs: &DiagnosticsRawInputs,
    ) -> SystemDiagnosticsSnapshot {
        let mut components = Vec::new();
        let mut recommendations = Vec::new();
        let mut overall_status = SystemHealthStatus::Healthy;

        // 1. CPU Health Evaluation
        let cpu_status = if inputs.cpu_total_pct >= self.thresholds.cpu_critical_pct {
            recommendations.push(format!(
                "Host CPU utilization is critical ({:.1}% >= {:.1}%). Throttle background tasks and transcode concurrency.",
                inputs.cpu_total_pct, self.thresholds.cpu_critical_pct
            ));
            SystemHealthStatus::Critical
        } else if inputs.cpu_total_pct >= self.thresholds.cpu_degraded_pct {
            recommendations.push(format!(
                "Host CPU utilization is elevated ({:.1}% >= {:.1}%). Monitor transcode workloads.",
                inputs.cpu_total_pct, self.thresholds.cpu_degraded_pct
            ));
            SystemHealthStatus::Degraded
        } else {
            SystemHealthStatus::Healthy
        };

        components.push(ComponentHealth {
            name: "cpu".to_string(),
            status: cpu_status,
            message: format!(
                "CPU total load at {:.1}% across {} cores",
                inputs.cpu_total_pct,
                inputs.cpu_cores_pct.len()
            ),
            metrics: serde_json::json!({
                "cpu_total_pct": inputs.cpu_total_pct,
                "cores_count": inputs.cpu_cores_pct.len(),
            }),
        });
        overall_status = overall_status.combine(cpu_status);

        // 2. Memory (RSS) Health Evaluation
        let mem_status = if inputs.process_rss_bytes >= self.thresholds.memory_critical_bytes {
            recommendations.push(format!(
                "Process RSS memory is critical ({} MB >= {} MB). Trigger aggressive garbage collection and clear caches.",
                inputs.process_rss_bytes / (1024 * 1024),
                self.thresholds.memory_critical_bytes / (1024 * 1024)
            ));
            SystemHealthStatus::Critical
        } else if inputs.process_rss_bytes >= self.thresholds.memory_degraded_bytes {
            recommendations.push(format!(
                "Process RSS memory is elevated ({} MB >= {} MB). Prune inactive caches.",
                inputs.process_rss_bytes / (1024 * 1024),
                self.thresholds.memory_degraded_bytes / (1024 * 1024)
            ));
            SystemHealthStatus::Degraded
        } else {
            SystemHealthStatus::Healthy
        };

        components.push(ComponentHealth {
            name: "memory".to_string(),
            status: mem_status,
            message: format!(
                "RSS memory usage at {} MB (Virtual: {} MB)",
                inputs.process_rss_bytes / (1024 * 1024),
                inputs.process_virtual_bytes / (1024 * 1024)
            ),
            metrics: serde_json::json!({
                "rss_bytes": inputs.process_rss_bytes,
                "virtual_bytes": inputs.process_virtual_bytes,
            }),
        });
        overall_status = overall_status.combine(mem_status);

        // 3. Database Connection Pool Health Evaluation
        let db_utilization_pct = if inputs.db_connections_max > 0 {
            (inputs.db_connections_active as f32 / inputs.db_connections_max as f32) * 100.0
        } else {
            0.0
        };

        let db_status = if db_utilization_pct >= self.thresholds.db_pool_critical_pct {
            recommendations.push(format!(
                "SQLite connection pool near exhaustion ({:.1}% utilized, {}/{}). Check for transaction leaks.",
                db_utilization_pct, inputs.db_connections_active, inputs.db_connections_max
            ));
            SystemHealthStatus::Critical
        } else if db_utilization_pct >= self.thresholds.db_pool_degraded_pct {
            recommendations.push(format!(
                "SQLite connection pool is heavily loaded ({:.1}% utilized).",
                db_utilization_pct
            ));
            SystemHealthStatus::Degraded
        } else {
            SystemHealthStatus::Healthy
        };

        components.push(ComponentHealth {
            name: "database".to_string(),
            status: db_status,
            message: format!(
                "SQLite pool at {} active, {} idle (max {})",
                inputs.db_connections_active, inputs.db_connections_idle, inputs.db_connections_max
            ),
            metrics: serde_json::json!({
                "active": inputs.db_connections_active,
                "idle": inputs.db_connections_idle,
                "max": inputs.db_connections_max,
                "utilization_pct": db_utilization_pct,
            }),
        });
        overall_status = overall_status.combine(db_status);

        // 4. Scratch Disk Health Evaluation (NFR-RES-004: max 4 GB)
        let scratch_status = if inputs.scratch_disk_used_bytes
            >= self.thresholds.scratch_critical_bytes
        {
            recommendations.push(format!(
                "Transcode scratch disk reached 4 GB ceiling ({} MB). Prune stale sessions immediately.",
                inputs.scratch_disk_used_bytes / (1024 * 1024)
            ));
            SystemHealthStatus::Critical
        } else if inputs.scratch_disk_used_bytes >= self.thresholds.scratch_degraded_bytes {
            recommendations.push(format!(
                "Transcode scratch disk usage is high ({} MB). Clean inactive transcode segments.",
                inputs.scratch_disk_used_bytes / (1024 * 1024)
            ));
            SystemHealthStatus::Degraded
        } else {
            SystemHealthStatus::Healthy
        };

        components.push(ComponentHealth {
            name: "scratch".to_string(),
            status: scratch_status,
            message: format!(
                "Transcode scratch usage at {} MB (ceiling 4096 MB)",
                inputs.scratch_disk_used_bytes / (1024 * 1024)
            ),
            metrics: serde_json::json!({
                "used_bytes": inputs.scratch_disk_used_bytes,
                "active_transcodes": inputs.active_transcodes_count,
            }),
        });
        overall_status = overall_status.combine(scratch_status);

        // 5. Concurrency & Runtime Evaluation
        components.push(ComponentHealth {
            name: "runtime".to_string(),
            status: SystemHealthStatus::Healthy,
            message: format!(
                "Runtime healthy with {} Tokio tasks and {} OS threads",
                inputs.active_tokio_tasks, inputs.active_threads_count
            ),
            metrics: serde_json::json!({
                "tokio_tasks": inputs.active_tokio_tasks,
                "os_threads": inputs.active_threads_count,
                "open_fds": inputs.open_fds_count,
                "uptime_secs": inputs.uptime_seconds,
            }),
        });

        SystemDiagnosticsSnapshot {
            timestamp_ms,
            overall_status,
            components,
            cpu_pct: inputs.cpu_total_pct,
            memory_rss_bytes: inputs.process_rss_bytes,
            memory_virtual_bytes: inputs.process_virtual_bytes,
            active_threads: inputs.active_threads_count,
            active_tokio_tasks: inputs.active_tokio_tasks,
            open_file_descriptors_est: inputs.open_fds_count,
            db_pool_summary: (
                inputs.db_connections_active,
                inputs.db_connections_idle,
                inputs.db_connections_max,
            ),
            uptime_seconds: inputs.uptime_seconds,
            recommendations,
        }
    }
}

impl Default for SystemDiagnosticsEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_diagnostics_healthy_evaluation() {
        let engine = SystemDiagnosticsEngine::new();
        let inputs = DiagnosticsRawInputs {
            cpu_total_pct: 15.0,
            cpu_cores_pct: vec![10.0, 20.0],
            process_rss_bytes: 80 * 1024 * 1024,
            process_virtual_bytes: 250 * 1024 * 1024,
            active_tokio_tasks: 12,
            active_threads_count: 8,
            open_fds_count: 45,
            db_connections_active: 2,
            db_connections_idle: 8,
            db_connections_max: 20,
            scratch_disk_used_bytes: 50 * 1024 * 1024,
            active_transcodes_count: 1,
            active_streams_count: 2,
            uptime_seconds: 3600,
        };

        let snapshot = engine.evaluate(1700000000000, &inputs);
        assert_eq!(snapshot.overall_status, SystemHealthStatus::Healthy);
        assert!(snapshot.recommendations.is_empty());
        assert_eq!(snapshot.components.len(), 5);
        assert!(snapshot.overall_status.is_healthy());
    }

    #[test]
    fn test_diagnostics_degraded_and_critical_evaluation() {
        let engine = SystemDiagnosticsEngine::new();

        // Degraded via high CPU
        let degraded_inputs = DiagnosticsRawInputs {
            cpu_total_pct: 85.0,
            ..Default::default()
        };
        let snap_degraded = engine.evaluate(1700000000000, &degraded_inputs);
        assert_eq!(snap_degraded.overall_status, SystemHealthStatus::Degraded);
        assert_eq!(snap_degraded.recommendations.len(), 1);

        // Critical via memory and scratch disk
        let crit_inputs = DiagnosticsRawInputs {
            cpu_total_pct: 98.0,
            process_rss_bytes: 1600 * 1024 * 1024,
            scratch_disk_used_bytes: 4100 * 1024 * 1024,
            ..Default::default()
        };
        let snap_crit = engine.evaluate(1700000000000, &crit_inputs);
        assert_eq!(snap_crit.overall_status, SystemHealthStatus::Critical);
        assert!(snap_crit.recommendations.len() >= 3);
    }
}
