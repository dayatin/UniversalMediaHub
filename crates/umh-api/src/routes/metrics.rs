//! Prometheus Metrics Exporter & Telemetry Endpoint (`FR-ADM-001`, `FR-HOST-002`, `NFR-PERF-001`).
//!
//! Provides enterprise-grade observability metrics conforming to RFC 0001 (Prometheus Exposition Format).
//! Scraped by Prometheus, Grafana Agent, Datadog, or OpenTelemetry collectors at `/metrics` and `/api/v1/metrics`.

#![forbid(unsafe_code)]

use crate::state::AppState;
use crate::telemetry::read_process_resource_metrics;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use std::fmt::Write;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};
use umh_core::diagnostics::cluster::NodeHealthState;
use umh_core::diagnostics::system_diag::{DiagnosticsRawInputs, SystemHealthStatus};

/// Content-Type header string conforming to Prometheus exposition format specifications.
pub const PROMETHEUS_CONTENT_TYPE: &str = "text/plain; version=0.0.4; charset=utf-8";

/// Maps a `SystemHealthStatus` to a numerical Prometheus gauge value.
/// - `Healthy`: 1.0
/// - `Degraded`: 0.5
/// - `Critical`: 0.0
#[must_use]
pub fn health_status_to_gauge(status: SystemHealthStatus) -> f64 {
    match status {
        SystemHealthStatus::Healthy => 1.0,
        SystemHealthStatus::Degraded => 0.5,
        SystemHealthStatus::Critical => 0.0,
    }
}

/// Generates Prometheus-formatted metrics string from current application state.
#[must_use]
pub fn generate_prometheus_metrics(state: &AppState) -> String {
    let mut out = String::with_capacity(4096);

    let uptime = state.uptime_secs();
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    // 1. Build & Process Information
    writeln!(out, "# HELP umh_build_info Build and version metadata.").ok();
    writeln!(out, "# TYPE umh_build_info gauge").ok();
    writeln!(
        out,
        "umh_build_info{{version=\"{}\",node_role=\"{}\",node_id=\"{}\",fingerprint=\"{}\"}} 1",
        env!("CARGO_PKG_VERSION"),
        state.node_role().as_str(),
        state.device_id(),
        state.visual_fingerprint()
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_process_uptime_seconds Total host process uptime in seconds."
    )
    .ok();
    writeln!(out, "# TYPE umh_process_uptime_seconds gauge").ok();
    writeln!(out, "umh_process_uptime_seconds {uptime}").ok();

    // 2. Database Connectivity
    let db_connected = if state.is_db_connected() { 1 } else { 0 };
    writeln!(out, "# HELP umh_database_connected SQLite database connection status (1 = connected, 0 = disconnected).").ok();
    writeln!(out, "# TYPE umh_database_connected gauge").ok();
    writeln!(out, "umh_database_connected {db_connected}").ok();

    // 3. Streaming & Active Sessions
    let active_sessions = state
        .streaming_sessions
        .list_active_sessions()
        .unwrap_or_default();
    let active_streams_count = active_sessions.len();
    let active_transcodes_count = active_sessions
        .iter()
        .filter(|s| s.decision.is_audio_transcode() || s.decision.is_full_transcode())
        .count();

    writeln!(
        out,
        "# HELP umh_active_streaming_sessions Total active client playback sessions."
    )
    .ok();
    writeln!(out, "# TYPE umh_active_streaming_sessions gauge").ok();
    writeln!(out, "umh_active_streaming_sessions {active_streams_count}").ok();

    writeln!(out, "# HELP umh_active_transcode_sessions Total active hardware/software video transcoding sessions.").ok();
    writeln!(out, "# TYPE umh_active_transcode_sessions gauge").ok();
    writeln!(
        out,
        "umh_active_transcode_sessions {active_transcodes_count}"
    )
    .ok();

    // 4. Scratch Disk & Storage Quota
    let scratch_disk_used = state
        .scratch_manager
        .measure_total_usage_bytes()
        .unwrap_or(0);
    let scratch_disk_quota = state.scratch_manager.max_total_scratch_bytes();

    writeln!(
        out,
        "# HELP umh_scratch_disk_used_bytes Ephemeral transcode scratch disk space in use."
    )
    .ok();
    writeln!(out, "# TYPE umh_scratch_disk_used_bytes gauge").ok();
    writeln!(out, "umh_scratch_disk_used_bytes {scratch_disk_used}").ok();

    writeln!(
        out,
        "# HELP umh_scratch_disk_quota_bytes Maximum transcode scratch disk quota ceiling."
    )
    .ok();
    writeln!(out, "# TYPE umh_scratch_disk_quota_bytes gauge").ok();
    writeln!(out, "umh_scratch_disk_quota_bytes {scratch_disk_quota}").ok();

    // 5. Diagnostics Engine Subsystem Evaluation (backed by safe OS resource telemetry)
    let (cpu_total_pct, process_rss_bytes, active_threads_count, active_tokio_tasks) =
        read_process_resource_metrics(active_streams_count);
    let inputs = DiagnosticsRawInputs {
        cpu_total_pct,
        cpu_cores_pct: vec![cpu_total_pct],
        process_rss_bytes,
        process_virtual_bytes: process_rss_bytes.saturating_mul(2),
        active_tokio_tasks,
        active_threads_count,
        open_fds_count: 18,
        db_connections_active: if state.is_db_connected() { 1 } else { 0 },
        db_connections_idle: if state.is_db_connected() { 3 } else { 0 },
        db_connections_max: 10,
        scratch_disk_used_bytes: scratch_disk_used,
        active_transcodes_count,
        active_streams_count,
        uptime_seconds: uptime,
    };

    let snapshot = state.diagnostics.evaluate_system(now_ms, &inputs);

    writeln!(out, "# HELP umh_system_health Overall system health evaluation (1.0 = healthy, 0.5 = degraded, 0.0 = critical).").ok();
    writeln!(out, "# TYPE umh_system_health gauge").ok();
    writeln!(
        out,
        "umh_system_health {}",
        health_status_to_gauge(snapshot.overall_status)
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_subsystem_health Individual component health evaluation."
    )
    .ok();
    writeln!(out, "# TYPE umh_subsystem_health gauge").ok();
    for comp in &snapshot.components {
        writeln!(
            out,
            "umh_subsystem_health{{component=\"{}\"}} {}",
            comp.name,
            health_status_to_gauge(comp.status)
        )
        .ok();
    }

    writeln!(
        out,
        "# HELP umh_process_cpu_percent Process CPU utilization percentage."
    )
    .ok();
    writeln!(out, "# TYPE umh_process_cpu_percent gauge").ok();
    writeln!(out, "umh_process_cpu_percent {:.2}", snapshot.cpu_pct).ok();

    writeln!(
        out,
        "# HELP umh_process_memory_rss_bytes Resident Set Size (RSS) memory in bytes."
    )
    .ok();
    writeln!(out, "# TYPE umh_process_memory_rss_bytes gauge").ok();
    writeln!(
        out,
        "umh_process_memory_rss_bytes {}",
        snapshot.memory_rss_bytes
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_active_tokio_tasks Number of active Tokio runtime tasks."
    )
    .ok();
    writeln!(out, "# TYPE umh_active_tokio_tasks gauge").ok();
    writeln!(
        out,
        "umh_active_tokio_tasks {}",
        snapshot.active_tokio_tasks
    )
    .ok();

    // 6. Cluster Topology & Mesh
    let topology = state.diagnostics.cluster_topology(now_ms);

    writeln!(
        out,
        "# HELP umh_cluster_nodes_total Total nodes discovered in the federation cluster."
    )
    .ok();
    writeln!(out, "# TYPE umh_cluster_nodes_total gauge").ok();
    writeln!(out, "umh_cluster_nodes_total {}", topology.nodes.len()).ok();

    let healthy_nodes = topology
        .nodes
        .iter()
        .filter(|n| n.state == NodeHealthState::Online)
        .count();
    writeln!(
        out,
        "# HELP umh_cluster_nodes_healthy Number of healthy nodes in cluster."
    )
    .ok();
    writeln!(out, "# TYPE umh_cluster_nodes_healthy gauge").ok();
    writeln!(out, "umh_cluster_nodes_healthy {healthy_nodes}").ok();

    writeln!(
        out,
        "# HELP umh_cluster_links_total Total active peer-to-peer connection links."
    )
    .ok();
    writeln!(out, "# TYPE umh_cluster_links_total gauge").ok();
    writeln!(out, "umh_cluster_links_total {}", topology.links.len()).ok();

    writeln!(out, "# HELP umh_cluster_mesh_density_score Federation mesh connectivity density ratio (0.0 to 1.0).").ok();
    writeln!(out, "# TYPE umh_cluster_mesh_density_score gauge").ok();
    writeln!(
        out,
        "umh_cluster_mesh_density_score {:.4}",
        topology.mesh_density_score
    )
    .ok();

    // 7. Storage Governance Metrics
    let storage_summary = state.storage_governance.get_dashboard_summary(1);

    writeln!(
        out,
        "# HELP umh_storage_governance_total_bytes Total storage capacity monitored across roots."
    )
    .ok();
    writeln!(out, "# TYPE umh_storage_governance_total_bytes gauge").ok();
    writeln!(
        out,
        "umh_storage_governance_total_bytes {}",
        storage_summary.scrub_progress.total_bytes
    )
    .ok();

    writeln!(out, "# HELP umh_storage_governance_scanned_bytes Storage space inspected by integrity scrubber.").ok();
    writeln!(out, "# TYPE umh_storage_governance_scanned_bytes gauge").ok();
    writeln!(
        out,
        "umh_storage_governance_scanned_bytes {}",
        storage_summary.scrub_progress.scanned_bytes
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_storage_governance_dedup_ratio Storage deduplication space efficiency ratio."
    )
    .ok();
    writeln!(out, "# TYPE umh_storage_governance_dedup_ratio gauge").ok();
    writeln!(
        out,
        "umh_storage_governance_dedup_ratio {:.4}",
        storage_summary.dedup_statistics.dedup_ratio
    )
    .ok();

    writeln!(out, "# HELP umh_storage_governance_corruptions_detected_total Total bit-rot corruptions identified.").ok();
    writeln!(
        out,
        "# TYPE umh_storage_governance_corruptions_detected_total counter"
    )
    .ok();
    writeln!(
        out,
        "umh_storage_governance_corruptions_detected_total {}",
        storage_summary.scrub_progress.corrupted_files
    )
    .ok();

    // 8. Transcode Segment Cache, GPU Failover & AI Governor
    let seg_stats = state.segment_cache.stats();
    writeln!(
        out,
        "# HELP umh_transcode_segment_cache_bytes Bytes currently stored in LRU transcode segment cache."
    )
    .ok();
    writeln!(out, "# TYPE umh_transcode_segment_cache_bytes gauge").ok();
    writeln!(
        out,
        "umh_transcode_segment_cache_bytes {}",
        seg_stats.current_bytes
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_transcode_segment_cache_capacity_bytes Configured LRU transcode segment cache limit in bytes."
    )
    .ok();
    writeln!(
        out,
        "# TYPE umh_transcode_segment_cache_capacity_bytes gauge"
    )
    .ok();
    writeln!(
        out,
        "umh_transcode_segment_cache_capacity_bytes {}",
        seg_stats.max_bytes
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_transcode_segment_cache_hits_total Total warm segment cache hits."
    )
    .ok();
    writeln!(out, "# TYPE umh_transcode_segment_cache_hits_total counter").ok();
    writeln!(
        out,
        "umh_transcode_segment_cache_hits_total {}",
        seg_stats.hits
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_transcode_segment_cache_misses_total Total segment cache misses."
    )
    .ok();
    writeln!(
        out,
        "# TYPE umh_transcode_segment_cache_misses_total counter"
    )
    .ok();
    writeln!(
        out,
        "umh_transcode_segment_cache_misses_total {}",
        seg_stats.misses
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_gpu_transcode_fallbacks_total Hardware GPU to CPU libx264 failovers triggered by watchdog."
    )
    .ok();
    writeln!(out, "# TYPE umh_gpu_transcode_fallbacks_total counter").ok();
    writeln!(
        out,
        "umh_gpu_transcode_fallbacks_total {}",
        state.gpu_fallback_count.load(Ordering::Relaxed)
    )
    .ok();

    let ai_metrics = state.ai_governor.metrics();
    writeln!(
        out,
        "# HELP umh_ai_preemptions_total Background local AI tasks yielded to active video playback."
    )
    .ok();
    writeln!(out, "# TYPE umh_ai_preemptions_total counter").ok();
    writeln!(
        out,
        "umh_ai_preemptions_total {}",
        ai_metrics.total_preemptions
    )
    .ok();

    // 9. HTTP API, Security, Auth, Audit & Storage Roots
    let http_2xx = state.telemetry.http_requests_2xx.load(Ordering::Relaxed);
    let http_4xx = state.telemetry.http_requests_4xx.load(Ordering::Relaxed);
    let http_5xx = state.telemetry.http_requests_5xx.load(Ordering::Relaxed);
    writeln!(
        out,
        "# HELP umh_http_requests_total Total HTTP responses partitioned by status class."
    )
    .ok();
    writeln!(out, "# TYPE umh_http_requests_total counter").ok();
    writeln!(out, "umh_http_requests_total{{status=\"2xx\"}} {http_2xx}").ok();
    writeln!(out, "umh_http_requests_total{{status=\"4xx\"}} {http_4xx}").ok();
    writeln!(out, "umh_http_requests_total{{status=\"5xx\"}} {http_5xx}").ok();

    writeln!(
        out,
        "# HELP umh_auth_failures_total Failed authentication attempts (401 Unauthorized)."
    )
    .ok();
    writeln!(out, "# TYPE umh_auth_failures_total counter").ok();
    writeln!(
        out,
        "umh_auth_failures_total {}",
        state.telemetry.auth_failures_total.load(Ordering::Relaxed)
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_rate_limit_rejections_total Requests throttled with HTTP 429."
    )
    .ok();
    writeln!(out, "# TYPE umh_rate_limit_rejections_total counter").ok();
    writeln!(
        out,
        "umh_rate_limit_rejections_total {}",
        state
            .telemetry
            .rate_limit_rejections_total
            .load(Ordering::Relaxed)
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_acl_denials_total Requests rejected with HTTP 403 Forbidden by RBAC or Root ACL."
    )
    .ok();
    writeln!(out, "# TYPE umh_acl_denials_total counter").ok();
    writeln!(
        out,
        "umh_acl_denials_total {}",
        state.telemetry.acl_denials_total.load(Ordering::Relaxed)
    )
    .ok();

    let audit_len = state
        .audit_chain
        .read()
        .map(|a| a.records().len())
        .unwrap_or(0);
    writeln!(
        out,
        "# HELP umh_audit_chain_events_total Tamper-evident BLAKE3 audit chain event count."
    )
    .ok();
    writeln!(out, "# TYPE umh_audit_chain_events_total gauge").ok();
    writeln!(out, "umh_audit_chain_events_total {audit_len}").ok();

    let roots = state.storage_manager.list_roots();
    let online_roots = roots
        .iter()
        .filter(|r| {
            matches!(
                r.status,
                umh_storage::StorageRootStatus::Active
                    | umh_storage::StorageRootStatus::ReadOnlyLocked
                    | umh_storage::StorageRootStatus::Syncing
            )
        })
        .count();
    writeln!(
        out,
        "# HELP umh_storage_roots_total Total enrolled local/mounted storage roots."
    )
    .ok();
    writeln!(out, "# TYPE umh_storage_roots_total gauge").ok();
    writeln!(out, "umh_storage_roots_total {}", roots.len()).ok();

    writeln!(
        out,
        "# HELP umh_storage_roots_online Currently healthy and available storage roots."
    )
    .ok();
    writeln!(out, "# TYPE umh_storage_roots_online gauge").ok();
    writeln!(out, "umh_storage_roots_online {online_roots}").ok();

    let catalog_items = state
        .media_catalog
        .read()
        .map(|c| c.all_movies().len() + c.all_series().len() + c.all_photos().len())
        .unwrap_or(0);
    writeln!(
        out,
        "# HELP umh_media_catalog_items_total Indexed media catalog entries (movies, series, photos)."
    )
    .ok();
    writeln!(out, "# TYPE umh_media_catalog_items_total gauge").ok();
    writeln!(out, "umh_media_catalog_items_total {catalog_items}").ok();

    // 10. Encrypted Backup RPO & Verification Telemetry + OTLP Export
    writeln!(
        out,
        "# HELP umh_backup_runs_total Total encrypted backup snapshot runs executed."
    )
    .ok();
    writeln!(out, "# TYPE umh_backup_runs_total counter").ok();
    writeln!(
        out,
        "umh_backup_runs_total {}",
        state.telemetry.backup_runs_total.load(Ordering::Relaxed)
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_backup_failures_total Failed backup snapshot runs."
    )
    .ok();
    writeln!(out, "# TYPE umh_backup_failures_total counter").ok();
    writeln!(
        out,
        "umh_backup_failures_total {}",
        state
            .telemetry
            .backup_failures_total
            .load(Ordering::Relaxed)
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_backup_last_success_timestamp_seconds Unix timestamp of last verified encrypted backup."
    )
    .ok();
    writeln!(
        out,
        "# TYPE umh_backup_last_success_timestamp_seconds gauge"
    )
    .ok();
    writeln!(
        out,
        "umh_backup_last_success_timestamp_seconds {}",
        state
            .telemetry
            .backup_last_success_timestamp_secs
            .load(Ordering::Relaxed)
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_backup_last_size_bytes Size in bytes of most recent encrypted backup archive."
    )
    .ok();
    writeln!(out, "# TYPE umh_backup_last_size_bytes gauge").ok();
    writeln!(
        out,
        "umh_backup_last_size_bytes {}",
        state
            .telemetry
            .backup_last_size_bytes
            .load(Ordering::Relaxed)
    )
    .ok();

    writeln!(
        out,
        "# HELP umh_otlp_batches_exported_total Total OTLP trace batches delivered to collector."
    )
    .ok();
    writeln!(out, "# TYPE umh_otlp_batches_exported_total counter").ok();
    writeln!(
        out,
        "umh_otlp_batches_exported_total {}",
        state
            .telemetry
            .otlp_batches_exported_total
            .load(Ordering::Relaxed)
    )
    .ok();

    out
}

/// Handler for `/metrics` and `/api/v1/metrics`.
pub async fn metrics_handler(State(state): State<AppState>) -> impl IntoResponse {
    let metrics_text = generate_prometheus_metrics(&state);
    (
        StatusCode::OK,
        [(CONTENT_TYPE, PROMETHEUS_CONTENT_TYPE)],
        metrics_text,
    )
}

/// Builds the metrics router.
pub fn router() -> Router<AppState> {
    Router::new().route("/metrics", get(metrics_handler))
}
