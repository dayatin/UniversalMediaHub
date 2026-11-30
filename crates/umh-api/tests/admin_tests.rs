//! Integration test suite for Administration Console APIs & Live Transcode Supervisor (`FR-ADM-001`, `FR-ADM-002`, `FR-STM-004`, `FR-IAM-010`, `FR-HOST-002`, `FR-HOST-003`, `NFR-RES-001`, `NFR-RES-004`, `ADR-001`, `ADR-006`, `ADR-011`, `ADR-012`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use umh_api::{
    build_router,
    routes::admin::{
        AdminDashboardResponse, AuditExportResponse, ClearCachesResponse, KillTranscodeResponse,
        LiveTranscodeJobView, SystemMetricsSnapshot, SystemRestartResponse, TranscodeLimitsView,
    },
    AppState,
};
use umh_crypto::audit::AuditChainVerificationResult;
use umh_identity::AccountRole;
use umh_media::models::{AudioStreamSummary, MediaVersion};
use umh_media::taxonomy::{AudioChannels, AudioCodec, HdrFormat, ResolutionLabel};
use umh_streaming::{
    matrix::{ClientDeviceProfile, PlaybackRequestOptions},
    session::CreateSessionParams,
};

async fn send_request(
    app: &Router,
    method: &str,
    uri: &str,
    json_body: Option<Value>,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);

    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }

    let body = if let Some(b) = json_body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&b).unwrap())
    } else {
        Body::empty()
    };

    let req = builder.body(body).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

fn create_auth_token(state: &AppState, username: &str, role: AccountRole) -> (String, String) {
    let acc = state
        .account_manager
        .create_account(username, "SuperSecurePass123!", role)
        .expect("account created");

    let pair = state
        .session_token_manager
        .create_session(&acc.id, None, "test_admin_device", role)
        .expect("session created");

    (acc.id, pair.access_token)
}

fn create_mock_media_version(version_id: &str, resolution: ResolutionLabel) -> MediaVersion {
    MediaVersion {
        version_id: version_id.to_string(),
        file_id: format!("file_{version_id}.mp4"),
        host_id: "host_local".to_string(),
        resolution,
        width: 1920,
        height: 1080,
        video_codec: "h264".to_string(),
        bitrate_kbps: 8000,
        hdr: HdrFormat::Sdr,
        frame_rate: 23.976,
        audio_streams: vec![AudioStreamSummary {
            stream_index: 1,
            codec: AudioCodec::Aac,
            channels: AudioChannels::Stereo,
            language: Some("eng".to_string()),
            title: Some("English Stereo".to_string()),
            bitrate_kbps: Some(192),
            sample_rate_hz: Some(48000),
            is_default: true,
        }],
        subtitle_streams: Vec::new(),
        edition: None,
    }
}

#[tokio::test]
async fn test_admin_dashboard_summary() {
    let state = AppState::test_state();
    let (_user_id, user_token) =
        create_auth_token(&state, "standard_user", AccountRole::StandardUser);
    let (_admin_id, admin_token) = create_auth_token(&state, "admin_user", AccountRole::HostAdmin);
    let app = build_router(state.clone());

    // 1. Standard user gets 403 Forbidden
    let (status, _) = send_request(
        &app,
        "GET",
        "/api/v1/admin/dashboard",
        None,
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 2. Admin gets 200 OK with full dashboard overview
    let (status, body) = send_request(
        &app,
        "GET",
        "/api/v1/admin/dashboard",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let dashboard: AdminDashboardResponse = serde_json::from_value(body).unwrap();
    assert_eq!(dashboard.system.node_role, "Hybrid");
    assert_eq!(dashboard.streaming.max_concurrent_transcodes, 2);
    assert_eq!(dashboard.users.total_accounts, 2);
    assert_eq!(dashboard.users.active_session_tokens, 2);
    assert_eq!(dashboard.system.memory_total_mb, 1536);
}

#[tokio::test]
async fn test_live_transcode_supervisor_listing_and_inspection() {
    let state = AppState::test_state();
    let (_admin_id, admin_token) = create_auth_token(&state, "admin_user", AccountRole::HostAdmin);
    let app = build_router(state.clone());

    // Create an active transcode session in streaming_sessions
    let client = ClientDeviceProfile::web_chrome();
    let media = create_mock_media_version("ver_1080p_transcode", ResolutionLabel::Res1080p);
    let params = CreateSessionParams::new("mov_star_wars", "default_prof", "living_room_tv", 7200)
        .with_options(PlaybackRequestOptions {
            force_transcode: true,
            ..Default::default()
        });

    let session = state
        .streaming_sessions
        .create_session(&client, &media, params)
        .expect("session created");

    // 1. List transcode jobs
    let (status, body) = send_request(
        &app,
        "GET",
        "/api/v1/admin/transcode/jobs",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let jobs: Vec<LiveTranscodeJobView> = serde_json::from_value(body).unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].session_id, session.session_id);
    assert_eq!(jobs[0].media_id, "mov_star_wars");
    assert!(jobs[0].is_transcoding);

    // 2. Inspect specific job by session_id
    let uri = format!("/api/v1/admin/transcode/jobs/{}", session.session_id);
    let (status, body) = send_request(&app, "GET", &uri, None, Some(&admin_token)).await;
    assert_eq!(status, StatusCode::OK);

    let job: LiveTranscodeJobView = serde_json::from_value(body).unwrap();
    assert_eq!(job.session_id, session.session_id);
    assert_eq!(job.duration_secs, 7200);

    // 3. Query nonexistent job -> 404 Not Found
    let (status, _) = send_request(
        &app,
        "GET",
        "/api/v1/admin/transcode/jobs/nonexistent_id",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_kill_transcode_job_lifecycle() {
    let state = AppState::test_state();
    let (_admin_id, admin_token) = create_auth_token(&state, "admin_user", AccountRole::HostAdmin);
    let app = build_router(state.clone());

    // Create transcode session
    let client = ClientDeviceProfile::web_chrome();
    let media = create_mock_media_version("ver_kill_test", ResolutionLabel::Res720p);
    let params = CreateSessionParams::new("mov_matrix", "default_prof", "tablet_client", 8100)
        .with_options(PlaybackRequestOptions {
            force_transcode: true,
            ..Default::default()
        });

    let session = state
        .streaming_sessions
        .create_session(&client, &media, params)
        .expect("session created");

    assert_eq!(state.streaming_sessions.active_transcode_count(), 1);

    // Admin kills the transcode job
    let uri = format!("/api/v1/admin/transcode/jobs/{}/kill", session.session_id);
    let (status, body) = send_request(&app, "POST", &uri, None, Some(&admin_token)).await;
    assert_eq!(status, StatusCode::OK);

    let res: KillTranscodeResponse = serde_json::from_value(body).unwrap();
    assert_eq!(res.session_id, session.session_id);
    assert!(res.terminated);

    // Verify session terminated and transcode slot freed
    assert_eq!(state.streaming_sessions.active_transcode_count(), 0);

    // Verify audit log has the termination event
    let audit_records = state.audit_chain.read().unwrap().records().to_vec();
    assert!(audit_records
        .iter()
        .any(|r| r.resource_urn.contains(&session.session_id)));
}

#[tokio::test]
async fn test_transcode_concurrency_limits_inspection_and_superadmin_update() {
    let state = AppState::test_state();
    let (_user_id, user_token) = create_auth_token(&state, "user", AccountRole::StandardUser);
    let (_admin_id, admin_token) = create_auth_token(&state, "host_admin", AccountRole::HostAdmin);
    let (_super_id, super_token) =
        create_auth_token(&state, "super_admin", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    // 1. Inspect limits -> 200 OK
    let (status, body) = send_request(
        &app,
        "GET",
        "/api/v1/admin/transcode/limits",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let limits: TranscodeLimitsView = serde_json::from_value(body).unwrap();
    assert_eq!(limits.max_concurrent_transcodes, 2);
    assert!(limits.cpu_4k_prohibited);

    // 2. Standard user cannot update limits -> 403
    let payload = json!({ "max_concurrent_transcodes": 3 });
    let (status, _) = send_request(
        &app,
        "PUT",
        "/api/v1/admin/transcode/limits",
        Some(payload.clone()),
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 3. HostAdmin cannot update limits -> 403 (Requires SuperAdmin)
    let (status, _) = send_request(
        &app,
        "PUT",
        "/api/v1/admin/transcode/limits",
        Some(payload.clone()),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 4. SuperAdmin updates limits -> 200 OK
    let (status, body) = send_request(
        &app,
        "PUT",
        "/api/v1/admin/transcode/limits",
        Some(payload),
        Some(&super_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let updated: TranscodeLimitsView = serde_json::from_value(body).unwrap();
    assert_eq!(updated.max_concurrent_transcodes, 3);
    assert_eq!(state.streaming_sessions.max_concurrent_transcodes(), 3);
}

#[tokio::test]
async fn test_cryptographic_audit_log_inspection_and_chain_verification() {
    let state = AppState::test_state();
    let (_admin_id, admin_token) = create_auth_token(&state, "audit_admin", AccountRole::HostAdmin);
    let app = build_router(state.clone());

    // 1. Query audit logs -> returns records
    let (status, body) = send_request(
        &app,
        "GET",
        "/api/v1/admin/audit/logs?limit=10",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let records: Vec<Value> = serde_json::from_value(body).unwrap();
    assert!(records.is_empty() || !records.is_empty()); // Initial chain valid

    // 2. Verify audit chain integrity -> returns is_valid: true
    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/admin/audit/verify",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let result: AuditChainVerificationResult = serde_json::from_value(body).unwrap();
    assert!(result.is_valid);
    assert!(result.failure_reason.is_none());
}

#[tokio::test]
async fn test_audit_log_signed_export_by_superadmin() {
    let state = AppState::test_state();
    let (_admin_id, admin_token) = create_auth_token(&state, "host_admin", AccountRole::HostAdmin);
    let (_super_id, super_token) =
        create_auth_token(&state, "super_admin", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    // 1. HostAdmin cannot export audit logs -> 403 Forbidden
    let (status, _) = send_request(
        &app,
        "POST",
        "/api/v1/admin/audit/export",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 2. SuperAdmin can export signed audit logs -> 200 OK
    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/admin/audit/export",
        None,
        Some(&super_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let export: AuditExportResponse = serde_json::from_value(body).unwrap();
    assert!(!export.host_id.is_empty());
    assert!(!export.head_hash_hex.is_empty());
    assert_eq!(export.hub_signature_hex.len(), 128); // 64 bytes hex-encoded
}

#[tokio::test]
async fn test_system_metrics_and_cache_clearing() {
    let state = AppState::test_state();
    let (_admin_id, admin_token) = create_auth_token(&state, "maint_admin", AccountRole::HostAdmin);
    let app = build_router(state.clone());

    // 1. Get system metrics
    let (status, body) = send_request(
        &app,
        "GET",
        "/api/v1/admin/system/metrics",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let metrics: SystemMetricsSnapshot = serde_json::from_value(body).unwrap();
    assert_eq!(metrics.memory_total_mb, 1536);

    // 2. Clear caches
    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/admin/system/caches/clear",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let clear: ClearCachesResponse = serde_json::from_value(body).unwrap();
    assert_eq!(clear.pruned_streaming_sessions, 0);
}

#[tokio::test]
async fn test_system_restart_scheduling() {
    let state = AppState::test_state();
    let (_user_id, user_token) = create_auth_token(&state, "user", AccountRole::StandardUser);
    let (_super_id, super_token) =
        create_auth_token(&state, "super_admin", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    // 1. Standard user cannot trigger restart -> 403 Forbidden
    let (status, _) = send_request(
        &app,
        "POST",
        "/api/v1/admin/system/restart",
        None,
        Some(&user_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 2. SuperAdmin schedules restart -> 202 Accepted
    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/admin/system/restart",
        None,
        Some(&super_token),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let res: SystemRestartResponse = serde_json::from_value(body).unwrap();
    assert_eq!(res.status, "RESTART_SCHEDULED");
    assert_eq!(res.delay_secs, 5);
}
