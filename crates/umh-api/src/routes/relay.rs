//! Blind Relay Tunnel telemetry & admission ticket endpoints (`Subphase 5.2.2`, `FR-NET-005`).

#![forbid(unsafe_code)]

use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use umh_identity::AccountRole;
use umh_networking::relay::{RelayAdmissionTicket, DEFAULT_MAX_TICKET_TTL_SECS};

use crate::{
    middleware::{auth::AuthenticatedSession, error::ApiErrorResponse},
    state::AppState,
};

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Configured outbound relay tunnel endpoint coordinates tracked in `AppState`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RelayTunnelEndpointConfig {
    /// Whether an outbound `UMH_RELAY_URL` tunnel dialer is active.
    pub enabled: bool,
    /// Configured `UMH_RELAY_URL` string.
    pub relay_url: Option<String>,
    /// Resolved relay control TCP address (`host:9090`).
    pub control_addr: Option<String>,
    /// Resolved relay data TCP address (`host:9091`).
    pub data_addr: Option<String>,
}

/// Public JSON status snapshot returned by `GET /api/v1/relay/status`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelayStatusResponse {
    /// Whether outbound relay tunnel dialing is enabled.
    pub enabled: bool,
    /// Whether the outbound control tunnel is currently connected & registered.
    pub connected: bool,
    /// Configured `UMH_RELAY_URL` value, if any.
    pub relay_url: Option<String>,
    /// Resolved control socket address.
    pub control_addr: Option<String>,
    /// Resolved data socket address for remote client rendezvous.
    pub data_addr: Option<String>,
    /// Canonical BLAKE3 device ID of this Hub/Host.
    pub host_device_id: String,
    /// Ed25519 signing public key (32 bytes hex) used to authenticate E2E tunnels.
    pub host_signing_public_hex: String,
    /// Human-verifiable visual fingerprint (`UMH-DEV-...`).
    pub visual_fingerprint: String,
    /// Active concurrent end-to-end encrypted tunnels.
    pub active_tunnels: u64,
    /// Total encrypted tunnels served since boot.
    pub total_tunnels_served: u64,
    /// Cumulative plaintext bytes bridged over encrypted tunnels.
    pub bytes_forwarded: u64,
    /// Latest control heartbeat epoch seconds.
    pub last_heartbeat_sec: u64,
    /// Latest reconnect error if disconnected.
    pub last_error: Option<String>,
}

/// Request payload to mint a single-use Primary Hub admission ticket (`POST /api/v1/relay/tickets`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct MintRelayTicketRequest {
    /// Optional 32-byte client Ed25519 public key hex (defaults to deterministic account digest).
    pub client_public_key_hex: Option<String>,
    /// Optional 32-byte target node Ed25519 public key hex (defaults to this Host's public key).
    pub target_node_public_key_hex: Option<String>,
    /// Requested ticket TTL in seconds (clamped to `30..=600`).
    pub ttl_secs: Option<u64>,
    /// Requested bandwidth cap in kbps (default `50_000`).
    pub max_bandwidth_kbps: Option<u32>,
}

/// Response returned by `POST /api/v1/relay/tickets`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MintRelayTicketResponse {
    /// Hub-signed Ed25519 single-use admission ticket for `umh-relay`.
    pub ticket: RelayAdmissionTicket,
    /// Host Ed25519 public key hex that remote clients must verify during X25519 handshake.
    pub host_signing_public_hex: String,
    /// Resolved relay data address, if configured on this Host.
    pub relay_data_addr: Option<String>,
}

fn decode_32_hex(hex_str: &str, label: &str) -> Result<[u8; 32], ApiErrorResponse> {
    let raw = hex::decode(hex_str.trim())
        .map_err(|e| ApiErrorResponse::bad_request(format!("Invalid {label} hex: {e}")))?;
    raw.try_into().map_err(|_| {
        ApiErrorResponse::bad_request(format!("{label} must be 32 bytes (64 hex chars)"))
    })
}

/// Handler for `GET /api/v1/relay/status`.
pub async fn get_relay_status(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Result<Json<RelayStatusResponse>, ApiErrorResponse> {
    let cfg = state
        .relay_config
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    let last_error = state
        .relay_telemetry
        .last_error
        .read()
        .ok()
        .and_then(|g| g.clone());

    Ok(Json(RelayStatusResponse {
        enabled: cfg.enabled,
        connected: state.relay_telemetry.connected.load(Ordering::Relaxed),
        relay_url: cfg.relay_url,
        control_addr: cfg.control_addr,
        data_addr: cfg.data_addr,
        host_device_id: state.device_keypair.device_id(),
        host_signing_public_hex: hex::encode(state.device_keypair.signing_public()),
        visual_fingerprint: state.device_keypair.visual_fingerprint(),
        active_tunnels: state.relay_telemetry.active_tunnels.load(Ordering::Relaxed),
        total_tunnels_served: state
            .relay_telemetry
            .total_tunnels_served
            .load(Ordering::Relaxed),
        bytes_forwarded: state
            .relay_telemetry
            .bytes_forwarded
            .load(Ordering::Relaxed),
        last_heartbeat_sec: state
            .relay_telemetry
            .last_heartbeat_sec
            .load(Ordering::Relaxed),
        last_error,
    }))
}

/// Handler for `POST /api/v1/relay/tickets`.
pub async fn mint_relay_ticket(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<MintRelayTicketRequest>,
) -> Result<(StatusCode, Json<MintRelayTicketResponse>), ApiErrorResponse> {
    if session.role() == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_FORBIDDEN",
            "Guest accounts cannot mint relay admission tickets",
        ));
    }

    let client_fingerprint = match req.client_public_key_hex {
        Some(ref hex_val) if !hex_val.trim().is_empty() => {
            decode_32_hex(hex_val, "client_public_key_hex")?
        }
        _ => *blake3::hash(session.account_id().as_bytes()).as_bytes(),
    };

    let target_node_id = match req.target_node_public_key_hex {
        Some(ref hex_val) if !hex_val.trim().is_empty() => {
            decode_32_hex(hex_val, "target_node_public_key_hex")?
        }
        _ => state.device_keypair.signing_public(),
    };

    let ttl = req
        .ttl_secs
        .unwrap_or(300)
        .clamp(30, DEFAULT_MAX_TICKET_TTL_SECS);
    let now = now_secs();
    let ticket_id: [u8; 16] = rand::random();

    let mut ticket = RelayAdmissionTicket {
        ticket_id,
        hub_id: state.device_keypair.signing_public(),
        client_fingerprint,
        target_node_id,
        max_bandwidth_kbps: req.max_bandwidth_kbps.unwrap_or(50_000).clamp(512, 500_000),
        max_duration_sec: 14_400,
        expires_at: now + ttl,
        signature: [0u8; 64],
    };
    ticket.sign_with_hub_key(&state.device_keypair);

    let relay_data_addr = state
        .relay_config
        .read()
        .ok()
        .and_then(|g| g.data_addr.clone());

    Ok((
        StatusCode::CREATED,
        Json(MintRelayTicketResponse {
            ticket,
            host_signing_public_hex: hex::encode(target_node_id),
            relay_data_addr,
        }),
    ))
}

/// Mounts Blind Relay status & admission ticket routes under `/api/v1`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/relay/status", get(get_relay_status))
        .route("/relay/tickets", post(mint_relay_ticket))
}
