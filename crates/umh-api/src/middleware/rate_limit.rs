//! Sliding-window IP and account rate limiting middleware (`NFR-SEC-001`, `Subphase 1.2.1`).

#![forbid(unsafe_code)]

use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{header, request::Parts, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use umh_crypto::audit::{AuditActor, AuditClientContext, AuditEventType, AuditOutcome};

use crate::{middleware::error::ApiErrorResponse, state::AppState};

/// Maximum login failures permitted per IP or username inside a 60-second window.
pub const LOGIN_FAILURE_MAX_PER_MIN: usize = 10;

/// Maximum bootstrap attempts permitted per IP inside a 60-second window.
pub const BOOTSTRAP_MAX_PER_MIN: usize = 10;

/// Maximum mutating pairing requests permitted per IP inside a 60-second window.
pub const PAIRING_WRITE_MAX_PER_MIN: usize = 20;

/// Maximum pairing polling/QR reads permitted per IP inside a 60-second window.
pub const PAIRING_READ_MAX_PER_MIN: usize = 60;

/// Default sliding-window duration (60 seconds).
pub const RATE_LIMIT_WINDOW: Duration = Duration::from_secs(60);

/// Extractor yielding the best-effort client IP address for rate limiting and audit context.
#[derive(Debug, Clone)]
pub struct ClientIp(pub String);

impl ClientIp {
    /// Resolves client IP from proxy headers or `ConnectInfo<SocketAddr>`, falling back to loopback.
    pub fn from_headers_and_ext(headers: &HeaderMap, connect_ip: Option<SocketAddr>) -> String {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = xff
                .split(',')
                .next()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return first.to_string();
            }
        }
        if let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
            let trimmed = xri.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if let Some(addr) = connect_ip {
            return addr.ip().to_string();
        }
        "127.0.0.1".to_string()
    }
}

impl<S> FromRequestParts<S> for ClientIp
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let connect_ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0);
        Ok(ClientIp(Self::from_headers_and_ext(
            &parts.headers,
            connect_ip,
        )))
    }
}

/// Thread-safe in-memory sliding-window rate limiter keyed by arbitrary bucket IDs
/// (e.g. `login:ip:127.0.0.1`, `login:acct:alice`, `pairing:write:10.0.0.5`).
#[derive(Debug, Clone, Default)]
pub struct SlidingWindowRateLimiter {
    buckets: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
}

impl SlidingWindowRateLimiter {
    /// Creates an empty sliding-window rate limiter.
    pub fn new() -> Self {
        Self::default()
    }

    fn prune_queue(queue: &mut VecDeque<Instant>, cutoff: Instant) {
        while let Some(&front) = queue.front() {
            if front <= cutoff {
                queue.pop_front();
            } else {
                break;
            }
        }
    }

    fn retry_after_secs(queue: &VecDeque<Instant>, now: Instant, window: Duration) -> u64 {
        queue
            .front()
            .map(|oldest| {
                window
                    .saturating_sub(now.saturating_duration_since(*oldest))
                    .as_secs()
                    .max(1)
            })
            .unwrap_or(1)
    }

    /// Checks whether `key` is within `max_attempts` during `window`, without recording a hit.
    /// Returns `Err(retry_after_secs)` when blocked.
    pub fn check(&self, key: &str, max_attempts: usize, window: Duration) -> Result<(), u64> {
        let now = Instant::now();
        let cutoff = now.checked_sub(window).unwrap_or(now);
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let Some(queue) = map.get_mut(key) else {
            return Ok(());
        };
        Self::prune_queue(queue, cutoff);
        if queue.len() >= max_attempts {
            return Err(Self::retry_after_secs(queue, now, window));
        }
        if queue.is_empty() {
            map.remove(key);
        }
        Ok(())
    }

    /// Records an attempt under `key` and prunes expired timestamps.
    pub fn record(&self, key: &str, window: Duration) {
        let now = Instant::now();
        let cutoff = now.checked_sub(window).unwrap_or(now);
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if map.len() > 4096 {
            map.retain(|_, q| {
                Self::prune_queue(q, cutoff);
                !q.is_empty()
            });
        }

        let queue = map.entry(key.to_string()).or_default();
        Self::prune_queue(queue, cutoff);
        queue.push_back(now);
    }

    /// Atomically checks whether `key` has remaining quota and records an attempt if permitted.
    /// Returns `Err(retry_after_secs)` when the limit has already been reached.
    pub fn check_and_record(
        &self,
        key: &str,
        max_attempts: usize,
        window: Duration,
    ) -> Result<(), u64> {
        let now = Instant::now();
        let cutoff = now.checked_sub(window).unwrap_or(now);
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if map.len() > 4096 {
            map.retain(|_, q| {
                Self::prune_queue(q, cutoff);
                !q.is_empty()
            });
        }

        let queue = map.entry(key.to_string()).or_default();
        Self::prune_queue(queue, cutoff);
        if queue.len() >= max_attempts {
            return Err(Self::retry_after_secs(queue, now, window));
        }
        queue.push_back(now);
        Ok(())
    }

    /// Clears a rate-limit bucket (e.g. account failure counter after successful login).
    pub fn clear(&self, key: &str) {
        let mut map = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.remove(key);
    }
}

/// Builds a standardized HTTP `429 Too Many Requests` response with `Retry-After` header.
pub fn rate_limited_response(retry_after_secs: u64, message: impl Into<String>) -> Response {
    let body = ApiErrorResponse::new(StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED", message);
    (
        StatusCode::TOO_MANY_REQUESTS,
        [(header::RETRY_AFTER, retry_after_secs.max(1).to_string())],
        Json(body),
    )
        .into_response()
}

/// Appends and persists an `AuthRateLimited` security event to the BLAKE3 audit chain.
pub async fn record_rate_limit_audit(
    state: &AppState,
    client_ip: &str,
    resource_urn: &str,
    details_json: &str,
) {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let record = {
        let mut lock = state
            .audit_chain
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        lock.append(
            now_ms,
            AuditActor::Anonymous,
            AuditEventType::AuthRateLimited,
            resource_urn,
            AuditClientContext {
                client_ip: client_ip.to_string(),
                device_fingerprint: None,
                connection_tier: "PublicAuth".to_string(),
            },
            AuditOutcome::Denied {
                reason: "Rate limit exceeded".to_string(),
            },
            details_json,
        )
    };
    state.persist_audit_record(&record).await;
}

/// Checks & records a sliding-window bucket; on breach, emits a persisted audit record and
/// returns HTTP `429 Too Many Requests` with a `Retry-After` header.
pub async fn enforce_sliding_rate_limit(
    state: &AppState,
    bucket: &str,
    max_attempts: usize,
    client_ip: &str,
    resource_urn: &str,
    message: &str,
) -> Result<(), ApiErrorResponse> {
    if let Err(retry_after) =
        state
            .rate_limiter
            .check_and_record(bucket, max_attempts, RATE_LIMIT_WINDOW)
    {
        record_rate_limit_audit(
            state,
            client_ip,
            resource_urn,
            &format!("{{\"bucket\":\"{bucket}\",\"retry_after_secs\":{retry_after}}}"),
        )
        .await;
        return Err(ApiErrorResponse::too_many_requests(retry_after, message));
    }
    Ok(())
}
