//! Connectivity Fabric diagnostics & live transport probing endpoints (`FR-CONN-003`, `FR-CONN-004`).

#![forbid(unsafe_code)]

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use umh_networking::{
    RoamingEvent, RoamingTransitionReport, TransportCandidate, TransportDiagnostics,
};

use crate::{
    middleware::{auth::AuthenticatedSession, error::ApiErrorResponse},
    state::AppState,
};

/// Router mounting `/api/v1/network/diagnostics` and `/api/v1/network/probe`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/network/diagnostics", get(get_network_diagnostics))
        .route("/network/probe", post(probe_network_transports))
}

/// Response returned by `GET /api/v1/network/diagnostics`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkDiagnosticsResponse {
    /// Canonical cryptographic device ID of this node/hub.
    pub device_id: String,
    /// Human-verifiable pairing fingerprint (`UMH-DEV-...`).
    pub visual_fingerprint: String,
    /// Configured HTTP listener bind address.
    pub bind_addr: String,
    /// Most recent `TransportManager` probe diagnostics snapshot (if any probe has run).
    pub last_diagnostics: Option<TransportDiagnostics>,
}

/// Request payload for `POST /api/v1/network/probe`.
#[derive(Debug, Clone, Deserialize)]
pub struct NetworkProbeRequest {
    /// Transport candidates to probe concurrently.
    pub candidates: Vec<TransportCandidate>,
    /// Optional roaming trigger (when supplied, returns a full `RoamingTransitionReport`).
    #[serde(default)]
    pub roaming_event: Option<RoamingEvent>,
}

/// Response payload for `POST /api/v1/network/probe`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkProbeResponse {
    /// Probe diagnostics snapshot.
    pub diagnostics: TransportDiagnostics,
    /// Populated when `roaming_event` was supplied.
    pub roaming: Option<RoamingTransitionReport>,
}

/// Returns the node's connectivity fabric diagnostics snapshot (`GET /api/v1/network/diagnostics`).
pub async fn get_network_diagnostics(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Result<Json<NetworkDiagnosticsResponse>, ApiErrorResponse> {
    Ok(Json(NetworkDiagnosticsResponse {
        device_id: state.device_id(),
        visual_fingerprint: state.device_keypair.visual_fingerprint(),
        bind_addr: state.config.bind_addr.clone(),
        last_diagnostics: state.transport_manager.last_diagnostics(),
    }))
}

/// Probes supplied transport candidates and updates cached diagnostics (`POST /api/v1/network/probe`).
pub async fn probe_network_transports(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
    Json(req): Json<NetworkProbeRequest>,
) -> Result<Json<NetworkProbeResponse>, ApiErrorResponse> {
    if req.candidates.is_empty() {
        return Err(ApiErrorResponse::bad_request(
            "candidates list must not be empty",
        ));
    }

    if let Some(event) = req.roaming_event {
        let report = state
            .transport_manager
            .handle_roaming_event(event, &req.candidates)
            .await
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        return Ok(Json(NetworkProbeResponse {
            diagnostics: report.diagnostics.clone(),
            roaming: Some(report),
        }));
    }

    let sel = state
        .transport_manager
        .select_best_candidate(&req.candidates)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    Ok(Json(NetworkProbeResponse {
        diagnostics: sel.diagnostics,
        roaming: None,
    }))
}
