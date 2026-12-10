//! Official Universal Media Hub (UMH) Async Client.

#![forbid(unsafe_code)]

use crate::error::{Result, SdkError};
use crate::models::{
    AuthTokens, DirectoryListing, HealthStatus, LivenessStatus, PairingChallenge, PingResult,
    ReadinessStatus, StorageRoot, SystemInfo, UserAccount,
};
use crate::transport::{parse_url, send_http_over_stream, send_http_request, HttpResponse};
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use umh_core::sync::{
    SyncDeltaPullResponse, SyncDeltaUploadRequest, SyncDeltaUploadResponse, SyncManifest,
};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_crypto::tunnel::EncryptedTunnelStream;
use umh_networking::relay::{dial_client_via_blind_relay, RelayAdmissionTicket};

struct RelayTransportState {
    relay_data_addr: SocketAddr,
    ticket: RelayAdmissionTicket,
    client_identity: Arc<DeviceIdentityKeypair>,
    expected_host_pubkey: Option<[u8; 32]>,
    tunnel: Mutex<Option<EncryptedTunnelStream>>,
}

/// Asynchronous client for interacting with Universal Media Hub API servers.
pub struct UmhClient {
    host: String,
    port: u16,
    path_prefix: String,
    token: RwLock<Option<String>>,
    timeout: Duration,
    relay: Option<RelayTransportState>,
}

impl std::fmt::Debug for UmhClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UmhClient")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("path_prefix", &self.path_prefix)
            .field("relay_enabled", &self.relay.is_some())
            .finish()
    }
}

impl UmhClient {
    /// Constructs a new UMH client targeting the provided base URL (e.g. `http://127.0.0.1:8080`).
    ///
    /// # Errors
    /// Returns `SdkError::InvalidUrl` if the URL format is invalid.
    pub fn new(base_url: &str) -> Result<Self> {
        let (host, port, path_prefix) = parse_url(base_url)?;
        Ok(Self {
            host,
            port,
            path_prefix,
            token: RwLock::new(None),
            timeout: Duration::from_secs(30),
            relay: None,
        })
    }

    /// Configures this client to route all HTTP/REST traffic E2E encrypted through a Blind Relay tunnel.
    #[must_use]
    pub fn with_blind_relay(
        mut self,
        relay_data_addr: SocketAddr,
        ticket: RelayAdmissionTicket,
        client_identity: Arc<DeviceIdentityKeypair>,
        expected_host_pubkey: Option<[u8; 32]>,
    ) -> Self {
        self.relay = Some(RelayTransportState {
            relay_data_addr,
            ticket,
            client_identity,
            expected_host_pubkey,
            tunnel: Mutex::new(None),
        });
        self
    }

    /// Sets or updates the bearer authentication token.
    pub fn with_token(self, token: impl Into<String>) -> Self {
        if let Ok(mut lock) = self.token.write() {
            *lock = Some(token.into());
        }
        self
    }

    /// Configures request timeout duration.
    #[must_use]
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Updates the active token in-place.
    pub fn set_token(&self, token: Option<String>) {
        if let Ok(mut lock) = self.token.write() {
            *lock = token;
        }
    }

    /// Returns the target host.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Returns the target port.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns the URL path prefix.
    #[must_use]
    pub fn path_prefix(&self) -> &str {
        &self.path_prefix
    }

    /// Returns the active authentication token, if any.
    #[must_use]
    pub fn current_token(&self) -> Option<String> {
        self.token.read().ok().and_then(|t| t.clone())
    }

    async fn send(&self, method: &str, path: &str, body: Option<&[u8]>) -> Result<HttpResponse> {
        let full_path = format!("{}{path}", self.path_prefix);
        let token = self.current_token();

        if let Some(ref relay_state) = self.relay {
            let host_hdr = format!("{}:{}", self.host, self.port);
            let fut = async {
                let mut guard = relay_state.tunnel.lock().await;
                if guard.is_none() {
                    let stream = dial_client_via_blind_relay(
                        relay_state.relay_data_addr,
                        relay_state.ticket.clone(),
                        &relay_state.client_identity,
                        relay_state.expected_host_pubkey,
                    )
                    .await
                    .map_err(|e| SdkError::Http {
                        status: 502,
                        message: format!("Blind relay dial error: {e}"),
                    })?;
                    *guard = Some(stream);
                }

                let stream = guard.as_mut().expect("tunnel initialized");
                let res = send_http_over_stream(
                    stream,
                    &host_hdr,
                    method,
                    &full_path,
                    body,
                    token.as_deref(),
                    true,
                )
                .await;
                if res.is_err() {
                    *guard = None;
                }
                res
            };
            return tokio::time::timeout(self.timeout, fut)
                .await
                .map_err(|_| SdkError::Timeout(self.timeout))?;
        }

        send_http_request(
            &self.host,
            self.port,
            method,
            &full_path,
            body,
            token.as_deref(),
            self.timeout,
        )
        .await
    }

    // -------------------------------------------------------------------------
    // Health & Observability
    // -------------------------------------------------------------------------

    /// Fetches overall host health status and database connectivity.
    pub async fn health(&self) -> Result<HealthStatus> {
        let resp = self.send("GET", "/health", None).await?;
        resp.json()
    }

    /// Lightweight container scheduler liveness probe.
    pub async fn liveness(&self) -> Result<LivenessStatus> {
        let resp = self.send("GET", "/health/liveness", None).await?;
        resp.json()
    }

    /// Gated traffic readiness probe (returns HTTP 200 or 503).
    pub async fn readiness(&self) -> Result<ReadinessStatus> {
        let resp = self.send("GET", "/health/readiness", None).await?;
        resp.json()
    }

    /// Fetches Prometheus text exposition metrics.
    pub async fn metrics(&self) -> Result<String> {
        let resp = self.send("GET", "/metrics", None).await?;
        resp.text()
    }

    // -------------------------------------------------------------------------
    // System Diagnostics
    // -------------------------------------------------------------------------

    /// Fetches hardware resource budget and platform capabilities report.
    pub async fn system_info(&self) -> Result<SystemInfo> {
        let resp = self.send("GET", "/api/v1/system/info", None).await?;
        resp.json()
    }

    /// Executes sub-millisecond Happy Eyeballs latency probe.
    pub async fn ping(&self) -> Result<PingResult> {
        let start = Instant::now();
        let resp = self.send("GET", "/api/v1/system/ping", None).await?;
        let result: PingResult = resp.json()?;
        let _ = start.elapsed();
        Ok(result)
    }

    // -------------------------------------------------------------------------
    // Authentication & IAM
    // -------------------------------------------------------------------------

    /// Authenticates with username and password, storing the issued access token.
    pub async fn login(&self, username: &str, password: &str) -> Result<AuthTokens> {
        let payload = serde_json::json!({
            "username": username,
            "password": password,
        });
        let body = serde_json::to_vec(&payload)?;
        let resp = self.send("POST", "/api/v1/auth/login", Some(&body)).await?;
        let tokens: AuthTokens = resp.json()?;
        self.set_token(Some(tokens.access_token.clone()));
        Ok(tokens)
    }

    /// Rotates a refresh token to obtain a fresh access token.
    pub async fn refresh_tokens(&self, refresh_token: &str) -> Result<AuthTokens> {
        let payload = serde_json::json!({
            "refresh_token": refresh_token,
        });
        let body = serde_json::to_vec(&payload)?;
        let resp = self
            .send("POST", "/api/v1/auth/refresh", Some(&body))
            .await?;
        let tokens: AuthTokens = resp.json()?;
        self.set_token(Some(tokens.access_token.clone()));
        Ok(tokens)
    }

    /// Fetches currently authenticated user account profile.
    pub async fn me(&self) -> Result<UserAccount> {
        let resp = self.send("GET", "/api/v1/auth/me", None).await?;
        resp.json()
    }

    // -------------------------------------------------------------------------
    // Storage Studio & VFS
    // -------------------------------------------------------------------------

    /// Lists all enrolled storage roots.
    pub async fn list_storage_roots(&self) -> Result<Vec<StorageRoot>> {
        let resp = self.send("GET", "/api/v1/storage/roots", None).await?;
        resp.json()
    }

    /// Browses virtual directory contents under path traversal protections.
    pub async fn browse_directory(&self, virtual_path: &str) -> Result<DirectoryListing> {
        let path = format!("/api/v1/files/browse?path={virtual_path}");
        let resp = self.send("GET", &path, None).await?;
        resp.json()
    }

    // -------------------------------------------------------------------------
    // Zero-Trust Device Pairing
    // -------------------------------------------------------------------------

    /// Initiates a device pairing challenge returning QR payload and short code.
    pub async fn initiate_pairing(&self) -> Result<PairingChallenge> {
        let resp = self.send("POST", "/api/v1/pairing/initiate", None).await?;
        resp.json()
    }

    // -------------------------------------------------------------------------
    // Cross-Device BLAKE3 Delta Sync & Blind Relay Tickets (`Subphase 5.2.2`)
    // -------------------------------------------------------------------------

    /// Fetches the Hub BLAKE3 chunk manifest under `(root_id, prefix)`.
    pub async fn get_sync_manifest(
        &self,
        root_id: &str,
        prefix: Option<&str>,
        chunk_size: Option<usize>,
    ) -> Result<SyncManifest> {
        let mut path = format!("/api/v1/sync/manifest?root_id={root_id}");
        if let Some(p) = prefix {
            path.push_str(&format!("&prefix={p}"));
        }
        if let Some(cs) = chunk_size {
            path.push_str(&format!("&chunk_size={cs}"));
        }
        let resp = self.send("GET", &path, None).await?;
        resp.json()
    }

    /// Pushes a chunk-delta update to the Hub (`POST /api/v1/sync/delta`).
    pub async fn push_sync_delta(
        &self,
        req: &SyncDeltaUploadRequest,
    ) -> Result<SyncDeltaUploadResponse> {
        let body = serde_json::to_vec(req)?;
        let resp = self.send("POST", "/api/v1/sync/delta", Some(&body)).await?;
        resp.json()
    }

    /// Pulls selective changed chunks from the Hub (`GET /api/v1/sync/delta`).
    pub async fn pull_sync_chunks(
        &self,
        root_id: &str,
        rel_path: &str,
        chunks: Option<&[u32]>,
        chunk_size: Option<usize>,
    ) -> Result<SyncDeltaPullResponse> {
        let mut path = format!("/api/v1/sync/delta?root_id={root_id}&path={rel_path}");
        if let Some(idxs) = chunks {
            let joined: Vec<String> = idxs.iter().map(ToString::to_string).collect();
            path.push_str(&format!("&chunks={}", joined.join(",")));
        }
        if let Some(cs) = chunk_size {
            path.push_str(&format!("&chunk_size={cs}"));
        }
        let resp = self.send("GET", &path, None).await?;
        resp.json()
    }

    /// Queries the Hub's Blind Relay tunnel telemetry (`GET /api/v1/relay/status`).
    pub async fn relay_status(&self) -> Result<serde_json::Value> {
        let resp = self.send("GET", "/api/v1/relay/status", None).await?;
        resp.json()
    }

    /// Requests a single-use Hub-signed `RelayAdmissionTicket` (`POST /api/v1/relay/tickets`).
    pub async fn mint_relay_ticket(
        &self,
        client_public_key_hex: Option<&str>,
    ) -> Result<serde_json::Value> {
        let body = serde_json::to_vec(&serde_json::json!({
            "client_public_key_hex": client_public_key_hex,
        }))?;
        let resp = self
            .send("POST", "/api/v1/relay/tickets", Some(&body))
            .await?;
        resp.json()
    }
}
