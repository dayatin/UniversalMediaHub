//! Zero-Trust Cryptographic Pairing Protocol, Device Enrollment & QR Endpoints (`FR-IAM-001`, `FR-IAM-002`, `FR-IAM-005`, `FR-IAM-006`, `FR-IAM-008`, `FR-HOST-001`, `NFR-SEC-001`, `NFR-SEC-002`, `NFR-SEC-003`, `ADR-004`).
//!
//! Provides:
//! - Challenge initiation (`POST /api/v1/pairing/challenges`) generating 5-min TTL challenge, QR URI, visual fingerprints, and `XXXX-XXXX` short-code.
//! - Challenge status polling (`GET /api/v1/pairing/challenges/{id}/status`) returning state and signed `EnrollmentTicket` when approved.
//! - Challenge inspection (`GET /api/v1/pairing/challenges/{id}`).
//! - Short-code verification (`POST /api/v1/pairing/verify-code`) with constant-time verification and 3-strike lockout defense (`MAX_PAIRING_FAILED_ATTEMPTS`).
//! - Admin approval (`POST /api/v1/pairing/challenges/{id}/approve`) issuing Hub-signed Ed25519 enrollment tickets.
//! - Admin rejection (`POST /api/v1/pairing/challenges/{id}/reject`).
//! - Ticket redemption (`POST /api/v1/pairing/redeem`) exchanging Hub-signed enrollment tickets and device proof-of-possession for dual session tokens.
//! - Enrolled device lifecycle (`GET /api/v1/devices`, `GET /api/v1/devices/{id}`, `DELETE /api/v1/devices/{id}`) with instant session termination ($\le 2\text{ s}$ SLA).

#![forbid(unsafe_code)]

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::info;
use umh_crypto::{
    compute_visual_fingerprint,
    identity::DeviceIdentityKeypair,
    pairing::{
        DeviceRole, EnrollmentTicket, PairingApproval, PairingChallengeInfo, PairingRequest,
        PairingSessionManager, PairingState,
    },
};
use umh_identity::{AccountRole, EnrolledDevice, TokenPair};

use crate::{
    middleware::{
        auth::AuthenticatedSession,
        error::ApiErrorResponse,
        rate_limit::{
            enforce_sliding_rate_limit, ClientIp, PAIRING_READ_MAX_PER_MIN,
            PAIRING_WRITE_MAX_PER_MIN,
        },
    },
    state::AppState,
};

/// Router constructing all pairing protocol and enrolled device management endpoints.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/pairing/challenges", post(initiate_pairing_challenge))
        .route(
            "/pairing/challenges/{challenge_id}/status",
            get(poll_challenge_status),
        )
        .route(
            "/pairing/challenges/{challenge_id}",
            get(get_challenge_details),
        )
        .route(
            "/pairing/challenges/{challenge_id}/qr",
            get(get_challenge_qr),
        )
        .route("/pairing/verify-code", post(verify_short_code))
        .route(
            "/pairing/challenges/{challenge_id}/approve",
            post(approve_pairing_challenge),
        )
        .route(
            "/pairing/challenges/{challenge_id}/reject",
            post(reject_pairing_challenge),
        )
        .route("/pairing/redeem", post(redeem_enrollment_ticket))
        .route("/devices", get(list_enrolled_devices))
        .route("/devices/{device_id}", get(get_enrolled_device))
        .route("/devices/{device_id}", delete(revoke_enrolled_device))
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Request payload to initiate a new pairing challenge (`FR-IAM-005`).
#[derive(Debug, Clone, Deserialize)]
pub struct InitiatePairingRequest {
    /// 32-byte Ed25519 signing public key as a 64-character lowercase hex string.
    pub device_signing_public: String,
    /// 32-byte X25519 agreement public key as a 64-character lowercase hex string.
    pub device_agreement_public: String,
    /// Human-friendly device name (e.g. "Living Room TV", "Maya's iPad").
    pub device_name: String,
    /// Role requested by the pairing device.
    pub requested_role: DeviceRole,
    /// Optional 32-byte client nonce as a 64-character hex string.
    pub client_nonce: Option<String>,
}

/// Response payload following pairing challenge creation.
#[derive(Debug, Clone, Serialize)]
pub struct PairingChallengeResponse {
    /// Unique 64-character hex challenge identifier.
    pub challenge_id: String,
    /// Human-friendly 8-character pairing short-code formatted as `XXXX-XXXX`.
    pub short_code: String,
    /// Payload formatted for rendering as a QR code (`umh://pair?...`).
    pub qr_payload: String,
    /// Visual fingerprint of the requesting device (`UMH-DEV-XXXX-XXXX-XXXX`).
    pub device_fingerprint: String,
    /// Visual fingerprint of the Primary Hub (`UMH-DEV-YYYY-YYYY-YYYY`).
    pub hub_fingerprint: String,
    /// Creation epoch timestamp in seconds.
    pub created_at_epoch_secs: u64,
    /// Expiration epoch timestamp in seconds (strictly `created_at + 300`).
    pub expires_at_epoch_secs: u64,
    /// Remaining seconds before expiration.
    pub remaining_secs: u64,
}

/// Initiates a zero-trust pairing challenge for an unpaired client or host node (`FR-IAM-005`).
pub async fn initiate_pairing_challenge(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Json(req): Json<InitiatePairingRequest>,
) -> Result<(StatusCode, Json<PairingChallengeResponse>), ApiErrorResponse> {
    enforce_sliding_rate_limit(
        &state,
        &format!("pairing:write:{client_ip}"),
        PAIRING_WRITE_MAX_PER_MIN,
        &client_ip,
        "urn:umh:pairing:challenges",
        "Too many pairing challenge requests; please retry later",
    )
    .await?;

    let name_trimmed = req.device_name.trim();
    if name_trimmed.is_empty() {
        return Err(ApiErrorResponse::bad_request("Device name cannot be empty"));
    }

    let signing_bytes = hex::decode(req.device_signing_public.trim()).map_err(|e| {
        ApiErrorResponse::bad_request(format!("Invalid Ed25519 signing public key hex: {e}"))
    })?;
    if signing_bytes.len() != 32 {
        return Err(ApiErrorResponse::bad_request(
            "Ed25519 signing public key must be exactly 32 bytes (64 hex characters)",
        ));
    }
    let mut device_signing_public = [0u8; 32];
    device_signing_public.copy_from_slice(&signing_bytes);

    let agreement_bytes = hex::decode(req.device_agreement_public.trim()).map_err(|e| {
        ApiErrorResponse::bad_request(format!("Invalid X25519 agreement public key hex: {e}"))
    })?;
    if agreement_bytes.len() != 32 {
        return Err(ApiErrorResponse::bad_request(
            "X25519 agreement public key must be exactly 32 bytes (64 hex characters)",
        ));
    }
    let mut device_agreement_public = [0u8; 32];
    device_agreement_public.copy_from_slice(&agreement_bytes);

    let client_nonce = if let Some(ref nonce_hex) = req.client_nonce {
        let nonce_bytes = hex::decode(nonce_hex.trim())
            .map_err(|e| ApiErrorResponse::bad_request(format!("Invalid client nonce hex: {e}")))?;
        if nonce_bytes.len() != 32 {
            return Err(ApiErrorResponse::bad_request(
                "Client nonce must be exactly 32 bytes (64 hex characters)",
            ));
        }
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&nonce_bytes);
        arr
    } else {
        rand::random::<[u8; 32]>()
    };

    let pairing_req = PairingRequest {
        device_signing_public,
        device_agreement_public,
        device_name: name_trimmed.to_string(),
        requested_role: req.requested_role,
        client_nonce,
    };

    let now = now_epoch_secs();
    let challenge = state
        .pairing_manager
        .create_challenge(&state.device_keypair, pairing_req, now)
        .await
        .map_err(ApiErrorResponse::from)?;

    info!(
        challenge_id = %challenge.challenge_id,
        short_code = %challenge.short_code,
        device = %name_trimmed,
        role = ?req.requested_role,
        "Initiated pairing challenge"
    );

    let remaining_secs = challenge.expires_at_epoch_secs.saturating_sub(now);

    Ok((
        StatusCode::CREATED,
        Json(PairingChallengeResponse {
            challenge_id: challenge.challenge_id,
            short_code: challenge.short_code,
            qr_payload: challenge.qr_payload,
            device_fingerprint: challenge.device_fingerprint,
            hub_fingerprint: challenge.hub_fingerprint,
            created_at_epoch_secs: challenge.created_at_epoch_secs,
            expires_at_epoch_secs: challenge.expires_at_epoch_secs,
            remaining_secs,
        }),
    ))
}

/// Response payload for polling challenge status.
#[derive(Debug, Clone, Serialize)]
pub struct ChallengeStatusResponse {
    /// Challenge identifier.
    pub challenge_id: String,
    /// Challenge state string.
    pub state: String,
    /// Hub-signed enrollment ticket if approved.
    pub ticket: Option<EnrollmentTicket>,
    /// Whether pairing has been approved.
    pub is_approved: bool,
    /// Remaining seconds before challenge expiration.
    pub remaining_secs: u64,
}

/// Polled by an unpaired device to check whether the administrator has approved its pairing request (`FR-IAM-005`).
pub async fn poll_challenge_status(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Path(challenge_id): Path<String>,
) -> Result<Json<ChallengeStatusResponse>, ApiErrorResponse> {
    enforce_sliding_rate_limit(
        &state,
        &format!("pairing:read:{client_ip}"),
        PAIRING_READ_MAX_PER_MIN,
        &client_ip,
        &format!("urn:umh:pairing:challenge:{challenge_id}:status"),
        "Too many pairing status requests; please slow polling interval",
    )
    .await?;

    let now = now_epoch_secs();
    let status = state
        .pairing_manager
        .get_challenge_status(&challenge_id, now)
        .await
        .map_err(ApiErrorResponse::from)?;

    let (state_str, ticket, is_approved) = match status {
        PairingState::PendingApproval => ("PendingApproval", None, false),
        PairingState::Approved { ticket } => ("Approved", Some(*ticket), true),
        PairingState::Rejected => ("Rejected", None, false),
        PairingState::Expired => ("Expired", None, false),
        PairingState::MaxAttemptsExceeded => ("MaxAttemptsExceeded", None, false),
    };

    Ok(Json(ChallengeStatusResponse {
        challenge_id,
        state: state_str.to_string(),
        ticket,
        is_approved,
        remaining_secs: 0, // State encapsulates expiration
    }))
}

/// Inspects challenge metadata (used after QR scan or code lookup).
pub async fn get_challenge_details(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    _session: AuthenticatedSession,
    Path(challenge_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    enforce_sliding_rate_limit(
        &state,
        &format!("pairing:read:{client_ip}"),
        PAIRING_READ_MAX_PER_MIN,
        &client_ip,
        &format!("urn:umh:pairing:challenge:{challenge_id}"),
        "Too many pairing inspection requests; please retry later",
    )
    .await?;

    let now = now_epoch_secs();
    let status = state
        .pairing_manager
        .get_challenge_status(&challenge_id, now)
        .await
        .map_err(ApiErrorResponse::from)?;

    Ok(Json(json!({
        "challenge_id": challenge_id,
        "state": format!("{status:?}"),
    })))
}

/// Returns QR code URI payload and visual fingerprints for UI rendering.
pub async fn get_challenge_qr(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Path(challenge_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    enforce_sliding_rate_limit(
        &state,
        &format!("pairing:read:{client_ip}"),
        PAIRING_READ_MAX_PER_MIN,
        &client_ip,
        &format!("urn:umh:pairing:challenge:{challenge_id}:qr"),
        "Too many pairing QR requests; please retry later",
    )
    .await?;

    let hub_fingerprint = compute_visual_fingerprint(&state.device_keypair.signing_public());
    let qr_payload = format!("umh://pair?hub={}&id={}", hub_fingerprint, challenge_id);

    Ok(Json(json!({
        "challenge_id": challenge_id,
        "qr_payload": qr_payload,
        "hub_fingerprint": hub_fingerprint,
    })))
}

/// Request payload to verify an entered short-code.
#[derive(Debug, Clone, Deserialize)]
pub struct VerifyShortCodeRequest {
    /// 8-character pairing short-code (e.g. `XXXX-XXXX` or `XXXXXXXX`).
    pub short_code: String,
    /// Optional challenge ID if verifying against a specific known challenge.
    pub challenge_id: Option<String>,
}

/// Verifies a human-friendly pairing short code entered by an administrator (`FR-IAM-005`).
///
/// Implements constant-time verification and 3-attempt lockout defense.
pub async fn verify_short_code(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    _session: AuthenticatedSession,
    Json(req): Json<VerifyShortCodeRequest>,
) -> Result<Json<PairingChallengeInfo>, ApiErrorResponse> {
    enforce_sliding_rate_limit(
        &state,
        &format!("pairing:write:{client_ip}"),
        PAIRING_WRITE_MAX_PER_MIN,
        &client_ip,
        "urn:umh:pairing:verify-code",
        "Too many short-code verification attempts; please retry later",
    )
    .await?;

    let now = now_epoch_secs();
    let info = if let Some(ref cid) = req.challenge_id {
        state
            .pairing_manager
            .verify_challenge_short_code(cid, &req.short_code, now)
            .await
    } else {
        state
            .pairing_manager
            .verify_and_lookup_short_code(&req.short_code, now)
            .await
    }
    .map_err(|e| {
        let msg = e.to_string();
        if msg.contains("locked") || msg.contains("Maximum failed attempts") {
            ApiErrorResponse::new(StatusCode::LOCKED, "CHALLENGE_LOCKED", msg)
        } else if msg.contains("expired") {
            ApiErrorResponse::new(StatusCode::GONE, "CHALLENGE_EXPIRED", msg)
        } else {
            ApiErrorResponse::bad_request(msg)
        }
    })?;

    Ok(Json(info))
}

/// Request payload to approve an active pairing challenge (`FR-IAM-005`, `FR-IAM-006`).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct ApprovePairingRequest {
    /// Optional account ID to bind device to (defaults to approving user's account ID).
    pub assigned_account_id: Option<String>,
    /// Optional role override.
    pub assigned_role: Option<DeviceRole>,
    /// Storage root IDs granted to this device (for StorageNode or scoped access).
    #[serde(default)]
    pub granted_root_ids: Vec<String>,
}

/// Approves an active pairing challenge, issuing a Hub-signed Ed25519 enrollment ticket (`FR-IAM-005`, `FR-IAM-006`).
pub async fn approve_pairing_challenge(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    session: AuthenticatedSession,
    Path(challenge_id): Path<String>,
    Json(req): Json<ApprovePairingRequest>,
) -> Result<Json<EnrollmentTicket>, ApiErrorResponse> {
    enforce_sliding_rate_limit(
        &state,
        &format!("pairing:write:{client_ip}"),
        PAIRING_WRITE_MAX_PER_MIN,
        &client_ip,
        &format!("urn:umh:pairing:challenge:{challenge_id}:approve"),
        "Too many pairing approval requests; please retry later",
    )
    .await?;

    // Guest accounts cannot approve device pairing
    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_PAIRING_PROHIBITED",
            "Guest accounts cannot approve device pairing requests",
        ));
    }

    let assigned_account = req
        .assigned_account_id
        .unwrap_or_else(|| session.claims.account_id.clone());

    let assigned_role = req.assigned_role.unwrap_or(DeviceRole::Client);

    // Enrolling a StorageNode or RelayDaemon requires SuperAdmin or HostAdmin
    if (assigned_role == DeviceRole::StorageNode || assigned_role == DeviceRole::RelayDaemon)
        && session.claims.role != AccountRole::SuperAdmin
        && session.claims.role != AccountRole::HostAdmin
    {
        return Err(ApiErrorResponse::forbidden(
            "INSUFFICIENT_PERMISSIONS",
            "Enrolling a Storage Node or Relay Daemon requires SuperAdmin or HostAdmin privileges",
        ));
    }

    let approval = PairingApproval {
        challenge_id: challenge_id.clone(),
        assigned_account_id: assigned_account.clone(),
        assigned_role,
        granted_root_ids: req.granted_root_ids.clone(),
    };

    let now = now_epoch_secs();
    let ticket = state
        .pairing_manager
        .approve_challenge(&state.device_keypair, approval, now)
        .await
        .map_err(|e| {
            let msg = e.to_string();
            if msg.contains("expired") {
                ApiErrorResponse::new(StatusCode::GONE, "CHALLENGE_EXPIRED", msg)
            } else if msg.contains("Cannot approve") || msg.contains("state") {
                ApiErrorResponse::bad_request(msg)
            } else {
                ApiErrorResponse::from(e)
            }
        })?;

    // Automatically record approved device into EnrolledDeviceManager
    let visual_fp = compute_visual_fingerprint(&ticket.device_signing_public);
    let enrolled_dev = EnrolledDevice {
        device_id: ticket.device_id.clone(),
        device_name: format!("Device {}", &visual_fp[8..]),
        role: assigned_role,
        visual_fingerprint: visual_fp,
        signing_public_hex: hex::encode(ticket.device_signing_public),
        agreement_public_hex: hex::encode(ticket.device_agreement_public),
        enrolled_by_account_id: assigned_account,
        granted_root_ids: req.granted_root_ids,
        enrolled_at_epoch_secs: now,
        last_seen_epoch_secs: now,
        is_revoked: false,
    };

    state
        .device_manager
        .enroll_device(enrolled_dev.clone())
        .await;
    state.persist_device(&enrolled_dev).await;

    info!(
        challenge_id = %challenge_id,
        device_id = %ticket.device_id,
        role = ?assigned_role,
        "Approved pairing challenge and enrolled device"
    );

    Ok(Json(ticket))
}

/// Rejects an active pairing challenge.
pub async fn reject_pairing_challenge(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    session: AuthenticatedSession,
    Path(challenge_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    enforce_sliding_rate_limit(
        &state,
        &format!("pairing:write:{client_ip}"),
        PAIRING_WRITE_MAX_PER_MIN,
        &client_ip,
        &format!("urn:umh:pairing:challenge:{challenge_id}:reject"),
        "Too many pairing rejection requests; please retry later",
    )
    .await?;

    if session.claims.role == AccountRole::GuestUser {
        return Err(ApiErrorResponse::forbidden(
            "GUEST_PAIRING_PROHIBITED",
            "Guest accounts cannot reject device pairing requests",
        ));
    }

    state
        .pairing_manager
        .reject_challenge(&challenge_id)
        .await
        .map_err(ApiErrorResponse::from)?;

    info!(challenge_id = %challenge_id, "Rejected pairing challenge");

    Ok(Json(json!({
        "status": "rejected",
        "challenge_id": challenge_id,
    })))
}

/// Request payload to exchange an enrollment ticket for authenticated session tokens (`FR-IAM-006`).
#[derive(Debug, Clone, Deserialize)]
pub struct RedeemTicketRequest {
    /// Hub-signed enrollment certificate.
    pub ticket: EnrollmentTicket,
    /// 64-byte Ed25519 digital signature in hex generated by the device's private key over `ticket.device_id.as_bytes()`.
    pub device_signature: String,
}

/// Response payload following successful ticket redemption.
#[derive(Debug, Clone, Serialize)]
pub struct RedeemTicketResponse {
    /// Authenticated bearer access and refresh token pair.
    pub token_pair: TokenPair,
    /// Canonical DeviceId.
    pub device_id: String,
    /// Device role assigned.
    pub device_role: DeviceRole,
    /// Host DeviceId.
    pub hub_id: String,
}

/// Exchanges a valid Hub-signed enrollment ticket and device proof-of-possession for authenticated tokens (`FR-IAM-006`).
pub async fn redeem_enrollment_ticket(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Json(req): Json<RedeemTicketRequest>,
) -> Result<Json<RedeemTicketResponse>, ApiErrorResponse> {
    enforce_sliding_rate_limit(
        &state,
        &format!("pairing:write:{client_ip}"),
        PAIRING_WRITE_MAX_PER_MIN,
        &client_ip,
        "urn:umh:pairing:redeem",
        "Too many enrollment ticket redemption requests; please retry later",
    )
    .await?;

    let now = now_epoch_secs();

    // 1. Verify Hub's digital signature on ticket
    PairingSessionManager::verify_enrollment_ticket(
        &state.device_keypair.signing_public(),
        &req.ticket,
        now,
    )
    .map_err(|e| ApiErrorResponse::unauthorized("INVALID_ENROLLMENT_TICKET", e.to_string()))?;

    // 2. Check if device has been revoked
    if let Some(dev) = state.device_manager.get_device(&req.ticket.device_id).await {
        if dev.is_revoked {
            return Err(ApiErrorResponse::forbidden(
                "DEVICE_REVOKED",
                format!(
                    "Device '{}' enrollment has been revoked",
                    req.ticket.device_id
                ),
            ));
        }
    }

    // 3. Verify device signature proving possession of private key
    let sig_bytes = hex::decode(req.device_signature.trim())
        .map_err(|e| ApiErrorResponse::bad_request(format!("Invalid device signature hex: {e}")))?;
    if sig_bytes.len() != 64 {
        return Err(ApiErrorResponse::bad_request(
            "Device signature must be exactly 64 bytes (128 hex characters)",
        ));
    }
    let mut signature_arr = [0u8; 64];
    signature_arr.copy_from_slice(&sig_bytes);

    DeviceIdentityKeypair::verify(
        &req.ticket.device_signing_public,
        req.ticket.device_id.as_bytes(),
        &signature_arr,
    )
    .map_err(|e| {
        ApiErrorResponse::unauthorized(
            "PROOF_OF_POSSESSION_FAILED",
            format!("Device signature verification failed: {e}"),
        )
    })?;

    // 4. Resolve account role
    let account = state
        .account_manager
        .get_account(&req.ticket.assigned_account_id)
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!(
                "Assigned account '{}' not found",
                req.ticket.assigned_account_id
            ))
        })?;

    // 5. Generate dual session tokens bound to device
    let token_pair = state
        .session_token_manager
        .create_session(&account.id, None, &req.ticket.device_id, account.role)
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    state.persist_session(&token_pair.session_id).await;

    // Update last seen
    state
        .device_manager
        .update_last_seen(&req.ticket.device_id, now)
        .await;
    state
        .persist_device_last_seen(&req.ticket.device_id, now)
        .await;

    info!(
        device_id = %req.ticket.device_id,
        account = %account.username,
        role = ?account.role,
        "Redeemed enrollment ticket and issued session tokens"
    );

    Ok(Json(RedeemTicketResponse {
        token_pair,
        device_id: req.ticket.device_id,
        device_role: req.ticket.assigned_role,
        hub_id: state.device_keypair.device_id(),
    }))
}

/// Response payload containing enrolled device list.
#[derive(Debug, Clone, Serialize)]
pub struct DevicesListResponse {
    /// List of enrolled devices.
    pub devices: Vec<EnrolledDevice>,
    /// Total count of enrolled devices matching query.
    pub total_count: usize,
}

/// Lists enrolled devices (`FR-IAM-004`).
///
/// Admins can view all devices; standard users view devices they enrolled.
pub async fn list_enrolled_devices(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<DevicesListResponse>, ApiErrorResponse> {
    let devices = if session.claims.role == AccountRole::SuperAdmin
        || session.claims.role == AccountRole::HostAdmin
    {
        state.device_manager.list_devices().await
    } else {
        state
            .device_manager
            .list_devices_for_account(&session.claims.account_id)
            .await
    };

    let total_count = devices.len();
    Ok(Json(DevicesListResponse {
        devices,
        total_count,
    }))
}

/// Gets detailed metadata for an enrolled device (`FR-IAM-004`).
pub async fn get_enrolled_device(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(device_id): Path<String>,
) -> Result<Json<EnrolledDevice>, ApiErrorResponse> {
    let dev = state
        .device_manager
        .get_device(&device_id)
        .await
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Device '{device_id}' not found")))?;

    // Non-admins can only view their own devices
    if session.claims.role != AccountRole::SuperAdmin
        && session.claims.role != AccountRole::HostAdmin
        && dev.enrolled_by_account_id != session.claims.account_id
    {
        return Err(ApiErrorResponse::forbidden(
            "INSUFFICIENT_PERMISSIONS",
            "Cannot view devices enrolled by other accounts",
        ));
    }

    Ok(Json(dev))
}

/// Revokes an enrolled device and terminates all its active sessions instantly (`FR-IAM-006`, `NFR-SEC-003`).
pub async fn revoke_enrolled_device(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(device_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let dev = state
        .device_manager
        .get_device(&device_id)
        .await
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Device '{device_id}' not found")))?;

    // Non-admins can only revoke their own devices
    if session.claims.role != AccountRole::SuperAdmin
        && session.claims.role != AccountRole::HostAdmin
        && dev.enrolled_by_account_id != session.claims.account_id
    {
        return Err(ApiErrorResponse::forbidden(
            "INSUFFICIENT_PERMISSIONS",
            "Cannot revoke devices enrolled by other accounts",
        ));
    }

    // Mark device revoked
    state
        .device_manager
        .revoke_device(&device_id)
        .await
        .map_err(ApiErrorResponse::from)?;

    // Instantly terminate all active sessions bound to this device (<= 2s SLA)
    state
        .session_token_manager
        .revoke_device(&device_id)
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    state.persist_device_revocation(&device_id).await;

    info!(
        device_id = %device_id,
        revoker = %session.claims.account_id,
        "Revoked device enrollment and terminated active sessions"
    );

    Ok(Json(json!({
        "status": "revoked",
        "device_id": device_id,
    })))
}
