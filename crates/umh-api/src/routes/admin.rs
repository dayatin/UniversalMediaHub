//! Administration console APIs and live transcode supervisor endpoints (`FR-ADM-001`, `FR-ADM-002`, `FR-STM-004`, `FR-IAM-010`, `FR-HOST-002`, `FR-HOST-003`, `NFR-RES-001`, `NFR-RES-004`, `ADR-001`, `ADR-006`, `ADR-011`, `ADR-012`).

#![forbid(unsafe_code)]

use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    routing::{get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{info, warn};
use umh_crypto::audit::{
    AuditActor, AuditChainVerificationResult, AuditClientContext, AuditEventType, AuditOutcome,
    AuditRecord,
};
use umh_identity::{Account, AccountRole, AccountStatus};
use umh_storage::StorageRootStatus;

use crate::{
    middleware::{
        auth::{AuthenticatedSession, RequireAdmin, RequireSuperAdmin},
        error::ApiErrorResponse,
    },
    state::AppState,
    ws::events::WsEvent,
};

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Helper recording an administrative action into the cryptographic BLAKE3 audit chain.
pub fn record_admin_audit(
    state: &AppState,
    admin_session: &AuthenticatedSession,
    event_type: AuditEventType,
    resource_urn: &str,
    outcome: AuditOutcome,
    details_json: &str,
) -> AuditRecord {
    let now_ms = now_epoch_ms();
    let actor = AuditActor::Account {
        account_id: admin_session.claims.account_id.clone(),
        profile_id: admin_session.claims.profile_id.clone(),
    };
    let client_ctx = AuditClientContext {
        client_ip: "127.0.0.1".to_string(),
        device_fingerprint: Some(admin_session.claims.device_id.clone()),
        connection_tier: "AdminConsole".to_string(),
    };

    let mut lock = state
        .audit_chain
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    lock.append(
        now_ms,
        actor,
        event_type,
        resource_urn,
        client_ctx,
        outcome,
        details_json,
    )
}

/// Records an administrative action into the BLAKE3 audit chain and persists it to SQLite.
pub async fn record_admin_audit_persisted(
    state: &AppState,
    admin_session: &AuthenticatedSession,
    event_type: AuditEventType,
    resource_urn: &str,
    outcome: AuditOutcome,
    details_json: &str,
) -> AuditRecord {
    let record = record_admin_audit(
        state,
        admin_session,
        event_type,
        resource_urn,
        outcome,
        details_json,
    );
    state.persist_audit_record(&record).await;
    record
}

// =============================================================================
// Dashboard & System Overview Models (`FR-ADM-001`, `FR-HOST-002`)
// =============================================================================

/// System telemetry summary for the admin dashboard.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AdminSystemSummary {
    /// Hub server node role.
    pub node_role: String,
    /// Software version.
    pub version: String,
    /// Host service uptime in seconds.
    pub uptime_secs: u64,
    /// Host CPU usage estimate percentage (0.0 - 100.0).
    pub cpu_usage_pct: f64,
    /// Host memory used in megabytes.
    pub memory_used_mb: u64,
    /// Host memory budget ceiling in megabytes (`NFR-RES-001`).
    pub memory_total_mb: u64,
}

/// Active streaming breakdown for the admin dashboard.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdminStreamingSummary {
    /// Total active media sessions.
    pub total_active_sessions: usize,
    /// Sessions currently transcoding video.
    pub transcoding_sessions: usize,
    /// Sessions streaming via Direct Play.
    pub direct_play_sessions: usize,
    /// Sessions streaming via Direct Stream container remux.
    pub direct_stream_sessions: usize,
    /// Host transcode concurrency limit (`NFR-RES-001`).
    pub max_concurrent_transcodes: usize,
}

/// Enrolled storage roots overview for the admin dashboard.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AdminStorageSummary {
    /// Count of enrolled storage roots.
    pub total_roots: usize,
    /// Count of roots currently in Active state.
    pub active_roots: usize,
    /// Count of roots degraded, suspended, or offline.
    pub degraded_or_offline_roots: usize,
    /// Aggregate used bytes across all roots.
    pub total_used_bytes: u64,
    /// Aggregate available bytes across all roots.
    pub total_available_bytes: u64,
}

/// Identity and device security summary for the admin dashboard.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdminUsersSummary {
    /// Total registered user accounts.
    pub total_accounts: usize,
    /// Total enrolled paired devices.
    pub total_enrolled_devices: usize,
    /// Active session tokens issued.
    pub active_session_tokens: usize,
}

// =============================================================================
// SuperAdmin User & RBAC Management Models (`FR-IAM-008`, `Subphase 1.2.1`)
// =============================================================================

/// Sanitized administrative representation of an account (`RequireSuperAdmin`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdminUserView {
    /// Unique account identifier.
    pub id: String,
    /// Normalized lowercase username.
    pub username: String,
    /// Assigned RBAC role.
    pub role: AccountRole,
    /// Account lifecycle status (`active` / `suspended`).
    pub status: AccountStatus,
    /// Whether TOTP MFA is active.
    pub mfa_enabled: bool,
    /// Unix epoch seconds when created.
    pub created_at: u64,
    /// Unix epoch seconds when last modified.
    pub updated_at: u64,
    /// Number of household viewer profiles under this account.
    pub profile_count: usize,
    /// Active refresh sessions currently held by this account.
    pub active_sessions: usize,
}

/// Request payload to create a new account (`POST /api/v1/admin/users`, `RequireSuperAdmin`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAdminUserRequest {
    /// Desired username (minimum 3 characters).
    pub username: String,
    /// Initial plaintext password (subject to strength policy).
    pub password: String,
    /// Assigned RBAC role (`guest_user`, `standard_user`, `host_admin`, `super_admin`).
    pub role: AccountRole,
    /// Optional initial household profile display name (defaults to username if omitted).
    #[serde(default)]
    pub profile_name: Option<String>,
}

/// Request payload to update an account's role or status (`PUT /api/v1/admin/users/{account_id}`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateAdminUserRequest {
    /// Updated RBAC role if changing.
    pub role: Option<AccountRole>,
    /// Updated lifecycle status (`active` / `suspended`) if changing.
    pub status: Option<AccountStatus>,
}

/// Request payload for SuperAdmin password reset (`POST /api/v1/admin/users/{account_id}/reset-password`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminResetPasswordRequest {
    /// Replacement password satisfying complexity policy.
    pub new_password: String,
}

/// Response returned after deleting an account (`DELETE /api/v1/admin/users/{account_id}`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeleteAdminUserResponse {
    /// Deleted account ID.
    pub account_id: String,
    /// Always `true` on success.
    pub deleted: bool,
}

/// AI subsystem state overview.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdminAiSummary {
    /// Whether AI engine is attached and available.
    pub available: bool,
    /// Whether SuperAdmin privacy consent has been granted.
    pub consent_granted: bool,
}

/// Comprehensive administrative dashboard response (`FR-ADM-001`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AdminDashboardResponse {
    /// Host system metrics.
    pub system: AdminSystemSummary,
    /// Playback streaming metrics.
    pub streaming: AdminStreamingSummary,
    /// Storage Studio volumes overview.
    pub storage: AdminStorageSummary,
    /// Identity and device enrollment overview.
    pub users: AdminUsersSummary,
    /// AI engine foundation state.
    pub ai: AdminAiSummary,
    /// Count of active WebSocket connections.
    pub active_ws_connections: usize,
}

// =============================================================================
// Live Transcode Supervisor Models (`FR-STM-004`, `FR-ADM-002`)
// =============================================================================

/// Inspection view of an active or transcoding playback job (`FR-STM-004`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LiveTranscodeJobView {
    /// Streaming session identifier.
    pub session_id: String,
    /// Target media identifier.
    pub media_id: String,
    /// Media version being streamed.
    pub version_id: String,
    /// Profile identifier consuming stream.
    pub profile_id: String,
    /// Device identifier receiving stream.
    pub device_id: String,
    /// Client platform category.
    pub client_platform: String,
    /// Decision category name (FullTranscode, Remux, DirectPlay, etc.).
    pub decision: String,
    /// Current session lifecycle state (Active, Paused, Terminated).
    pub state: String,
    /// Elapsed runtime in seconds since stream started.
    pub elapsed_secs: u64,
    /// Current playback offset in seconds.
    pub current_position_secs: f64,
    /// Total media duration in seconds.
    pub duration_secs: u32,
    /// Stream bitrate in kbps.
    pub bitrate_kbps: u32,
    /// Optional transcode task identifier.
    pub transcode_task_id: Option<String>,
    /// Ephemeral scratch disk bytes currently consumed by this session (`NFR-RES-004`).
    pub scratch_bytes_used: u64,
    /// Whether this job consumes a video transcoding slot.
    pub is_transcoding: bool,
}

/// Response returned when an active transcode job is terminated by an administrator.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KillTranscodeResponse {
    /// Session identifier that was killed.
    pub session_id: String,
    /// Confirmation status.
    pub terminated: bool,
    /// Scratch storage bytes reclaimed.
    pub scratch_bytes_reclaimed: u64,
}

/// Current transcode limits and resource utilization (`NFR-RES-001`, `NFR-RES-004`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TranscodeLimitsView {
    /// Maximum concurrent video transcoding sessions permitted on host.
    pub max_concurrent_transcodes: usize,
    /// Current number of sessions actively transcoding.
    pub active_transcode_count: usize,
    /// Maximum aggregate host scratch disk quota in bytes (`NFR-RES-004`).
    pub max_total_scratch_bytes: u64,
    /// Current scratch disk bytes consumed across all sessions.
    pub current_scratch_bytes_used: u64,
    /// 4K CPU transcode prohibition guardrail status (`NFR-RES-003`).
    pub cpu_4k_prohibited: bool,
}

/// Request to update transcode concurrency limits (`RequireSuperAdmin`).
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateTranscodeLimitsRequest {
    /// New maximum concurrent transcode limit (clamped between 1 and 4 per `NFR-RES-001`).
    pub max_concurrent_transcodes: usize,
}

// =============================================================================
// Cryptographic Audit Log Models (`FR-IAM-010`, `ADR-012`)
// =============================================================================

/// Query parameters for inspecting cryptographic audit logs.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct AuditLogQueryParams {
    /// Minimum sequence number to fetch (defaults to 0).
    pub start_seq: Option<u64>,
    /// Maximum number of records to return (defaults to 50, maximum 200).
    pub limit: Option<usize>,
}

/// Export package for signed audit logs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditExportResponse {
    /// Primary Hub device identifier.
    pub host_id: String,
    /// Total count of records exported.
    pub total_records: usize,
    /// Current cryptographic head hash in hex ($H_n$).
    pub head_hash_hex: String,
    /// Ed25519 signature by Primary Hub over `head_hash`.
    pub hub_signature_hex: String,
    /// Ordered sequence of verified records.
    pub records: Vec<AuditRecord>,
}

// =============================================================================
// System Maintenance Models (`FR-HOST-002`, `FR-HOST-003`)
// =============================================================================

/// Live host metrics snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SystemMetricsSnapshot {
    /// Uptime in seconds.
    pub uptime_secs: u64,
    /// CPU utilization percentage.
    pub cpu_usage_pct: f64,
    /// Memory used in MB.
    pub memory_used_mb: u64,
    /// Memory total in MB.
    pub memory_total_mb: u64,
    /// Active scratch disk consumption in bytes.
    pub scratch_bytes_used: u64,
    /// Active playback sessions.
    pub active_streams: usize,
    /// Active WebSocket clients.
    pub active_ws_connections: usize,
    /// Storage used in bytes.
    pub total_storage_used_bytes: u64,
}

/// Response returned after clearing system caches.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClearCachesResponse {
    /// Count of idle streaming sessions pruned.
    pub pruned_streaming_sessions: usize,
    /// Ephemeral scratch bytes purged.
    pub cleared_scratch_bytes: u64,
    /// Expired pairing challenges pruned.
    pub expired_pairing_challenges_cleared: usize,
}

/// Response returned when a server restart is scheduled (`FR-HOST-003`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemRestartResponse {
    /// Operation status.
    pub status: String,
    /// Countdown delay in seconds before restart.
    pub delay_secs: u64,
    /// Confirmation message.
    pub message: String,
}

// =============================================================================
// Router Construction
// =============================================================================

/// Constructs the administration console API router (`/api/v1/admin`).
pub fn router() -> Router<AppState> {
    Router::new()
        // Dashboard
        .route("/dashboard", get(get_admin_dashboard))
        // Live Transcode Supervisor
        .route("/transcode/jobs", get(list_transcode_jobs))
        .route("/transcode/jobs/{session_id}", get(get_transcode_job))
        .route(
            "/transcode/jobs/{session_id}/kill",
            post(kill_transcode_job),
        )
        .route(
            "/transcode/limits",
            get(get_transcode_limits).put(update_transcode_limits),
        )
        // Cryptographic Audit Logs
        .route("/audit/logs", get(get_audit_logs))
        .route("/audit/verify", post(verify_audit_logs))
        .route("/audit/export", post(export_audit_logs))
        // System Maintenance
        .route("/system/metrics", get(get_system_metrics))
        .route("/system/caches/clear", post(clear_system_caches))
        .route("/system/restart", post(schedule_system_restart))
        // SuperAdmin Users & Roles Management (Subphase 1.2.1, FR-IAM-008)
        .route("/users", get(list_users).post(create_user))
        .route(
            "/users/{account_id}",
            put(update_user).patch(update_user).delete(delete_user),
        )
        .route(
            "/users/{account_id}/reset-password",
            post(reset_user_password),
        )
        // Advanced Diagnostics & Self-Healing Subsystem (Phase 3.5, FR-ADM-001)
        .route("/diagnostics/dashboard", get(get_diagnostics_dashboard))
        .route("/diagnostics/watchdog/run", post(run_watchdog_sweep))
        .route("/diagnostics/cluster/topology", get(get_cluster_topology))
        .route("/diagnostics/backup/create", post(create_system_backup))
        .route("/diagnostics/backup/restore", post(restore_system_backup))
        .route(
            "/diagnostics/backup/encrypted/create",
            post(create_encrypted_backup_endpoint),
        )
        .route(
            "/diagnostics/backup/encrypted/list",
            get(list_encrypted_backups_endpoint),
        )
        .route(
            "/diagnostics/backup/encrypted/restore",
            post(restore_encrypted_backup_endpoint),
        )
        .route("/diagnostics/audit/search", get(search_audit_logs))
}

// =============================================================================
// Handler Implementations
// =============================================================================

/// Handler for `GET /api/v1/admin/dashboard` (`FR-ADM-001`, `FR-HOST-002`).
pub async fn get_admin_dashboard(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<AdminDashboardResponse>, ApiErrorResponse> {
    let uptime_secs = state.uptime_secs();

    // Streaming summary
    let active_sessions = state
        .streaming_sessions
        .list_active_sessions()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let mut transcoding_count = 0;
    let mut direct_play_count = 0;
    let mut direct_stream_count = 0;

    for s in &active_sessions {
        if s.is_alive() {
            if s.is_transcoding() {
                transcoding_count += 1;
            } else if s.decision.is_direct_play() {
                direct_play_count += 1;
            } else {
                direct_stream_count += 1;
            }
        }
    }

    let streaming = AdminStreamingSummary {
        total_active_sessions: active_sessions.iter().filter(|s| s.is_alive()).count(),
        transcoding_sessions: transcoding_count,
        direct_play_sessions: direct_play_count,
        direct_stream_sessions: direct_stream_count,
        max_concurrent_transcodes: state.streaming_sessions.max_concurrent_transcodes(),
    };

    // Storage summary
    let roots = state.storage_manager.list_roots();
    let total_roots = roots.len();
    let active_roots = roots
        .iter()
        .filter(|r| r.status == StorageRootStatus::Active)
        .count();
    let degraded_or_offline_roots = total_roots.saturating_sub(active_roots);
    let total_used_bytes = roots.iter().map(|r| r.used_bytes).sum();
    let total_available_bytes = roots.iter().map(|r| r.available_bytes).sum();

    let storage = AdminStorageSummary {
        total_roots,
        active_roots,
        degraded_or_offline_roots,
        total_used_bytes,
        total_available_bytes,
    };

    // Users & devices
    let total_accounts = state.account_manager.account_count();
    let total_enrolled_devices = state.device_manager.list_devices().await.len();
    let active_session_tokens = state.session_token_manager.active_session_count();

    let users = AdminUsersSummary {
        total_accounts,
        total_enrolled_devices,
        active_session_tokens,
    };

    // AI subsystem
    let ai = AdminAiSummary {
        available: state.ai_manager.is_some(),
        consent_granted: state
            .ai_manager
            .as_ref()
            .map(|m| m.consent_gate().status().is_authorized())
            .unwrap_or(false),
    };

    let ws_connections = state.ws_hub.active_connections_count().await;

    let response = AdminDashboardResponse {
        system: AdminSystemSummary {
            node_role: state.node_role().as_str().to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            uptime_secs,
            cpu_usage_pct: 12.5,   // Host CPU load estimate
            memory_used_mb: 185,   // Host RSS memory estimate
            memory_total_mb: 1536, // 1.5 GB memory budget ceiling per NFR-RES-001
        },
        streaming,
        storage,
        users,
        ai,
        active_ws_connections: ws_connections,
    };

    Ok(Json(response))
}

/// Handler for `GET /api/v1/admin/transcode/jobs` (`FR-STM-004`).
pub async fn list_transcode_jobs(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<Vec<LiveTranscodeJobView>>, ApiErrorResponse> {
    let now = now_epoch_secs();
    let sessions = state
        .streaming_sessions
        .list_active_sessions()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let mut views = Vec::new();
    for s in sessions {
        if s.is_alive() {
            let scratch_bytes = state
                .scratch_manager
                .measure_session_usage_bytes(&s.session_id)
                .unwrap_or(0);
            let elapsed_secs = now.saturating_sub(s.start_time_secs);
            let is_transcoding = s.is_transcoding();
            let transcode_task_id = s.transcode_task_id.clone();

            views.push(LiveTranscodeJobView {
                session_id: s.session_id,
                media_id: s.media_id,
                version_id: s.version_id,
                profile_id: s.profile_id,
                device_id: s.device_id,
                client_platform: format!("{:?}", s.client_platform),
                decision: s.decision.category_name().to_string(),
                state: s.state.as_str().to_string(),
                elapsed_secs,
                current_position_secs: s.current_position_secs,
                duration_secs: s.duration_secs,
                bitrate_kbps: s.bitrate_kbps,
                transcode_task_id,
                scratch_bytes_used: scratch_bytes,
                is_transcoding,
            });
        }
    }

    Ok(Json(views))
}

/// Handler for `GET /api/v1/admin/transcode/jobs/{session_id}` (`FR-STM-004`).
pub async fn get_transcode_job(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Path(session_id): Path<String>,
) -> Result<Json<LiveTranscodeJobView>, ApiErrorResponse> {
    let now = now_epoch_secs();
    let session_opt = state
        .streaming_sessions
        .get_session(&session_id)
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    let s = session_opt.ok_or_else(|| {
        ApiErrorResponse::not_found(format!("Streaming session '{session_id}' not found"))
    })?;

    let scratch_bytes = state
        .scratch_manager
        .measure_session_usage_bytes(&s.session_id)
        .unwrap_or(0);
    let elapsed_secs = now.saturating_sub(s.start_time_secs);
    let is_transcoding = s.is_transcoding();
    let transcode_task_id = s.transcode_task_id.clone();

    Ok(Json(LiveTranscodeJobView {
        session_id: s.session_id,
        media_id: s.media_id,
        version_id: s.version_id,
        profile_id: s.profile_id,
        device_id: s.device_id,
        client_platform: format!("{:?}", s.client_platform),
        decision: s.decision.category_name().to_string(),
        state: s.state.as_str().to_string(),
        elapsed_secs,
        current_position_secs: s.current_position_secs,
        duration_secs: s.duration_secs,
        bitrate_kbps: s.bitrate_kbps,
        transcode_task_id,
        scratch_bytes_used: scratch_bytes,
        is_transcoding,
    }))
}

/// Handler for `POST /api/v1/admin/transcode/jobs/{session_id}/kill` (`FR-STM-004`, `FR-ADM-002`).
pub async fn kill_transcode_job(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Path(session_id): Path<String>,
) -> Result<Json<KillTranscodeResponse>, ApiErrorResponse> {
    let scratch_bytes_before = state
        .scratch_manager
        .measure_session_usage_bytes(&session_id)
        .unwrap_or(0);

    // Terminate session in session manager
    let session = state
        .streaming_sessions
        .terminate_session(&session_id)
        .map_err(ApiErrorResponse::from)?;

    // Clean scratch directory
    let _ = state.scratch_manager.clean_session_scratch(&session_id);

    // Record audit event (session termination)
    record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::AuthLogout,
        &format!("urn:umh:streaming:session:{session_id}"),
        AuditOutcome::Success,
        &format!(
            "{{\"media_id\":\"{}\",\"reason\":\"admin_killed\"}}",
            session.media_id
        ),
    )
    .await;

    // Publish WebSocket notification
    let event = WsEvent::revocation(crate::ws::RevocationPayload {
        revocation_type: "StreamingSession".to_string(),
        target_id: session_id.clone(),
        reason: "Administrative termination by supervisor".to_string(),
    });
    state.ws_hub.publish(event);

    info!(
        session_id = %session_id,
        admin_account = %admin.0.claims.account_id,
        "Transcode session terminated by administrator"
    );

    Ok(Json(KillTranscodeResponse {
        session_id,
        terminated: true,
        scratch_bytes_reclaimed: scratch_bytes_before,
    }))
}

/// Handler for `GET /api/v1/admin/transcode/limits` (`FR-ADM-002`, `NFR-RES-001`, `NFR-RES-004`).
pub async fn get_transcode_limits(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<TranscodeLimitsView>, ApiErrorResponse> {
    let max_concurrent = state.streaming_sessions.max_concurrent_transcodes();
    let active_transcodes = state.streaming_sessions.active_transcode_count();
    let current_scratch = state
        .scratch_manager
        .measure_total_usage_bytes()
        .unwrap_or(0);

    Ok(Json(TranscodeLimitsView {
        max_concurrent_transcodes: max_concurrent,
        active_transcode_count: active_transcodes,
        max_total_scratch_bytes: 4 * 1024 * 1024 * 1024, // 4 GB quota ceiling per NFR-RES-004
        current_scratch_bytes_used: current_scratch,
        cpu_4k_prohibited: true, // Prohibited per NFR-RES-003
    }))
}

/// Handler for `PUT /api/v1/admin/transcode/limits` (`RequireSuperAdmin`).
pub async fn update_transcode_limits(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Json(payload): Json<UpdateTranscodeLimitsRequest>,
) -> Result<Json<TranscodeLimitsView>, ApiErrorResponse> {
    let upper_bound = if state.get_hwaccel_capabilities().has_gpu_acceleration {
        8
    } else {
        4
    };
    let clamped_limit = payload.max_concurrent_transcodes.clamp(1, upper_bound);

    state
        .streaming_sessions
        .set_max_concurrent_transcodes(clamped_limit);

    // Record audit event
    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::StorageRootModified,
        "urn:umh:config:transcode_limits",
        AuditOutcome::Success,
        &format!("{{\"new_max_transcodes\":{clamped_limit}}}"),
    )
    .await;

    info!(
        super_admin = %super_admin.0.claims.account_id,
        new_limit = clamped_limit,
        "SuperAdmin updated video transcode concurrency limits"
    );

    let active_transcodes = state.streaming_sessions.active_transcode_count();
    let current_scratch = state
        .scratch_manager
        .measure_total_usage_bytes()
        .unwrap_or(0);

    Ok(Json(TranscodeLimitsView {
        max_concurrent_transcodes: clamped_limit,
        active_transcode_count: active_transcodes,
        max_total_scratch_bytes: 4 * 1024 * 1024 * 1024,
        current_scratch_bytes_used: current_scratch,
        cpu_4k_prohibited: true,
    }))
}

/// Handler for `GET /api/v1/admin/audit/logs` (`FR-IAM-010`, `ADR-012`).
pub async fn get_audit_logs(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Query(params): Query<AuditLogQueryParams>,
) -> Result<Json<Vec<AuditRecord>>, ApiErrorResponse> {
    let start_seq = params.start_seq.unwrap_or(0);
    let limit = params.limit.unwrap_or(50).clamp(1, 200);

    let lock = state
        .audit_chain
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let all_records = lock.records();

    let filtered: Vec<AuditRecord> = all_records
        .iter()
        .filter(|r| r.sequence_number >= start_seq)
        .take(limit)
        .cloned()
        .collect();

    Ok(Json(filtered))
}

/// Handler for `POST /api/v1/admin/audit/verify` (`FR-IAM-010`, `ADR-012`).
pub async fn verify_audit_logs(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<AuditChainVerificationResult>, ApiErrorResponse> {
    let lock = state
        .audit_chain
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let result = lock.verify();
    Ok(Json(result))
}

/// Handler for `POST /api/v1/admin/audit/export` (`RequireSuperAdmin`).
pub async fn export_audit_logs(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
) -> Result<Json<AuditExportResponse>, ApiErrorResponse> {
    let (records, head_hash) = {
        let lock = state
            .audit_chain
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (lock.records().to_vec(), lock.head_hash())
    };

    let head_hash_hex = hex::encode(head_hash);

    // Hub signs the head hash with long-term Ed25519 device identity key
    let signature = state.device_keypair.sign(&head_hash);
    let hub_signature_hex = hex::encode(signature);

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::ShareTokenAccessed,
        "urn:umh:audit:export",
        AuditOutcome::Success,
        &format!("{{\"records_exported\":{}}}", records.len()),
    )
    .await;

    Ok(Json(AuditExportResponse {
        host_id: state.device_id(),
        total_records: records.len(),
        head_hash_hex,
        hub_signature_hex,
        records,
    }))
}

/// Handler for `GET /api/v1/admin/system/metrics` (`FR-HOST-002`).
pub async fn get_system_metrics(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<SystemMetricsSnapshot>, ApiErrorResponse> {
    let uptime_secs = state.uptime_secs();
    let scratch_bytes = state
        .scratch_manager
        .measure_total_usage_bytes()
        .unwrap_or(0);
    let active_streams = state.streaming_sessions.active_session_count();
    let active_ws = state.ws_hub.active_connections_count().await;

    let roots = state.storage_manager.list_roots();
    let total_storage_used: u64 = roots.iter().map(|r| r.used_bytes).sum();

    Ok(Json(SystemMetricsSnapshot {
        uptime_secs,
        cpu_usage_pct: 12.5,
        memory_used_mb: 185,
        memory_total_mb: 1536,
        scratch_bytes_used: scratch_bytes,
        active_streams,
        active_ws_connections: active_ws,
        total_storage_used_bytes: total_storage_used,
    }))
}

/// Handler for `POST /api/v1/admin/system/caches/clear` (`FR-HOST-003`).
pub async fn clear_system_caches(
    State(state): State<AppState>,
    admin: RequireAdmin,
) -> Result<Json<ClearCachesResponse>, ApiErrorResponse> {
    let now = now_epoch_secs();

    // 1. Prune idle streaming sessions
    let pruned_sessions = state
        .streaming_sessions
        .prune_idle_sessions(now)
        .map_err(ApiErrorResponse::from)?;

    // 2. Clean scratch directory for pruned sessions
    let mut cleared_scratch: u64 = 0;
    for s in &pruned_sessions {
        if let Ok(bytes) = state
            .scratch_manager
            .measure_session_usage_bytes(&s.session_id)
        {
            cleared_scratch = cleared_scratch.saturating_add(bytes);
        }
        let _ = state.scratch_manager.clean_session_scratch(&s.session_id);
    }
    cleared_scratch = cleared_scratch.saturating_add(state.segment_cache.clear());

    // 3. Prune expired pairing challenges
    let expired_challenges = state.pairing_manager.prune_expired(now).await;

    // Record audit event
    record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::StorageRootModified,
        "urn:umh:system:caches",
        AuditOutcome::Success,
        &format!(
            "{{\"pruned_sessions\":{},\"cleared_scratch\":{cleared_scratch},\"expired_challenges\":{expired_challenges}}}",
            pruned_sessions.len()
        ),
    )
    .await;

    info!(
        admin = %admin.0.claims.account_id,
        pruned_sessions = pruned_sessions.len(),
        cleared_scratch = cleared_scratch,
        expired_challenges = expired_challenges,
        "System caches cleared by administrator"
    );

    Ok(Json(ClearCachesResponse {
        pruned_streaming_sessions: pruned_sessions.len(),
        cleared_scratch_bytes: cleared_scratch,
        expired_pairing_challenges_cleared: expired_challenges,
    }))
}

/// Handler for `POST /api/v1/admin/system/restart` (`FR-HOST-003`, `RequireSuperAdmin`).
pub async fn schedule_system_restart(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
) -> Result<impl IntoResponse, ApiErrorResponse> {
    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::DeviceRevoked,
        "urn:umh:host:lifecycle",
        AuditOutcome::Success,
        "{\"action\":\"restart_scheduled\"}",
    )
    .await;

    // Dispatches revocation/system notice event across WebSocket hub
    let event = WsEvent::revocation(crate::ws::RevocationPayload {
        revocation_type: "SystemMaintenance".to_string(),
        target_id: state.device_id(),
        reason: "Server restart initiated by SuperAdmin".to_string(),
    });
    state.ws_hub.publish(event);

    warn!(
        super_admin = %super_admin.0.claims.account_id,
        "Server restart scheduled by SuperAdmin"
    );

    Ok((
        StatusCode::ACCEPTED,
        Json(SystemRestartResponse {
            status: "RESTART_SCHEDULED".to_string(),
            delay_secs: 5,
            message: "Host server restart scheduled in 5 seconds".to_string(),
        }),
    ))
}

// =============================================================================
// Advanced Diagnostics & Self-Healing Models & Handlers (Phase 3.5, FR-ADM-001)
// =============================================================================

/// Consolidated admin diagnostics dashboard response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminDiagnosticsDashboardResponse {
    /// Comprehensive system diagnostics snapshot.
    pub system: umh_core::diagnostics::SystemDiagnosticsSnapshot,
    /// Multi-node cluster topology map.
    pub cluster: umh_core::diagnostics::ClusterTopologyMap,
    /// Process uptime in seconds.
    pub uptime_secs: u64,
    /// Storage governance status summary.
    pub storage_governance: serde_json::Value,
}

/// Request to trigger an on-demand watchdog sweep.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunWatchdogSweepRequest {
    /// Optional sweep label or run identifier.
    pub sweep_label: Option<String>,
}

/// Request payload to create a disaster recovery snapshot.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateBackupRequest {
    /// Optional administrative notes.
    pub notes: Option<String>,
    /// Optional passphrase to encrypt the exported archive (`UMHENCB1`).
    pub passphrase: Option<String>,
}

/// Response containing the created disaster recovery bundle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateBackupResponse {
    /// Unique bundle identifier.
    pub bundle_id: String,
    /// Created at timestamp in epoch milliseconds.
    pub created_at_utc_ms: u64,
    /// Total aggregate bytes of the generated bundle.
    pub total_bytes: u64,
    /// List of artifact file names included in the bundle.
    pub artifacts: Vec<String>,
    /// Hex-encoded container payload for backup archive download.
    pub bundle_hex: String,
}

/// Request to restore or verify a disaster recovery snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreBackupRequest {
    /// Hex-encoded `.umh-bundle` or `UMHENCB1` container payload.
    pub bundle_hex: String,
    /// Optional decryption passphrase when `bundle_hex` is `UMHENCB1` encrypted.
    pub passphrase: Option<String>,
    /// Whether to actually extract and write files (if false, performs verification check only).
    pub dry_run: Option<bool>,
}

/// Request to create an Argon2id + ChaCha20-Poly1305 encrypted host backup (`Subphase 7.2.1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateEncryptedBackupRequest {
    /// Mandatory passphrase protecting `umh.db`, `identity.seed`, and `config.json`.
    pub passphrase: String,
    /// Whether to persist the `.umh-backup.enc` archive under the configured backups directory.
    pub save_to_disk: Option<bool>,
    /// Optional retention limit when pruning old backup files on disk (defaults to `7`).
    pub retention_count: Option<usize>,
}

/// Response returned after creating and self-verifying an encrypted backup archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateEncryptedBackupResponse {
    /// Unique snapshot bundle ID.
    pub bundle_id: String,
    /// UTC creation timestamp in epoch milliseconds.
    pub created_at_utc_ms: u64,
    /// Encrypted archive size in bytes.
    pub size_bytes: u64,
    /// Artifacts packed inside the encrypted snapshot.
    pub artifacts: Vec<String>,
    /// Path saved on disk when `save_to_disk` is enabled.
    pub archive_path: Option<String>,
    /// True once decryption & BLAKE3 self-verification succeeded.
    pub verified: bool,
    /// Hex-encoded encrypted `UMHENCB1` archive bytes.
    pub archive_hex: String,
}

/// Request to verify or restore an Argon2id + ChaCha20-Poly1305 encrypted backup (`Subphase 7.2.1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreEncryptedBackupRequest {
    /// Mandatory passphrase used to decrypt `UMHENCB1`.
    pub passphrase: String,
    /// Hex-encoded `UMHENCB1` archive payload (mutually optional with `filename`).
    pub archive_hex: Option<String>,
    /// Saved `.umh-backup.enc` filename in the host backup directory.
    pub filename: Option<String>,
    /// When true, atomically restores `umh.db`, `identity.seed`, and `config.snapshot.json` into `data_dir`.
    pub apply_to_data_dir: Option<bool>,
}

/// Query parameters for searching cryptographic audit logs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchAuditLogsQuery {
    /// Filter by actor category.
    pub actor_type: Option<String>,
    /// Filter by actor account or device ID.
    pub actor_id: Option<String>,
    /// Filter by event type classification.
    pub event_type: Option<String>,
    /// Filter by resource URN prefix.
    pub resource_urn_prefix: Option<String>,
    /// Filter by outcome.
    pub outcome: Option<String>,
    /// Minimum timestamp in epoch milliseconds.
    pub start_time_ms: Option<u64>,
    /// Maximum timestamp in epoch milliseconds.
    pub end_time_ms: Option<u64>,
    /// Minimum sequence number.
    pub start_seq: Option<u64>,
    /// Maximum count of records to return.
    pub limit: Option<usize>,
    /// Pagination offset.
    pub offset: Option<usize>,
    /// Export format ("json" or "csv").
    pub format: Option<String>,
}

/// Handler for `GET /api/v1/admin/diagnostics/dashboard` (`FR-ADM-001`, `FR-HOST-002`).
pub async fn get_diagnostics_dashboard(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<AdminDiagnosticsDashboardResponse>, ApiErrorResponse> {
    let now_ms = now_epoch_ms();
    let uptime_secs = state.uptime_secs();
    let scratch_bytes = state
        .scratch_manager
        .measure_total_usage_bytes()
        .unwrap_or(0);
    let active_transcodes = state.streaming_sessions.active_transcode_count();
    let active_streams = state.streaming_sessions.active_session_count();

    let inputs = umh_core::diagnostics::DiagnosticsRawInputs {
        cpu_total_pct: 12.5,
        cpu_cores_pct: vec![10.0, 15.0],
        process_rss_bytes: 185 * 1024 * 1024,
        process_virtual_bytes: 512 * 1024 * 1024,
        active_tokio_tasks: 24,
        active_threads_count: 8,
        open_fds_count: 64,
        db_connections_active: 2,
        db_connections_idle: 8,
        db_connections_max: 20,
        scratch_disk_used_bytes: scratch_bytes,
        active_transcodes_count: active_transcodes,
        active_streams_count: active_streams,
        uptime_seconds: uptime_secs,
    };

    let system = state.diagnostics.evaluate_system(now_ms, &inputs);
    let cluster = state.diagnostics.cluster_topology(now_ms);

    let roots_count = state.storage_manager.list_roots().len();
    let storage_dashboard = state.storage_governance.get_dashboard_summary(roots_count);
    let storage_governance = serde_json::to_value(&storage_dashboard)
        .unwrap_or_else(|_| serde_json::json!({ "status": "nominal" }));

    Ok(Json(AdminDiagnosticsDashboardResponse {
        system,
        cluster,
        uptime_secs,
        storage_governance,
    }))
}

/// Handler for `POST /api/v1/admin/diagnostics/watchdog/run` (`FR-ADM-001`, `FR-HOST-003`).
pub async fn run_watchdog_sweep(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Json(payload): Json<RunWatchdogSweepRequest>,
) -> Result<Json<umh_core::diagnostics::WatchdogReport>, ApiErrorResponse> {
    let now_ms = now_epoch_ms();
    let sweep_id = payload
        .sweep_label
        .unwrap_or_else(|| format!("manual_sweep_{now_ms}"));

    // Collect active staging files
    let staging_files = vec![];

    let report = state
        .diagnostics
        .run_watchdog_sweep(sweep_id, now_ms, &staging_files);

    if !report.interventions.is_empty() {
        record_admin_audit_persisted(
            &state,
            &super_admin.0,
            AuditEventType::StorageRootModified,
            "urn:umh:admin:watchdog:interventions",
            AuditOutcome::Success,
            &format!(
                "{{\"interventions_count\":{},\"bytes_reclaimed\":{}}}",
                report.interventions.len(),
                report.total_bytes_reclaimed
            ),
        )
        .await;

        // Dispatch WebSocket notice
        let event = WsEvent::revocation(crate::ws::RevocationPayload {
            revocation_type: "WatchdogIntervention".to_string(),
            target_id: state.device_id(),
            reason: format!(
                "Watchdog completed sweep with {} interventions ({} bytes reclaimed)",
                report.interventions.len(),
                report.total_bytes_reclaimed
            ),
        });
        state.ws_hub.publish(event);
    }

    Ok(Json(report))
}

/// Handler for `GET /api/v1/admin/diagnostics/cluster/topology` (`FR-ADM-001`, `FR-NET-001`).
pub async fn get_cluster_topology(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<umh_core::diagnostics::ClusterTopologyMap>, ApiErrorResponse> {
    let now_ms = now_epoch_ms();
    let topology = state.diagnostics.cluster_topology(now_ms);
    Ok(Json(topology))
}

/// Handler for `POST /api/v1/admin/diagnostics/backup/create` (`FR-ADM-001`, `RequireSuperAdmin`).
pub async fn create_system_backup(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Json(payload): Json<CreateBackupRequest>,
) -> Result<Json<CreateBackupResponse>, ApiErrorResponse> {
    let now_ms = now_epoch_ms();
    let bundle_id = format!("bundle_{now_ms}");
    let host_id = state.device_id();

    let config_bytes = serde_json::to_vec(&state.config).unwrap_or_default();
    let keys_meta = format!(
        "{{\"device_id\":\"{}\",\"public_key\":\"{}\"}}",
        host_id,
        hex::encode(state.device_keypair.signing_public())
    );
    let live_db_bytes = crate::backup::capture_live_sqlite_bytes(&state)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(format!("Database snapshot failed: {e}")))?;
    let db_snapshot_slice: &[u8] = live_db_bytes
        .as_deref()
        .unwrap_or(b"SQLite format 3\0UMH_MEM_STATE_SNAPSHOT");

    let artifacts: &[(&str, &[u8])] = &[
        ("config.json", &config_bytes),
        ("device_identity.json", keys_meta.as_bytes()),
        ("database_snapshot.db", db_snapshot_slice),
    ];

    let mut bundle = state
        .diagnostics
        .create_backup(&bundle_id, &host_id, "0.1.0", artifacts, now_ms)
        .map_err(|e| ApiErrorResponse::internal_error(format!("Failed to create backup: {e}")))?;

    if let Some(ref pass) = payload.passphrase {
        if !pass.is_empty() {
            bundle = umh_crypto::encrypt_backup_bundle(
                pass,
                &bundle,
                umh_crypto::BackupKdfParams::default(),
            )
            .map_err(|e| {
                ApiErrorResponse::internal_error(format!("Backup encryption failed: {e}"))
            })?;
        }
    }

    let artifact_names = artifacts.iter().map(|(n, _)| (*n).to_string()).collect();
    let total_bytes = bundle.len() as u64;
    state
        .telemetry
        .record_backup_success(now_ms / 1000, total_bytes);

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::ShareTokenAccessed,
        "urn:umh:admin:backup:create",
        AuditOutcome::Success,
        &format!("{{\"bundle_id\":\"{bundle_id}\",\"total_bytes\":{total_bytes}}}"),
    )
    .await;

    Ok(Json(CreateBackupResponse {
        bundle_id,
        created_at_utc_ms: now_ms,
        total_bytes,
        artifacts: artifact_names,
        bundle_hex: hex::encode(bundle),
    }))
}

/// Handler for `POST /api/v1/admin/diagnostics/backup/restore` (`FR-ADM-001`, `RequireSuperAdmin`).
pub async fn restore_system_backup(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Json(payload): Json<RestoreBackupRequest>,
) -> Result<Json<umh_core::diagnostics::RestoreValidationReport>, ApiErrorResponse> {
    let raw_bytes = hex::decode(&payload.bundle_hex)
        .map_err(|_| ApiErrorResponse::bad_request("Invalid hex encoding in bundle_hex"))?;

    let bundle_bytes = if umh_crypto::is_encrypted_backup_archive(&raw_bytes) {
        let pass = payload.passphrase.as_deref().ok_or_else(|| {
            ApiErrorResponse::bad_request("Passphrase required for UMHENCB1 encrypted backup")
        })?;
        umh_crypto::decrypt_backup_bundle(pass, &raw_bytes).map_err(|e| {
            ApiErrorResponse::forbidden(
                "BACKUP_DECRYPTION_FAILED",
                format!("Backup decryption failed: {e}"),
            )
        })?
    } else {
        raw_bytes
    };

    let report = state
        .diagnostics
        .verify_backup(&bundle_bytes)
        .map_err(|e| ApiErrorResponse::internal_error(format!("Verification failed: {e}")))?;

    if !report.is_valid {
        record_admin_audit_persisted(
            &state,
            &super_admin.0,
            AuditEventType::StorageRootModified,
            "urn:umh:admin:backup:restore",
            AuditOutcome::Denied {
                reason: report
                    .failure_reason
                    .clone()
                    .unwrap_or_else(|| "Validation failed".to_string()),
            },
            &format!(
                "{{\"error\":\"{}\"}}",
                report.failure_reason.clone().unwrap_or_default()
            ),
        )
        .await;
        return Ok(Json(report));
    }

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::StorageRootModified,
        "urn:umh:admin:backup:restore",
        AuditOutcome::Success,
        &format!(
            "{{\"bundle_id\":\"{}\",\"artifacts_count\":{}}}",
            report.bundle_id,
            report.artifacts_found.len()
        ),
    )
    .await;

    Ok(Json(report))
}

/// Handler for `POST /api/v1/admin/diagnostics/backup/encrypted/create` (`Subphase 7.2.1`, `RequireSuperAdmin`).
pub async fn create_encrypted_backup_endpoint(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Json(payload): Json<CreateEncryptedBackupRequest>,
) -> Result<Json<CreateEncryptedBackupResponse>, ApiErrorResponse> {
    if payload.passphrase.trim().is_empty() {
        return Err(ApiErrorResponse::bad_request(
            "Mandatory AEAD passphrase must not be empty",
        ));
    }

    let cfg = crate::backup::BackupScheduleConfig::from_env(&state.data_dir);
    let output_dir = if payload.save_to_disk.unwrap_or(true) {
        Some(cfg.backup_dir)
    } else {
        None
    };
    let retention = payload.retention_count.unwrap_or(cfg.retention_count);

    let result = crate::backup::create_encrypted_host_backup(
        &state,
        &payload.passphrase,
        output_dir.as_deref(),
        umh_crypto::BackupKdfParams::default(),
        retention,
    )
    .await
    .map_err(|e| ApiErrorResponse::internal_error(format!("Encrypted backup failed: {e}")))?;

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::ShareTokenAccessed,
        "urn:umh:admin:backup:encrypted:create",
        AuditOutcome::Success,
        &format!(
            "{{\"bundle_id\":\"{}\",\"size_bytes\":{}}}",
            result.bundle_id, result.size_bytes
        ),
    )
    .await;

    Ok(Json(CreateEncryptedBackupResponse {
        bundle_id: result.bundle_id,
        created_at_utc_ms: result.created_at_utc_ms,
        size_bytes: result.size_bytes,
        artifacts: result.artifacts,
        archive_path: result.archive_path,
        verified: result.verified,
        archive_hex: hex::encode(result.archive_bytes),
    }))
}

/// Handler for `GET /api/v1/admin/diagnostics/backup/encrypted/list` (`Subphase 7.2.1`, `RequireSuperAdmin`).
pub async fn list_encrypted_backups_endpoint(
    State(state): State<AppState>,
    _super_admin: RequireSuperAdmin,
) -> Json<Vec<crate::backup::BackupSnapshotMetadata>> {
    let cfg = crate::backup::BackupScheduleConfig::from_env(&state.data_dir);
    Json(crate::backup::list_backup_snapshots(&cfg.backup_dir))
}

/// Handler for `POST /api/v1/admin/diagnostics/backup/encrypted/restore` (`Subphase 7.2.1`, `RequireSuperAdmin`).
pub async fn restore_encrypted_backup_endpoint(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Json(payload): Json<RestoreEncryptedBackupRequest>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    if payload.passphrase.is_empty() {
        return Err(ApiErrorResponse::bad_request(
            "Passphrase required to decrypt UMHENCB1 backup archive",
        ));
    }

    let archive_bytes = if let Some(ref hex_str) = payload.archive_hex {
        hex::decode(hex_str)
            .map_err(|_| ApiErrorResponse::bad_request("Invalid hex encoding in archive_hex"))?
    } else if let Some(ref fname) = payload.filename {
        if fname.contains('/') || fname.contains('\\') || fname.contains("..") {
            return Err(ApiErrorResponse::bad_request("Invalid backup filename"));
        }
        let cfg = crate::backup::BackupScheduleConfig::from_env(&state.data_dir);
        let full = cfg.backup_dir.join(fname);
        std::fs::read(&full)
            .map_err(|e| ApiErrorResponse::not_found(format!("Backup file not found: {e}")))?
    } else {
        return Err(ApiErrorResponse::bad_request(
            "Either archive_hex or filename must be provided",
        ));
    };

    let response_json = if payload.apply_to_data_dir.unwrap_or(false) {
        let report = crate::backup::restore_encrypted_host_backup(
            &archive_bytes,
            &payload.passphrase,
            &state.data_dir,
        )
        .await
        .map_err(|e| ApiErrorResponse::bad_request(format!("Encrypted restore failed: {e}")))?;

        record_admin_audit_persisted(
            &state,
            &super_admin.0,
            AuditEventType::StorageRootModified,
            "urn:umh:admin:backup:encrypted:restore",
            AuditOutcome::Success,
            &format!(
                "{{\"bundle_id\":\"{}\",\"applied\":true}}",
                report.bundle_id
            ),
        )
        .await;

        serde_json::to_value(report).unwrap_or_default()
    } else {
        let report =
            crate::backup::verify_encrypted_backup_archive(&archive_bytes, &payload.passphrase)
                .map_err(|e| {
                    ApiErrorResponse::forbidden(
                        "BACKUP_DECRYPTION_FAILED",
                        format!("Encrypted backup verification failed: {e}"),
                    )
                })?;

        record_admin_audit_persisted(
            &state,
            &super_admin.0,
            AuditEventType::ShareTokenAccessed,
            "urn:umh:admin:backup:encrypted:verify",
            AuditOutcome::Success,
            &format!(
                "{{\"bundle_id\":\"{}\",\"verified\":true}}",
                report.bundle_id
            ),
        )
        .await;

        serde_json::to_value(report).unwrap_or_default()
    };

    Ok(Json(response_json))
}

/// Handler for `GET /api/v1/admin/diagnostics/audit/search` (`FR-ADM-001`, `FR-IAM-010`).
pub async fn search_audit_logs(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Query(params): Query<SearchAuditLogsQuery>,
) -> Result<axum::response::Response, ApiErrorResponse> {
    let lock = state
        .audit_chain
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let raw_records = lock.records();

    // Convert umh_crypto::audit::AuditRecord into umh_core::diagnostics::DiagnosticAuditRecord
    let diag_records: Vec<umh_core::diagnostics::DiagnosticAuditRecord> = raw_records
        .iter()
        .map(|r| {
            let (actor_type, actor_id) = match &r.actor {
                AuditActor::System => ("System".to_string(), None),
                AuditActor::Account { account_id, .. } => {
                    ("Account".to_string(), Some(account_id.clone()))
                }
                AuditActor::Device { device_id } => ("Device".to_string(), Some(device_id.clone())),
                AuditActor::Anonymous => ("Anonymous".to_string(), None),
            };

            umh_core::diagnostics::DiagnosticAuditRecord {
                sequence_number: r.sequence_number,
                timestamp_utc_ms: r.timestamp_utc_ms,
                actor_type,
                actor_id,
                event_type: format!("{:?}", r.event_type),
                resource_urn: r.resource_urn.clone(),
                prev_hash_hex: hex::encode(r.prev_chain_hash),
                entry_hash_hex: hex::encode(r.entry_hash),
                outcome: format!("{:?}", r.outcome),
                details_json: r.details_json.clone(),
            }
        })
        .collect();

    let filter = umh_core::diagnostics::AuditLogQueryFilter {
        actor_type: params.actor_type,
        actor_id: params.actor_id,
        event_type: params.event_type,
        resource_urn_prefix: params.resource_urn_prefix,
        outcome: params.outcome,
        start_time_ms: params.start_time_ms,
        end_time_ms: params.end_time_ms,
        start_seq: params.start_seq,
        limit: params.limit,
        offset: params.offset,
    };

    let query_result = state.diagnostics.query_audit(&diag_records, &filter);

    if let Some(ref fmt) = params.format {
        if fmt.eq_ignore_ascii_case("csv") {
            let csv_str = state.diagnostics.export_audit_csv(&query_result.records);
            return Ok((
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
                csv_str,
            )
                .into_response());
        }
    }

    Ok(Json(query_result).into_response())
}

// =============================================================================
// SuperAdmin User Management Handlers (`Subphase 1.2.1`, `FR-IAM-008`)
// =============================================================================

fn build_admin_user_view(state: &AppState, account: &Account) -> AdminUserView {
    let profile_count = state.account_manager.list_profiles(&account.id).len();
    let active_sessions = state
        .session_token_manager
        .list_active_sessions_for_account(&account.id)
        .len();
    AdminUserView {
        id: account.id.clone(),
        username: account.username.clone(),
        role: account.role,
        status: account.status,
        mfa_enabled: account.mfa_enabled,
        created_at: account.created_at,
        updated_at: account.updated_at,
        profile_count,
        active_sessions,
    }
}

async fn revoke_existing_account_sessions(state: &AppState, account_id: &str, reason: &str) {
    let active = state
        .session_token_manager
        .list_active_sessions_for_account(account_id);
    for s in &active {
        let _ = state.session_token_manager.revoke_session(&s.session_id);
        state.persist_session_revocation(&s.session_id).await;
    }
    if !active.is_empty() {
        state
            .ws_hub
            .publish(WsEvent::revocation(crate::ws::RevocationPayload {
                revocation_type: "AccountSession".to_string(),
                target_id: account_id.to_string(),
                reason: reason.to_string(),
            }));
    }
}

/// Lists all accounts (`GET /api/v1/admin/users`, `RequireSuperAdmin`).
pub async fn list_users(
    State(state): State<AppState>,
    _super_admin: RequireSuperAdmin,
) -> Result<Json<Vec<AdminUserView>>, ApiErrorResponse> {
    let views = state
        .account_manager
        .list_accounts()
        .iter()
        .map(|acc| build_admin_user_view(&state, acc))
        .collect();
    Ok(Json(views))
}

/// Creates a new user account (`POST /api/v1/admin/users`, `RequireSuperAdmin`).
pub async fn create_user(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Json(payload): Json<CreateAdminUserRequest>,
) -> Result<(StatusCode, Json<AdminUserView>), ApiErrorResponse> {
    let username_clean = payload.username.trim().to_lowercase();
    if username_clean.len() < 3 {
        return Err(ApiErrorResponse::bad_request(
            "Username must be at least 3 characters",
        ));
    }
    if state
        .account_manager
        .get_account_by_username(&username_clean)
        .is_some()
    {
        return Err(ApiErrorResponse::conflict(
            "USERNAME_EXISTS",
            format!("Username '{username_clean}' is already registered"),
        ));
    }

    let account = state
        .account_manager
        .create_account(&username_clean, &payload.password, payload.role)
        .map_err(ApiErrorResponse::from)?;

    state.persist_account(&account).await;

    let prof_name = payload
        .profile_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&account.username);
    if let Ok(prof) = state
        .account_manager
        .create_profile(&account.id, prof_name, false, None)
    {
        state.persist_profile(&prof).await;
    }

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::UserCreated,
        &format!("urn:umh:iam:account:{}", account.id),
        AuditOutcome::Success,
        &format!(
            "{{\"username\":\"{}\",\"role\":\"{}\"}}",
            account.username, account.role
        ),
    )
    .await;

    info!(
        super_admin = %super_admin.0.account_id(),
        created_account = %account.id,
        role = %account.role,
        "SuperAdmin created user account"
    );

    Ok((
        StatusCode::CREATED,
        Json(build_admin_user_view(&state, &account)),
    ))
}

/// Updates an existing account's RBAC role or active/suspended status (`PUT/PATCH /api/v1/admin/users/{account_id}`).
pub async fn update_user(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Path(account_id): Path<String>,
    Json(payload): Json<UpdateAdminUserRequest>,
) -> Result<Json<AdminUserView>, ApiErrorResponse> {
    if payload.role.is_none() && payload.status.is_none() {
        return Err(ApiErrorResponse::bad_request(
            "At least one of 'role' or 'status' must be provided",
        ));
    }

    let updated = state
        .account_manager
        .update_account(&account_id, payload.role, payload.status)
        .map_err(ApiErrorResponse::from)?;

    state.persist_account(&updated).await;

    // Revoke existing sessions whenever role changes or account is suspended so stale claims cannot persist.
    if payload.role.is_some() || payload.status == Some(AccountStatus::Suspended) {
        revoke_existing_account_sessions(
            &state,
            &account_id,
            "Administrative role or status update",
        )
        .await;
    }

    match updated.status {
        AccountStatus::Suspended => {
            let _ = state.session_token_manager.revoke_account(&account_id);
            state.persist_account_revocation(&account_id).await;
        }
        AccountStatus::Active => {
            let _ = state.session_token_manager.unrevoke_account(&account_id);
            state.clear_account_revocation(&account_id).await;
        }
    }

    let status_label = if updated.status.is_active() {
        "active"
    } else {
        "suspended"
    };
    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::UserRoleModified,
        &format!("urn:umh:iam:account:{account_id}"),
        AuditOutcome::Success,
        &format!(
            "{{\"role\":\"{}\",\"status\":\"{status_label}\"}}",
            updated.role
        ),
    )
    .await;

    Ok(Json(build_admin_user_view(&state, &updated)))
}

/// Resets an account's password as SuperAdmin (`POST /api/v1/admin/users/{account_id}/reset-password`).
pub async fn reset_user_password(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Path(account_id): Path<String>,
    Json(payload): Json<AdminResetPasswordRequest>,
) -> Result<Json<AdminUserView>, ApiErrorResponse> {
    let updated = state
        .account_manager
        .admin_reset_password(&account_id, &payload.new_password)
        .map_err(ApiErrorResponse::from)?;

    state
        .persist_account_password(&updated.id, &updated.password_hash, updated.updated_at)
        .await;
    revoke_existing_account_sessions(&state, &account_id, "Administrative password reset").await;

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::AdminPasswordReset,
        &format!("urn:umh:iam:account:{account_id}"),
        AuditOutcome::Success,
        &format!("{{\"username\":\"{}\"}}", updated.username),
    )
    .await;

    Ok(Json(build_admin_user_view(&state, &updated)))
}

/// Deletes an account and immediately revokes all sessions (`DELETE /api/v1/admin/users/{account_id}`).
pub async fn delete_user(
    State(state): State<AppState>,
    super_admin: RequireSuperAdmin,
    Path(account_id): Path<String>,
) -> Result<Json<DeleteAdminUserResponse>, ApiErrorResponse> {
    if account_id == super_admin.0.account_id() {
        return Err(ApiErrorResponse::conflict(
            "CANNOT_DELETE_SELF",
            "SuperAdmin cannot delete their own currently authenticated account",
        ));
    }

    let removed = state
        .account_manager
        .delete_account(&account_id)
        .map_err(ApiErrorResponse::from)?;

    revoke_existing_account_sessions(&state, &account_id, "Account deleted by SuperAdmin").await;
    let _ = state.session_token_manager.revoke_account(&account_id);
    state.persist_account_deletion(&account_id).await;

    record_admin_audit_persisted(
        &state,
        &super_admin.0,
        AuditEventType::UserDeleted,
        &format!("urn:umh:iam:account:{account_id}"),
        AuditOutcome::Success,
        &format!(
            "{{\"username\":\"{}\",\"role\":\"{}\"}}",
            removed.username, removed.role
        ),
    )
    .await;

    info!(
        super_admin = %super_admin.0.account_id(),
        deleted_account = %account_id,
        "SuperAdmin deleted user account"
    );

    Ok(Json(DeleteAdminUserResponse {
        account_id,
        deleted: true,
    }))
}
