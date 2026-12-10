//! Ed25519 signed RPC transport & O(1)-memory HTTP/1.1 streaming proxy (`Subphase 5.2.1`).

#![forbid(unsafe_code)]

use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    body::{Body, Bytes},
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    response::Response,
};
use http_body_util::{BodyDataStream, BodyExt, Empty, Full};
use hyper_util::rt::TokioIo;
use serde::de::DeserializeOwned;
use serde::Serialize;
use tokio::net::TcpStream;
use tracing::debug;
use umh_crypto::identity::DeviceIdentityKeypair;

use crate::{middleware::error::ApiErrorResponse, state::AppState};

/// Replay-protection nonce cache holding recently seen `(hub_id, nonce) -> timestamp_sec`.
#[derive(Debug, Clone, Default)]
pub struct FederationNonceCache {
    seen: Arc<RwLock<HashMap<String, u64>>>,
}

impl FederationNonceCache {
    /// Checks whether a `(hub_id, nonce)` is fresh and inserts it, pruning expired entries.
    pub fn check_and_record(&self, hub_id: &str, nonce: &str, now_sec: u64) -> bool {
        let key = format!("{hub_id}:{nonce}");
        let Ok(mut guard) = self.seen.write() else {
            return false;
        };
        guard.retain(|_, ts| now_sec.saturating_sub(*ts) <= 90);
        if guard.contains_key(&key) {
            return false;
        }
        guard.insert(key, now_sec);
        true
    }
}

/// Verified caller identity extracted from an Ed25519 signed Primary Hub RPC request.
#[derive(Debug, Clone)]
pub struct VerifiedFederatedHub {
    /// Canonical device/hub ID of the calling Primary Hub.
    pub hub_id: String,
    /// Display name of the calling Primary Hub.
    pub hub_name: String,
    /// Allowed local storage root IDs (`["*"]` permits all local active roots read-only).
    pub allowed_root_ids: Vec<String>,
}

impl VerifiedFederatedHub {
    /// Checks whether a local root ID on this StorageNode may be accessed by this Hub.
    #[must_use]
    pub fn allows_root(&self, root_id: &str) -> bool {
        self.allowed_root_ids
            .iter()
            .any(|r| r == "*" || r == root_id)
    }
}

/// Parses an HTTP endpoint URL (`http://host[:port][/base]`) into `(host_header, tcp_addr, base_path)`.
pub(crate) fn parse_http_endpoint(
    endpoint_url: &str,
) -> Result<(String, String, String), ApiErrorResponse> {
    let trimmed = endpoint_url.trim().trim_end_matches('/');
    let rest = trimmed.strip_prefix("http://").ok_or_else(|| {
        ApiErrorResponse::bad_request(format!(
            "Unsupported federation endpoint URL '{endpoint_url}'; expected http://host:port"
        ))
    })?;
    let (authority, base_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_string()),
        None => (rest, String::new()),
    };
    if authority.is_empty() || authority.contains('@') {
        return Err(ApiErrorResponse::bad_request(
            "Invalid federation endpoint authority",
        ));
    }
    let tcp_addr = if authority.contains(':') {
        authority.to_string()
    } else {
        format!("{authority}:80")
    };
    Ok((authority.to_string(), tcp_addr, base_path))
}

fn canonical_rpc_payload(
    method: &Method,
    path_and_query: &str,
    timestamp: u64,
    nonce: &str,
) -> Vec<u8> {
    format!(
        "UMH_FED_REQ:{}:{path_and_query}:{timestamp}:{nonce}",
        method.as_str()
    )
    .into_bytes()
}

fn build_signed_headers(
    keypair: &DeviceIdentityKeypair,
    method: &Method,
    path_and_query: &str,
) -> [(HeaderName, String); 4] {
    let now_sec = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let nonce_bytes: [u8; 16] = rand::random();
    let nonce = hex::encode(nonce_bytes);
    let msg = canonical_rpc_payload(method, path_and_query, now_sec, &nonce);
    let sig = keypair.sign(&msg);
    [
        (
            HeaderName::from_static("x-umh-fed-hub-id"),
            keypair.device_id(),
        ),
        (
            HeaderName::from_static("x-umh-fed-timestamp"),
            now_sec.to_string(),
        ),
        (HeaderName::from_static("x-umh-fed-nonce"), nonce),
        (
            HeaderName::from_static("x-umh-fed-signature"),
            hex::encode(sig),
        ),
    ]
}

/// Verifies an incoming `X-UMH-Fed-*` Ed25519 request from a paired Primary Hub (`StorageNode` side).
pub(crate) fn verify_federated_hub_request(
    state: &AppState,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
) -> Result<VerifiedFederatedHub, ApiErrorResponse> {
    let hub_id = headers
        .get("x-umh-fed-hub-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ApiErrorResponse::unauthorized(
                "FEDERATION_MISSING_HUB_ID",
                "Missing X-UMH-Fed-Hub-Id header",
            )
        })?;
    let ts_str = headers
        .get("x-umh-fed-timestamp")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            ApiErrorResponse::unauthorized(
                "FEDERATION_MISSING_TIMESTAMP",
                "Missing X-UMH-Fed-Timestamp header",
            )
        })?;
    let nonce = headers
        .get("x-umh-fed-nonce")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| s.len() >= 16)
        .ok_or_else(|| {
            ApiErrorResponse::unauthorized(
                "FEDERATION_INVALID_NONCE",
                "Missing or invalid X-UMH-Fed-Nonce header",
            )
        })?;
    let sig_hex = headers
        .get("x-umh-fed-signature")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .ok_or_else(|| {
            ApiErrorResponse::unauthorized(
                "FEDERATION_MISSING_SIGNATURE",
                "Missing X-UMH-Fed-Signature header",
            )
        })?;

    let timestamp: u64 = ts_str.parse().map_err(|_| {
        ApiErrorResponse::unauthorized(
            "FEDERATION_INVALID_TIMESTAMP",
            "Invalid X-UMH-Fed-Timestamp header",
        )
    })?;
    let now_sec = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if now_sec.abs_diff(timestamp) > 60 {
        return Err(ApiErrorResponse::unauthorized(
            "FEDERATION_TIMESTAMP_SKEW",
            "Federation RPC timestamp outside 60s skew window",
        ));
    }

    let trusted = state
        .trusted_hubs
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(format!("Trusted hubs lock poisoned: {e}")))?
        .get(hub_id)
        .cloned()
        .ok_or_else(|| {
            ApiErrorResponse::forbidden(
                "FEDERATION_HUB_UNTRUSTED",
                format!("Hub '{hub_id}' is not paired with this node"),
            )
        })?;

    if trusted.status != umh_federation::FederationPeerStatus::ConnectedReadOnly {
        return Err(ApiErrorResponse::forbidden(
            "FEDERATION_PEER_REVOKED",
            format!("Hub '{hub_id}' has been unilaterally revoked by this node"),
        ));
    }

    if !state
        .federation_nonce_cache
        .check_and_record(hub_id, nonce, now_sec)
    {
        return Err(ApiErrorResponse::unauthorized(
            "FEDERATION_NONCE_REPLAY",
            "Federation RPC nonce replay detected",
        ));
    }

    let pk_bytes = hex::decode(&trusted.hub_public_key_hex).map_err(|_| {
        ApiErrorResponse::internal_error("Stored trusted hub public key hex malformed")
    })?;
    let pk_arr: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| ApiErrorResponse::internal_error("Trusted hub key length mismatch"))?;

    let sig_bytes = hex::decode(sig_hex).map_err(|_| {
        ApiErrorResponse::unauthorized(
            "FEDERATION_INVALID_SIGNATURE",
            "Malformed Ed25519 signature hex",
        )
    })?;
    let sig_arr: [u8; 64] = sig_bytes.try_into().map_err(|_| {
        ApiErrorResponse::unauthorized(
            "FEDERATION_INVALID_SIGNATURE",
            "Ed25519 signature must be 64 bytes",
        )
    })?;

    let msg = canonical_rpc_payload(method, path_and_query, timestamp, nonce);
    DeviceIdentityKeypair::verify(&pk_arr, &msg, &sig_arr).map_err(|_| {
        ApiErrorResponse::forbidden(
            "FEDERATION_SIGNATURE_INVALID",
            "Ed25519 federation request signature verification failed",
        )
    })?;

    // Update last sync timestamp opportunistically
    if let Ok(mut hubs) = state.trusted_hubs.write() {
        if let Some(entry) = hubs.get_mut(hub_id) {
            entry.last_sync_sec = now_sec;
        }
    }

    Ok(VerifiedFederatedHub {
        hub_id: trusted.hub_id,
        hub_name: trusted.hub_name,
        allowed_root_ids: trusted.allowed_root_ids,
    })
}

async fn connect_hyper_http1(
    endpoint_url: &str,
) -> Result<
    (
        String,
        String,
        hyper::client::conn::http1::SendRequest<http_body_util::Full<Bytes>>,
    ),
    ApiErrorResponse,
> {
    let (host_header, tcp_addr, base_path) = parse_http_endpoint(endpoint_url)?;
    let stream = tokio::time::timeout(Duration::from_secs(4), TcpStream::connect(&tcp_addr))
        .await
        .map_err(|_| {
            ApiErrorResponse::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "FEDERATION_NODE_OFFLINE",
                format!("Timed out connecting to federated node at {tcp_addr}"),
            )
        })?
        .map_err(|e| {
            ApiErrorResponse::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "FEDERATION_NODE_OFFLINE",
                format!("Federated node at {tcp_addr} is unreachable: {e}"),
            )
        })?;

    let _ = stream.set_nodelay(true);
    let io = TokioIo::new(stream);
    let (sender, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| {
            ApiErrorResponse::new(
                StatusCode::BAD_GATEWAY,
                "FEDERATION_HANDSHAKE_FAILED",
                format!("HTTP handshake failed with {tcp_addr}: {e}"),
            )
        })?;

    tokio::spawn(async move {
        if let Err(err) = conn.await {
            debug!("Federated upstream HTTP/1 connection closed: {err}");
        }
    });

    Ok((host_header, base_path, sender))
}

async fn connect_hyper_empty(
    endpoint_url: &str,
) -> Result<
    (
        String,
        String,
        hyper::client::conn::http1::SendRequest<Empty<Bytes>>,
    ),
    ApiErrorResponse,
> {
    let (host_header, tcp_addr, base_path) = parse_http_endpoint(endpoint_url)?;
    let stream = tokio::time::timeout(Duration::from_secs(4), TcpStream::connect(&tcp_addr))
        .await
        .map_err(|_| {
            ApiErrorResponse::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "FEDERATION_NODE_OFFLINE",
                format!("Timed out connecting to federated node at {tcp_addr}"),
            )
        })?
        .map_err(|e| {
            ApiErrorResponse::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "FEDERATION_NODE_OFFLINE",
                format!("Federated node at {tcp_addr} is unreachable: {e}"),
            )
        })?;

    let _ = stream.set_nodelay(true);
    let io = TokioIo::new(stream);
    let (sender, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| {
            ApiErrorResponse::new(
                StatusCode::BAD_GATEWAY,
                "FEDERATION_HANDSHAKE_FAILED",
                format!("HTTP handshake failed with {tcp_addr}: {e}"),
            )
        })?;

    tokio::spawn(async move {
        if let Err(err) = conn.await {
            debug!("Federated upstream stream connection closed: {err}");
        }
    });

    Ok((host_header, base_path, sender))
}

/// Executes an outbound JSON RPC to a remote UMH node, optionally attaching `X-UMH-Fed-*` signatures.
pub(crate) async fn send_json_rpc<TReq: Serialize, TResp: DeserializeOwned>(
    endpoint_url: &str,
    method: Method,
    path_and_query: &str,
    body: Option<&TReq>,
    signing_keypair: Option<&DeviceIdentityKeypair>,
    timeout_secs: u64,
) -> Result<(StatusCode, TResp), ApiErrorResponse> {
    let (host_header, base_path, mut sender) = connect_hyper_http1(endpoint_url).await?;
    let full_uri = format!("{base_path}{path_and_query}");

    let payload_bytes = match body {
        Some(b) => serde_json::to_vec(b).map_err(|e| {
            ApiErrorResponse::internal_error(format!("Failed serializing federation RPC: {e}"))
        })?,
        None => Vec::new(),
    };

    let mut builder = hyper::Request::builder()
        .method(method.clone())
        .uri(&full_uri)
        .header(header::HOST, host_header);

    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }

    if let Some(kp) = signing_keypair {
        for (k, v) in build_signed_headers(kp, &method, &full_uri) {
            builder = builder.header(k, v);
        }
    }

    let req = builder
        .body(Full::new(Bytes::from(payload_bytes)))
        .map_err(|e| {
            ApiErrorResponse::internal_error(format!("Invalid federation RPC request: {e}"))
        })?;

    let resp = tokio::time::timeout(Duration::from_secs(timeout_secs), sender.send_request(req))
        .await
        .map_err(|_| {
            ApiErrorResponse::new(
                StatusCode::GATEWAY_TIMEOUT,
                "FEDERATION_RPC_TIMEOUT",
                format!("Federated node timed out responding to {full_uri}"),
            )
        })?
        .map_err(|e| {
            ApiErrorResponse::new(
                StatusCode::BAD_GATEWAY,
                "FEDERATION_NODE_OFFLINE",
                format!("Upstream request to federated node failed: {e}"),
            )
        })?;

    let status = resp.status();
    let collected = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| {
            ApiErrorResponse::new(
                StatusCode::BAD_GATEWAY,
                "FEDERATION_STREAM_ERROR",
                format!("Failed reading federated response body: {e}"),
            )
        })?
        .to_bytes();

    if !status.is_success() {
        let parsed_msg = serde_json::from_slice::<serde_json::Value>(&collected)
            .ok()
            .and_then(|v| {
                v.get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(|m| m.as_str())
                    .map(ToOwned::to_owned)
            })
            .unwrap_or_else(|| String::from_utf8_lossy(&collected).to_string());
        return Err(ApiErrorResponse::new(
            status,
            "FEDERATION_UPSTREAM_ERROR",
            parsed_msg,
        ));
    }

    let parsed: TResp = serde_json::from_slice(&collected).map_err(|e| {
        ApiErrorResponse::new(
            StatusCode::BAD_GATEWAY,
            "FEDERATION_DECODE_ERROR",
            format!("Failed decoding federated node JSON payload: {e}"),
        )
    })?;

    Ok((status, parsed))
}

/// Streams a remote HTTP file, HTTP 206 byte range, HLS playlist, or TS segment in strict O(1) RAM.
pub(crate) async fn proxy_signed_stream(
    state: &AppState,
    endpoint_url: &str,
    path_and_query: &str,
    client_headers: &HeaderMap,
    direct_hint_url: Option<String>,
) -> Result<Response, ApiErrorResponse> {
    let (host_header, base_path, mut sender) = connect_hyper_empty(endpoint_url).await?;
    let full_uri = format!("{base_path}{path_and_query}");

    let mut builder = hyper::Request::builder()
        .method(Method::GET)
        .uri(&full_uri)
        .header(header::HOST, host_header);

    if let Some(range_val) = client_headers.get(header::RANGE) {
        builder = builder.header(header::RANGE, range_val.clone());
    }
    if let Some(if_range) = client_headers.get(header::IF_RANGE) {
        builder = builder.header(header::IF_RANGE, if_range.clone());
    }

    for (k, v) in build_signed_headers(&state.device_keypair, &Method::GET, &full_uri) {
        builder = builder.header(k, v);
    }

    let req = builder
        .body(Empty::<Bytes>::new())
        .map_err(|e| ApiErrorResponse::internal_error(format!("Invalid stream request: {e}")))?;

    let upstream = tokio::time::timeout(Duration::from_secs(15), sender.send_request(req))
        .await
        .map_err(|_| {
            ApiErrorResponse::new(
                StatusCode::GATEWAY_TIMEOUT,
                "FEDERATION_STREAM_TIMEOUT",
                "Timed out opening upstream stream on remote node",
            )
        })?
        .map_err(|e| {
            ApiErrorResponse::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "FEDERATION_NODE_OFFLINE",
                format!("Remote node stream error: {e}"),
            )
        })?;

    let status = upstream.status();
    let upstream_headers = upstream.headers().clone();
    let mut builder = Response::builder().status(status);

    for name in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
        header::CONTENT_DISPOSITION,
        header::ETAG,
        header::CACHE_CONTROL,
    ] {
        if let Some(val) = upstream_headers.get(&name) {
            builder = builder.header(name, val.clone());
        }
    }
    for custom in [
        "x-umh-segment-cache",
        "x-umh-transcode-mode",
        "x-umh-upscale",
        "x-umh-thumb-cache",
    ] {
        if let Some(val) = upstream_headers.get(custom) {
            builder = builder.header(custom, val.clone());
        }
    }
    if let Some(hint) = direct_hint_url {
        if let Ok(hv) = HeaderValue::from_str(&hint) {
            builder = builder.header("x-umh-federation-direct-url", hv);
        }
    }

    let body = Body::from_stream(BodyDataStream::new(upstream.into_body()));
    builder.body(body).map_err(|e| {
        ApiErrorResponse::internal_error(format!("Failed building proxy response: {e}"))
    })
}
