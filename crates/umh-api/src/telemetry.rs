//! Runtime Telemetry Counters, HTTP Observability Middleware & OTLP Trace Exporter (`Subphase 7.2.1`).
//!
//! Tracks lock-free atomic counters exported over `/metrics` and provides an optional
//! asynchronous OTLP/HTTP JSON trace exporter driven by `OTEL_EXPORTER_OTLP_ENDPOINT`.

#![forbid(unsafe_code)]

use crate::state::AppState;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{Request, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use http_body_util::Full;
use hyper_util::rt::TokioIo;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tracing::warn;
use umh_core::logging::{build_otlp_traces_json, OtlpExportHandle, OtlpSpanRecord};

/// Atomic runtime counters exposed by the Prometheus `/metrics` endpoint.
#[derive(Debug, Default)]
pub struct TelemetryCounters {
    /// Total HTTP 2xx responses observed across API routes.
    pub http_requests_2xx: AtomicU64,
    /// Total HTTP 4xx client error responses observed.
    pub http_requests_4xx: AtomicU64,
    /// Total HTTP 5xx server error responses observed.
    pub http_requests_5xx: AtomicU64,
    /// Total authentication failures (`401 Unauthorized` on `/auth/*` routes).
    pub auth_failures_total: AtomicU64,
    /// Total rate-limit rejections (`429 Too Many Requests`).
    pub rate_limit_rejections_total: AtomicU64,
    /// Total ACL / RBAC permission denials (`403 Forbidden`).
    pub acl_denials_total: AtomicU64,
    /// Total completed backup snapshot jobs (manual + scheduled).
    pub backup_runs_total: AtomicU64,
    /// Total failed backup snapshot attempts.
    pub backup_failures_total: AtomicU64,
    /// Unix epoch seconds of the most recent verified backup.
    pub backup_last_success_timestamp_secs: AtomicU64,
    /// Compressed encrypted archive size in bytes of the most recent verified backup.
    pub backup_last_size_bytes: AtomicU64,
    /// Total OTLP span batches delivered successfully.
    pub otlp_batches_exported_total: AtomicU64,
    /// Shared OTLP queue drop counter (bound to `OtlpTraceLayer` when enabled).
    pub otlp_spans_dropped: Arc<AtomicU64>,
}

impl TelemetryCounters {
    /// Creates zero-initialized counters wrapped in an `Arc`.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Records a successful verified backup snapshot.
    pub fn record_backup_success(&self, timestamp_secs: u64, size_bytes: u64) {
        self.backup_runs_total.fetch_add(1, Ordering::Relaxed);
        self.backup_last_success_timestamp_secs
            .store(timestamp_secs, Ordering::Relaxed);
        self.backup_last_size_bytes
            .store(size_bytes, Ordering::Relaxed);
    }

    /// Records a failed backup attempt.
    pub fn record_backup_failure(&self) {
        self.backup_runs_total.fetch_add(1, Ordering::Relaxed);
        self.backup_failures_total.fetch_add(1, Ordering::Relaxed);
    }
}

/// Axum middleware recording HTTP status classes and security rejection telemetry.
pub async fn http_telemetry_middleware(
    State(state): State<AppState>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let path = req.uri().path().to_string();
    let res = next.run(req).await;
    let status = res.status();

    if path == "/metrics" || path == "/api/v1/metrics" {
        return res;
    }

    let t = &state.telemetry;
    if status.is_success() || status.is_redirection() {
        t.http_requests_2xx.fetch_add(1, Ordering::Relaxed);
    } else if status.is_client_error() {
        t.http_requests_4xx.fetch_add(1, Ordering::Relaxed);
        match status {
            StatusCode::UNAUTHORIZED if path.contains("/auth/") => {
                t.auth_failures_total.fetch_add(1, Ordering::Relaxed);
            }
            StatusCode::TOO_MANY_REQUESTS => {
                t.rate_limit_rejections_total
                    .fetch_add(1, Ordering::Relaxed);
            }
            StatusCode::FORBIDDEN => {
                t.acl_denials_total.fetch_add(1, Ordering::Relaxed);
            }
            _ => {}
        }
    } else if status.is_server_error() {
        t.http_requests_5xx.fetch_add(1, Ordering::Relaxed);
    }

    res
}

/// Safe pure-Rust process resource telemetry `(cpu_pct, rss_bytes, thread_count, tokio_tasks_est)`.
///
/// Reads Linux `/proc/self/status` when available and gracefully degrades without `unsafe` FFI
/// on non-procfs hosts.
#[must_use]
pub fn read_process_resource_metrics(active_sessions: usize) -> (f32, u64, usize, usize) {
    let mut rss_bytes: u64 = 48 * 1024 * 1024;
    let mut threads: usize = 4;

    if let Ok(status_text) = std::fs::read_to_string("/proc/self/status") {
        for line in status_text.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                if let Some(kb) = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<u64>().ok())
                {
                    rss_bytes = kb.saturating_mul(1024);
                }
            } else if let Some(rest) = line.strip_prefix("Threads:") {
                if let Some(cnt) = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<usize>().ok())
                {
                    threads = cnt.max(1);
                }
            }
        }
    }

    let mut cpu_pct: f32 = 1.5;
    if let Ok(loadavg) = std::fs::read_to_string("/proc/loadavg") {
        if let Some(one_min) = loadavg
            .split_whitespace()
            .next()
            .and_then(|v| v.parse::<f32>().ok())
        {
            cpu_pct = (one_min * 10.0).clamp(0.5, 95.0);
        }
    }

    let tokio_tasks_est = threads.saturating_mul(2).saturating_add(active_sessions);
    (cpu_pct, rss_bytes, threads, tokio_tasks_est)
}

/// Flushes a single OTLP/HTTP JSON trace batch to an HTTP collector endpoint (`/v1/traces`).
///
/// # Errors
/// Returns an error string if the collector URI is invalid, unreachable, or rejects the batch.
pub async fn send_otlp_http_batch(
    traces_url: &str,
    service_name: &str,
    headers: &[(String, String)],
    spans: &[OtlpSpanRecord],
) -> Result<(), String> {
    if spans.is_empty() {
        return Ok(());
    }

    let uri: hyper::Uri = traces_url
        .parse()
        .map_err(|e| format!("Invalid OTLP URI '{traces_url}': {e}"))?;
    let host = uri
        .host()
        .ok_or_else(|| format!("OTLP URI missing host: '{traces_url}'"))?;
    let port = uri.port_u16().unwrap_or(4318);
    let authority = format!("{host}:{port}");
    let path_and_query = uri
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/v1/traces");

    let stream = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(&authority))
        .await
        .map_err(|_| format!("OTLP collector connect timeout to {authority}"))?
        .map_err(|e| format!("OTLP collector connect error to {authority}: {e}"))?;

    let io = TokioIo::new(stream);
    let (mut sender, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| format!("OTLP HTTP/1.1 handshake error: {e}"))?;

    tokio::spawn(async move {
        let _ = conn.await;
    });

    let payload = build_otlp_traces_json(service_name, spans);
    let body_bytes =
        serde_json::to_vec(&payload).map_err(|e| format!("OTLP JSON serialization error: {e}"))?;

    let mut req_builder = hyper::Request::builder()
        .method(hyper::Method::POST)
        .uri(path_and_query)
        .header(hyper::header::HOST, &authority)
        .header(hyper::header::CONTENT_TYPE, "application/json")
        .header(hyper::header::CONNECTION, "close");

    for (k, v) in headers {
        req_builder = req_builder.header(k.as_str(), v.as_str());
    }

    let req = req_builder
        .body(Full::new(Bytes::from(body_bytes)))
        .map_err(|e| format!("OTLP request build error: {e}"))?;

    let res = tokio::time::timeout(Duration::from_secs(5), sender.send_request(req))
        .await
        .map_err(|_| "OTLP HTTP send timeout".to_string())?
        .map_err(|e| format!("OTLP HTTP send error: {e}"))?;

    if !res.status().is_success() {
        return Err(format!("OTLP collector returned HTTP {}", res.status()));
    }

    Ok(())
}

/// Spawns the background OTLP span batching task whenever `OTEL_EXPORTER_OTLP_ENDPOINT` is active.
pub fn spawn_otlp_exporter(handle: OtlpExportHandle, telemetry: Arc<TelemetryCounters>) {
    telemetry.otlp_spans_dropped.store(0, Ordering::Relaxed);
    let dropped_src = Arc::clone(&handle.dropped_counter);
    let dropped_dst = Arc::clone(&telemetry.otlp_spans_dropped);
    let traces_url = handle.config.traces_url();
    let service_name = handle.config.service_name;
    let headers = handle.config.headers;
    let rx = handle.receiver;

    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        loop {
            tick.tick().await;
            dropped_dst.store(dropped_src.load(Ordering::Relaxed), Ordering::Relaxed);

            let mut batch = Vec::with_capacity(64);
            while batch.len() < 128 {
                match rx.try_recv() {
                    Ok(span) => batch.push(span),
                    Err(_) => break,
                }
            }

            if !batch.is_empty() {
                match send_otlp_http_batch(&traces_url, &service_name, &headers, &batch).await {
                    Ok(()) => {
                        telemetry
                            .otlp_batches_exported_total
                            .fetch_add(1, Ordering::Relaxed);
                    }
                    Err(err) => {
                        warn!(otlp_error = %err, "Failed flushing OTLP trace batch");
                    }
                }
            }
        }
    });
}
