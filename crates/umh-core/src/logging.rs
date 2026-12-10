//! Structured Logging and OpenTelemetry Tracing Foundation for Universal Media Hub.
//!
//! Governed by: NFR-SEC-005, ADR-012, UMH-ARCH-BASELINE-V1.0, Subphase 7.2.1
//!
//! Provides zero-PII structured tracing subscribers supporting human-readable
//! terminal output, JSON logs, and optional OTLP/HTTP trace export (`OTEL_EXPORTER_OTLP_ENDPOINT`).

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

/// Logging configuration options.
#[derive(Debug, Clone)]
pub struct LoggingConfig {
    /// Directive filter string (e.g. `"info,umh_host=debug,tower_http=trace"`).
    pub env_filter: String,
    /// Whether to format log events as structured JSON objects.
    pub json_format: bool,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            env_filter: "info,umh=debug".to_string(),
            json_format: false,
        }
    }
}

/// Optional OTLP/HTTP trace exporter configuration (`Subphase 7.2.1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtlpConfig {
    /// Base OTLP collector HTTP endpoint (e.g. `http://otel-collector:4318`).
    /// Traces are posted to `<endpoint>/v1/traces` unless the URL already ends with `/v1/traces`.
    pub endpoint: String,
    /// Logical OpenTelemetry `service.name` resource attribute.
    pub service_name: String,
    /// Optional HTTP headers parsed from `OTEL_EXPORTER_OTLP_HEADERS` (`k=v,k2=v2`).
    pub headers: Vec<(String, String)>,
    /// Bounded span buffer capacity before dropping new spans under extreme bursts.
    pub channel_capacity: usize,
}

impl OtlpConfig {
    /// Builds OTLP configuration from standard OpenTelemetry environment variables.
    ///
    /// Returns `None` if `OTEL_EXPORTER_OTLP_ENDPOINT` is unset or empty.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let endpoint = std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let service_name = std::env::var("OTEL_SERVICE_NAME")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "umh-host".to_string());
        let headers = std::env::var("OTEL_EXPORTER_OTLP_HEADERS")
            .ok()
            .map(|raw| {
                raw.split(',')
                    .filter_map(|pair| {
                        let (k, v) = pair.split_once('=')?;
                        let k_trim = k.trim();
                        let v_trim = v.trim();
                        if k_trim.is_empty() || v_trim.is_empty() {
                            None
                        } else {
                            Some((k_trim.to_string(), v_trim.to_string()))
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();

        Some(Self {
            endpoint,
            service_name,
            headers,
            channel_capacity: 2048,
        })
    }

    /// Resolves the full OTLP `/v1/traces` ingest URL.
    #[must_use]
    pub fn traces_url(&self) -> String {
        let trimmed = self.endpoint.trim_end_matches('/');
        if trimmed.ends_with("/v1/traces") {
            trimmed.to_string()
        } else {
            format!("{trimmed}/v1/traces")
        }
    }
}

/// Completed OpenTelemetry-compatible span captured from the `tracing` runtime.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OtlpSpanRecord {
    /// 32-character lowercase hex W3C Trace ID.
    pub trace_id: String,
    /// 16-character lowercase hex W3C Span ID.
    pub span_id: String,
    /// Optional 16-character lowercase hex parent Span ID.
    pub parent_span_id: Option<String>,
    /// Span operation name.
    pub name: String,
    /// Rust module/component target.
    pub target: String,
    /// Span start time in Unix nanoseconds.
    pub start_time_unix_nano: u64,
    /// Span completion time in Unix nanoseconds.
    pub end_time_unix_nano: u64,
    /// Sanitized zero-PII string attributes.
    pub attributes: HashMap<String, String>,
    /// True if an `ERROR` event occurred inside this span.
    pub status_error: bool,
}

#[derive(Debug, Clone)]
struct ActiveSpanTiming {
    trace_id: String,
    span_id: String,
    parent_span_id: Option<String>,
    name: String,
    target: String,
    start_time_unix_nano: u64,
    attributes: HashMap<String, String>,
    status_error: bool,
}

static TRACE_SEQ: AtomicU64 = AtomicU64::new(1);

fn now_unix_nanos() -> u64 {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(dur.as_nanos()).unwrap_or(u64::MAX)
}

fn next_trace_hex_32(nanos: u64) -> String {
    let seq = TRACE_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut input = [0u8; 24];
    input[..8].copy_from_slice(&nanos.to_le_bytes());
    input[8..16].copy_from_slice(&seq.to_le_bytes());
    input[16..24].copy_from_slice(b"UMHOTLP!");
    let hash = blake3::hash(&input);
    hex::encode(&hash.as_bytes()[..16])
}

fn next_span_hex_16(nanos: u64) -> String {
    let seq = TRACE_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut input = [0u8; 16];
    input[..8].copy_from_slice(&nanos.to_le_bytes());
    input[8..16].copy_from_slice(&seq.to_le_bytes());
    let hash = blake3::hash(&input);
    hex::encode(&hash.as_bytes()[..8])
}

fn is_sensitive_field(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("token")
        || lower.contains("password")
        || lower.contains("passphrase")
        || lower.contains("secret")
        || lower.contains("authorization")
        || lower.contains("seed")
        || lower.contains("cookie")
}

struct SanitizedFieldVisitor<'a> {
    map: &'a mut HashMap<String, String>,
}

impl Visit for SanitizedFieldVisitor<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        let raw = format!("{value:?}");
        let trimmed = raw.trim_matches('"');
        let sanitized = if is_sensitive_field(field.name()) {
            sanitize_token(trimmed)
        } else if field.name().to_ascii_lowercase().contains("email") {
            sanitize_email(trimmed)
        } else {
            trimmed.chars().take(256).collect()
        };
        self.map.insert(field.name().to_string(), sanitized);
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        let sanitized = if is_sensitive_field(field.name()) {
            sanitize_token(value)
        } else if field.name().to_ascii_lowercase().contains("email") {
            sanitize_email(value)
        } else {
            value.chars().take(256).collect()
        };
        self.map.insert(field.name().to_string(), sanitized);
    }
}

/// Non-blocking `tracing` subscriber layer forwarding completed spans to an OTLP/HTTP exporter queue.
pub struct OtlpTraceLayer {
    sender: Mutex<mpsc::SyncSender<OtlpSpanRecord>>,
    dropped_counter: std::sync::Arc<AtomicU64>,
}

impl OtlpTraceLayer {
    /// Creates a new `OtlpTraceLayer` paired with its bounded span receiver.
    #[must_use]
    pub fn new(
        channel_capacity: usize,
    ) -> (
        Self,
        mpsc::Receiver<OtlpSpanRecord>,
        std::sync::Arc<AtomicU64>,
    ) {
        let (tx, rx) = mpsc::sync_channel(channel_capacity.max(64));
        let dropped = std::sync::Arc::new(AtomicU64::new(0));
        (
            Self {
                sender: Mutex::new(tx),
                dropped_counter: std::sync::Arc::clone(&dropped),
            },
            rx,
            dropped,
        )
    }
}

impl<S> Layer<S> for OtlpTraceLayer
where
    S: Subscriber + for<'lookup> LookupSpan<'lookup>,
{
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        let nanos = now_unix_nanos();
        let (trace_id, parent_span_id) = ctx
            .span_scope(id)
            .and_then(|mut scope| {
                // First element is the newly constructed span; parent (if any) is next.
                let _ = scope.next();
                scope.next().and_then(|parent| {
                    parent
                        .extensions()
                        .get::<ActiveSpanTiming>()
                        .map(|t| (t.trace_id.clone(), Some(t.span_id.clone())))
                })
            })
            .unwrap_or_else(|| (next_trace_hex_32(nanos), None));

        let mut attributes = HashMap::new();
        attrs.record(&mut SanitizedFieldVisitor {
            map: &mut attributes,
        });

        let timing = ActiveSpanTiming {
            trace_id,
            span_id: next_span_hex_16(nanos),
            parent_span_id,
            name: attrs.metadata().name().to_string(),
            target: attrs.metadata().target().to_string(),
            start_time_unix_nano: nanos,
            attributes,
            status_error: false,
        };

        if let Some(span) = ctx.span(id) {
            span.extensions_mut().insert(timing);
        }
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        if let Some(span) = ctx.span(id) {
            let mut exts = span.extensions_mut();
            if let Some(timing) = exts.get_mut::<ActiveSpanTiming>() {
                values.record(&mut SanitizedFieldVisitor {
                    map: &mut timing.attributes,
                });
            }
        }
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        if *event.metadata().level() == Level::ERROR {
            if let Some(span) = ctx.lookup_current() {
                let mut exts = span.extensions_mut();
                if let Some(timing) = exts.get_mut::<ActiveSpanTiming>() {
                    timing.status_error = true;
                }
            }
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(&id) else {
            return;
        };
        let mut exts = span.extensions_mut();
        let Some(timing) = exts.remove::<ActiveSpanTiming>() else {
            return;
        };
        let end_nanos = now_unix_nanos().max(timing.start_time_unix_nano + 1);
        let record = OtlpSpanRecord {
            trace_id: timing.trace_id,
            span_id: timing.span_id,
            parent_span_id: timing.parent_span_id,
            name: timing.name,
            target: timing.target,
            start_time_unix_nano: timing.start_time_unix_nano,
            end_time_unix_nano: end_nanos,
            attributes: timing.attributes,
            status_error: timing.status_error,
        };

        if let Ok(sender) = self.sender.lock() {
            if sender.try_send(record).is_err() {
                self.dropped_counter.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

/// Builds an OTLP/HTTP JSON v1 `ExportTraceServiceRequest` payload from captured spans.
#[must_use]
pub fn build_otlp_traces_json(service_name: &str, spans: &[OtlpSpanRecord]) -> serde_json::Value {
    let otlp_spans: Vec<serde_json::Value> = spans
        .iter()
        .map(|s| {
            let mut attrs: Vec<serde_json::Value> = s
                .attributes
                .iter()
                .map(|(k, v)| {
                    serde_json::json!({
                        "key": k,
                        "value": { "stringValue": v }
                    })
                })
                .collect();
            attrs.push(serde_json::json!({
                "key": "code.namespace",
                "value": { "stringValue": s.target }
            }));

            let mut obj = serde_json::json!({
                "traceId": s.trace_id,
                "spanId": s.span_id,
                "name": s.name,
                "kind": 1,
                "startTimeUnixNano": s.start_time_unix_nano.to_string(),
                "endTimeUnixNano": s.end_time_unix_nano.to_string(),
                "attributes": attrs,
                "status": {
                    "code": if s.status_error { 2 } else { 1 }
                }
            });
            if let Some(ref parent) = s.parent_span_id {
                obj["parentSpanId"] = serde_json::json!(parent);
            }
            obj
        })
        .collect();

    serde_json::json!({
        "resourceSpans": [{
            "resource": {
                "attributes": [
                    {
                        "key": "service.name",
                        "value": { "stringValue": service_name }
                    },
                    {
                        "key": "service.version",
                        "value": { "stringValue": env!("CARGO_PKG_VERSION") }
                    }
                ]
            },
            "scopeSpans": [{
                "scope": {
                    "name": "umh-core::telemetry",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "spans": otlp_spans
            }]
        }]
    })
}

/// Handle returned by [`init_tracing_with_otlp`] when OTLP export is enabled.
pub struct OtlpExportHandle {
    /// Receiver draining completed spans for background HTTP/1.1 OTLP export.
    pub receiver: mpsc::Receiver<OtlpSpanRecord>,
    /// Counter tracking spans dropped when the bounded queue was saturated.
    pub dropped_counter: std::sync::Arc<AtomicU64>,
    /// Effective OTLP configuration.
    pub config: OtlpConfig,
}

/// Initializes the global tracing subscriber for the process.
///
/// Can be called safely during server bootstrap. Subsequent calls return an error.
///
/// # Errors
/// Returns an error if a global default subscriber has already been set.
pub fn init_tracing(
    config: &LoggingConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = init_tracing_with_otlp(config, None)?;
    Ok(())
}

/// Initializes the global tracing subscriber with optional OTLP/HTTP span export.
///
/// # Errors
/// Returns an error if a global default subscriber has already been set.
pub fn init_tracing_with_otlp(
    config: &LoggingConfig,
    otlp: Option<OtlpConfig>,
) -> Result<Option<OtlpExportHandle>, Box<dyn std::error::Error + Send + Sync>> {
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&config.env_filter));

    let (otlp_layer, export_handle) = if let Some(otlp_cfg) = otlp {
        let (layer, receiver, dropped_counter) = OtlpTraceLayer::new(otlp_cfg.channel_capacity);
        (
            Some(layer),
            Some(OtlpExportHandle {
                receiver,
                dropped_counter,
                config: otlp_cfg,
            }),
        )
    } else {
        (None, None)
    };

    if config.json_format {
        let fmt_layer = tracing_subscriber::fmt::layer()
            .json()
            .flatten_event(true)
            .with_target(true)
            .with_thread_ids(true);

        tracing_subscriber::registry()
            .with(env_filter)
            .with(otlp_layer)
            .with(fmt_layer)
            .try_init()?;
    } else {
        let fmt_layer = tracing_subscriber::fmt::layer()
            .with_target(true)
            .with_thread_ids(false)
            .compact();

        tracing_subscriber::registry()
            .with(env_filter)
            .with(otlp_layer)
            .with(fmt_layer)
            .try_init()?;
    }

    Ok(export_handle)
}

/// Redacts sensitive strings (tokens, keys, passwords) to protect user privacy (`NFR-SEC-005`).
#[must_use]
pub fn sanitize_token(token: &str) -> String {
    if token.len() <= 8 {
        "[REDACTED]".to_string()
    } else {
        format!(
            "{}...[REDACTED]...{}",
            &token[..4],
            &token[token.len() - 4..]
        )
    }
}

/// Redacts email addresses to obscure usernames while retaining domain context (`NFR-SEC-005`).
#[must_use]
pub fn sanitize_email(email: &str) -> String {
    if let Some((user, domain)) = email.split_once('@') {
        if user.is_empty() {
            format!("[REDACTED]@{domain}")
        } else {
            let first_char = user.chars().next().unwrap_or('*');
            format!("{first_char}***@{domain}")
        }
    } else {
        "[REDACTED]".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_logging_config() {
        let config = LoggingConfig::default();
        assert_eq!(config.env_filter, "info,umh=debug");
        assert!(!config.json_format);
    }

    #[test]
    fn test_zero_pii_sanitization() {
        assert_eq!(sanitize_token("secret"), "[REDACTED]");
        let long_token = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9";
        let sanitized = sanitize_token(long_token);
        assert!(sanitized.starts_with("eyJh"));
        assert!(sanitized.ends_with("VCJ9"));
        assert!(sanitized.contains("[REDACTED]"));

        assert_eq!(sanitize_email("alice@example.com"), "a***@example.com");
        assert_eq!(sanitize_email("notanemail"), "[REDACTED]");
    }

    #[test]
    fn test_otlp_payload_format_and_trace_layer() {
        let (layer, rx, _dropped) = OtlpTraceLayer::new(32);
        let sub = tracing_subscriber::registry().with(layer);
        let _guard = tracing::subscriber::set_default(sub);

        {
            let span = tracing::info_span!(
                "http_request",
                method = "GET",
                api_token = "super_secret_bearer_token_999"
            );
            let _enter = span.enter();
            let child = tracing::info_span!("db_query", email = "bob@example.com");
            let _c_enter = child.enter();
        }

        let spans: Vec<OtlpSpanRecord> = rx.try_iter().collect();
        assert_eq!(spans.len(), 2);
        // Child closes first
        assert_eq!(spans[0].name, "db_query");
        assert_eq!(spans[1].name, "http_request");
        assert_eq!(spans[0].trace_id, spans[1].trace_id);
        assert_eq!(
            spans[0].parent_span_id.as_deref(),
            Some(spans[1].span_id.as_str())
        );
        assert!(spans[1].attributes["api_token"].contains("[REDACTED]"));
        assert_eq!(spans[0].attributes["email"], "b***@example.com");

        let payload = build_otlp_traces_json("umh-test", &spans);
        assert_eq!(
            payload["resourceSpans"][0]["resource"]["attributes"][0]["value"]["stringValue"],
            "umh-test"
        );
        assert_eq!(
            payload["resourceSpans"][0]["scopeSpans"][0]["spans"]
                .as_array()
                .map(Vec::len),
            Some(2)
        );
    }

    #[test]
    fn test_otlp_traces_url_resolution() {
        let cfg = OtlpConfig {
            endpoint: "http://127.0.0.1:4318/".to_string(),
            service_name: "umh".to_string(),
            headers: vec![],
            channel_capacity: 64,
        };
        assert_eq!(cfg.traces_url(), "http://127.0.0.1:4318/v1/traces");
    }
}
