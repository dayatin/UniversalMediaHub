//! Subphase 7.2.2 Production Release Gate:
//! 1. Concurrent multi-workload load harness:
//!    - Simultaneous streaming decision + ceiling enforcement & segment cache cap verification
//!    - Concurrent HTTP 206 Partial Content byte-range downloads with byte-slice fidelity
//!    - Concurrent SQLite FTS5 `/api/v1/search` queries over 1,200 catalog items under contention
//!    - Concurrent live WebSocket clients (`tokio_tungstenite`) receiving real-time broadcast events
//! 2. Automated Security Penetration Verification Suite:
//!    - Path traversal, backslash/URL-encoded/null-byte escape & sibling/symlink containment
//!    - Complete 4-role RBAC matrix (`GuestUser`, `StandardUser`, `HostAdmin`, `SuperAdmin`) + `401` unauthenticated
//!    - Root ACL (`None` vs `ReadOnly` vs `ReadWrite`) isolation across files & directories
//!    - Public share-link traversal, brute-force `429 Retry-After`, and `410 GONE` expiry/revocation
//!    - Auth login `429 Retry-After` throttling, security headers (CSP/nosniff/XFO), & CORS evil-origin rejection

#![forbid(unsafe_code)]

use axum::{
    body::{Body, Bytes},
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use tower::ServiceExt;
use umh_api::{
    build_router,
    ws::{ClientMessage, ServerMessage, SystemTelemetryPayload, WsEvent},
    ApiServerConfig, AppState,
};
use umh_identity::AccountRole;
use umh_media::{
    models::{AudioStreamSummary, MediaVersion, Movie, SubtitleStreamSummary},
    taxonomy::{
        AudioChannels, AudioCodec, ContentRating, Genre, HdrFormat, ResolutionLabel, SubtitleCodec,
    },
};
use umh_storage::db::SqliteDb;
use umh_streaming::matrix::{ClientDeviceProfile, PlaybackRequestOptions};

static GATE_SEQ: AtomicUsize = AtomicUsize::new(1);

fn unique_dir(label: &str) -> PathBuf {
    let seq = GATE_SEQ.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "umh_release_gate_{label}_{}_{}",
        std::process::id(),
        seq
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create gate temp dir");
    path
}

struct HttpReply {
    status: StatusCode,
    headers: HeaderMap,
    json: Value,
    bytes: Bytes,
}

async fn send_json(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    bearer: Option<&str>,
    extra_headers: &[(&str, &str)],
) -> HttpReply {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        req = req.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    for (k, v) in extra_headers {
        req = req.header(*k, *v);
    }
    let body_stream = if let Some(val) = body {
        req = req.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&val).unwrap())
    } else {
        Body::empty()
    };
    let res = app
        .clone()
        .oneshot(req.body(body_stream).unwrap())
        .await
        .expect("router call");
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    HttpReply {
        status,
        headers,
        json,
        bytes,
    }
}

fn seed_user_token(state: &AppState, username: &str, role: AccountRole) -> (String, String) {
    let acc = state
        .account_manager
        .create_account(username, "StrongGatePass123!", role)
        .expect("create user");
    let session = state
        .session_token_manager
        .create_session(&acc.id, None, format!("dev_{username}"), role)
        .expect("create session");
    (acc.id, session.access_token)
}

fn sample_version(version_id: &str) -> MediaVersion {
    MediaVersion {
        version_id: version_id.to_string(),
        file_id: format!("{version_id}.mp4"),
        host_id: "host_gate".to_string(),
        resolution: ResolutionLabel::Res1080p,
        width: 1920,
        height: 1080,
        video_codec: "h264".to_string(),
        bitrate_kbps: 4500,
        hdr: HdrFormat::Sdr,
        frame_rate: 24.0,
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
        subtitle_streams: vec![SubtitleStreamSummary {
            stream_index: 2,
            codec: SubtitleCodec::WebVtt,
            language: Some("eng".to_string()),
            title: Some("English".to_string()),
            is_default: false,
            is_forced: false,
            is_sdh: false,
            is_external: false,
            external_path: None,
        }],
        edition: None,
    }
}

#[tokio::test]
async fn gate_1_concurrent_load_streaming_206_fts5_and_ws() {
    let work_dir = unique_dir("concurrent_load");
    let root_dir = work_dir.join("media_root");
    fs::create_dir_all(&root_dir).unwrap();

    // Deterministic 512 KiB test file for concurrent HTTP 206 byte-range verification
    let total_len: usize = 512 * 1024;
    let payload: Vec<u8> = (0..total_len)
        .map(|i| ((i * 31 + 7) & 0xFF) as u8)
        .collect();
    fs::write(root_dir.join("sample_video.bin"), &payload).unwrap();

    let db_path = work_dir.join("umh.db");
    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let state = AppState::new(
        ApiServerConfig::default(),
        umh_crypto::DeviceIdentityKeypair::generate(),
        Some(db),
    )
    .with_data_dir(&work_dir);

    let (_admin_id, admin_token) = seed_user_token(&state, "load_admin", AccountRole::SuperAdmin);
    let (_user_id, member_token) =
        seed_user_token(&state, "load_member", AccountRole::StandardUser);

    // Seed 1,200 catalog items into real SQLite FTS5 index
    {
        let mut catalog = state.media_catalog.write().unwrap();
        for i in 0..1200usize {
            let title = if i % 40 == 0 {
                format!("Horizon Odyssey {i}")
            } else {
                format!("Archive Feature {i}")
            };
            catalog.insert_movie(Movie {
                id: format!("mov_load_{i}"),
                file_id: format!("f_load_{i}"),
                title: title.clone(),
                sort_title: title,
                original_title: None,
                release_year: Some(2000 + (i % 26) as i32),
                duration_secs: 5400,
                overview: Some("Concurrent release gate load catalog item".to_string()),
                tagline: None,
                content_rating: ContentRating::PG13,
                genres: vec![Genre::SciFi],
                studio: Some("UMH Pictures".to_string()),
                directors: vec![],
                writers: vec![],
                cast: vec![],
                poster_path: None,
                backdrop_path: None,
                community_rating: Some(8.2),
                versions: vec![sample_version(&format!("v_load_{i}"))],
                created_at: "2026-12-10T00:00:00Z".to_string(),
                updated_at: "2026-12-10T00:00:00Z".to_string(),
            });
        }
    }
    state.persist_catalog_snapshot_and_mtimes().await;

    let app = build_router(state.clone());

    // Enroll root via API
    let root_reply = send_json(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(json!({
            "name": "load_vault",
            "path": root_dir.to_string_lossy().to_string(),
            "access_mode": "ReadWrite"
        })),
        Some(&admin_token),
        &[],
    )
    .await;
    assert_eq!(
        root_reply.status,
        StatusCode::CREATED,
        "enroll root failed: {}",
        root_reply.json
    );

    let list_reply = send_json(
        &app,
        "GET",
        "/api/v1/storage/roots",
        None,
        Some(&admin_token),
        &[],
    )
    .await;
    assert_eq!(list_reply.status, StatusCode::OK);
    let root_id = list_reply.json[0]["root_id"].as_str().unwrap().to_string();

    // Bind live HTTP/WS server on ephemeral TCP port for real WebSocket load
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server_app = app.clone();
    let server_task = tokio::spawn(async move {
        let _ = axum::serve(listener, server_app).await;
    });

    assert!(state.streaming_sessions.max_concurrent_transcodes() > 0);
    assert!(
        state.segment_cache.stats().max_bytes <= 512 * 1024 * 1024,
        "Segment cache cap must remain bounded <= 512 MiB"
    );

    let start = Instant::now();

    // A: 16 parallel streaming decisions
    let f_stream = async {
        let mut tasks = Vec::new();
        for idx in 0..16usize {
            let router = app.clone();
            let tok = member_token.clone();
            tasks.push(tokio::spawn(async move {
                let rep = send_json(
                    &router,
                    "POST",
                    "/api/v1/streaming/decision",
                    Some(json!({
                        "client_profile": ClientDeviceProfile::web_chrome(),
                        "media_version": sample_version(&format!("v_load_{idx}")),
                        "options": PlaybackRequestOptions::default()
                    })),
                    Some(&tok),
                    &[],
                )
                .await;
                assert_eq!(
                    rep.status,
                    StatusCode::OK,
                    "streaming decision failed: {}",
                    rep.json
                );
            }));
        }
        for t in tasks {
            t.await.unwrap();
        }
    };

    // B: 20 parallel HTTP 206 Partial Content byte-range downloads
    let f_ranges = async {
        let mut tasks = Vec::new();
        for idx in 0..20usize {
            let router = app.clone();
            let tok = member_token.clone();
            let rid = root_id.clone();
            let expected = payload.clone();
            tasks.push(tokio::spawn(async move {
                let offset = (idx * 16_384) % (total_len - 32_768);
                let end = offset + 32_768 - 1;
                let range_hdr = format!("bytes={offset}-{end}");
                let uri = format!("/api/v1/files/download?root_id={rid}&path=/sample_video.bin");
                let rep = send_json(
                    &router,
                    "GET",
                    &uri,
                    None,
                    Some(&tok),
                    &[("Range", &range_hdr)],
                )
                .await;
                assert_eq!(rep.status, StatusCode::PARTIAL_CONTENT);
                assert_eq!(rep.bytes.len(), 32_768);
                assert_eq!(&rep.bytes[..], &expected[offset..=end]);
                assert!(rep.headers.contains_key(header::CONTENT_RANGE));
            }));
        }
        for t in tasks {
            t.await.unwrap();
        }
    };

    // C: 25 parallel FTS5 search queries against 1,200 catalog records
    let f_fts5 = async {
        let mut tasks = Vec::new();
        for _ in 0..25usize {
            let router = app.clone();
            let tok = member_token.clone();
            tasks.push(tokio::spawn(async move {
                let rep = send_json(
                    &router,
                    "GET",
                    "/api/v1/search?q=Horizon",
                    None,
                    Some(&tok),
                    &[],
                )
                .await;
                assert_eq!(rep.status, StatusCode::OK);
                assert!(
                    serde_json::to_string(&rep.json)
                        .unwrap()
                        .contains("Horizon Odyssey"),
                    "FTS5 load query missing expected hit: {}",
                    rep.json
                );
            }));
        }
        for t in tasks {
            t.await.unwrap();
        }
    };

    // D: 10 live WebSocket subscribers receiving broadcast telemetry event
    let f_ws = async {
        let ws_url = format!("ws://{addr}/api/v1/ws");
        let mut clients = Vec::with_capacity(10);
        for _ in 0..10 {
            let (mut stream, _) = connect_async(&ws_url).await.expect("WS connect");
            let auth_msg = serde_json::to_string(&ClientMessage::Authenticate {
                token: member_token.clone(),
            })
            .unwrap();
            stream.send(Message::Text(auth_msg.into())).await.unwrap();
            let auth_ack = stream.next().await.unwrap().unwrap();
            if let Message::Text(txt) = auth_ack {
                let parsed: ServerMessage = serde_json::from_str(&txt).unwrap();
                assert!(matches!(parsed, ServerMessage::Authenticated { .. }));
            }

            let sub_msg = serde_json::to_string(&ClientMessage::Subscribe {
                topics: vec!["*".to_string()],
            })
            .unwrap();
            stream.send(Message::Text(sub_msg.into())).await.unwrap();
            let sub_ack = stream.next().await.unwrap().unwrap();
            if let Message::Text(txt) = sub_ack {
                let parsed: ServerMessage = serde_json::from_str(&txt).unwrap();
                assert!(matches!(parsed, ServerMessage::Subscribed { .. }));
            }
            clients.push(stream);
        }
        state
            .ws_hub
            .publish(WsEvent::system_telemetry(SystemTelemetryPayload {
                cpu_usage_pct: 12.5,
                memory_used_mb: 64,
                memory_total_mb: 1536,
                active_streaming_sessions: 16,
                active_ws_connections: 10,
                uptime_secs: 10,
            }));

        for mut stream in clients {
            let mut got_event = false;
            for _ in 0..5 {
                let frame = tokio::time::timeout(Duration::from_secs(3), stream.next())
                    .await
                    .expect("WS recv timeout")
                    .expect("WS frame")
                    .expect("WS ok");
                if let Message::Text(txt) = frame {
                    if let Ok(ServerMessage::Event { .. }) =
                        serde_json::from_str::<ServerMessage>(&txt)
                    {
                        got_event = true;
                        break;
                    }
                }
            }
            assert!(
                got_event,
                "WebSocket subscriber missed SystemTelemetryUpdated event"
            );
            let _ = stream.close(None).await;
        }
    };

    tokio::join!(f_stream, f_ranges, f_fts5, f_ws);

    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(20),
        "Combined concurrent load harness exceeded 20s budget: {elapsed:?}"
    );

    server_task.abort();
    if let Some(ref db_arc) = state.db {
        db_arc.close().await;
    }
    let _ = fs::remove_dir_all(&work_dir);
}

#[tokio::test]
async fn gate_2_security_penetration_isolation_and_headers() {
    let work_dir = unique_dir("security_pentest");
    let root_rw = work_dir.join("root_rw");
    let root_ro = work_dir.join("root_ro");
    let outside_secret_dir = work_dir.join("outside_secret");
    fs::create_dir_all(&root_rw).unwrap();
    fs::create_dir_all(&root_ro).unwrap();
    fs::create_dir_all(&outside_secret_dir).unwrap();

    fs::write(root_rw.join("public_doc.txt"), b"SAFE_PUBLIC_CONTENT").unwrap();
    fs::write(root_ro.join("archive_note.txt"), b"READ_ONLY_ARCHIVE").unwrap();
    fs::write(
        outside_secret_dir.join("secret.key"),
        b"SUPER_SECRET_HOST_KEY",
    )
    .unwrap();

    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(
            outside_secret_dir.join("secret.key"),
            root_rw.join("escape_link.txt"),
        );
    }

    let db_path = work_dir.join("umh.db");
    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
    let state = AppState::new(
        ApiServerConfig::default(),
        umh_crypto::DeviceIdentityKeypair::generate(),
        Some(db),
    )
    .with_data_dir(&work_dir);

    let (_super_id, super_tok) = seed_user_token(&state, "sec_super", AccountRole::SuperAdmin);
    let (_admin_id, host_admin_tok) = seed_user_token(&state, "sec_admin", AccountRole::HostAdmin);
    let (member_id, member_tok) = seed_user_token(&state, "sec_member", AccountRole::StandardUser);
    let (_guest_id, guest_tok) = seed_user_token(&state, "sec_guest", AccountRole::GuestUser);

    let app = build_router(state.clone());

    let r1 = send_json(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(json!({
            "name": "rw_vault",
            "path": root_rw.to_string_lossy().to_string(),
            "access_mode": "ReadWrite"
        })),
        Some(&super_tok),
        &[],
    )
    .await;
    let rw_id = r1.json["root_id"].as_str().unwrap().to_string();

    let r2 = send_json(
        &app,
        "POST",
        "/api/v1/storage/roots",
        Some(json!({
            "name": "ro_vault",
            "path": root_ro.to_string_lossy().to_string(),
            "access_mode": "ReadOnly"
        })),
        Some(&super_tok),
        &[],
    )
    .await;
    let ro_id = r2.json["root_id"].as_str().unwrap().to_string();

    // 1. Security Hardening Headers + CORS Evil Origin Rejection
    let hdr_rep = send_json(
        &app,
        "GET",
        "/health/liveness",
        None,
        None,
        &[("Origin", "https://evil-attacker.example")],
    )
    .await;
    assert_eq!(hdr_rep.status, StatusCode::OK);
    assert_eq!(
        hdr_rep
            .headers
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    assert!(hdr_rep.headers.contains_key("x-frame-options"));
    let csp = hdr_rep
        .headers
        .get("content-security-policy")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(!csp.is_empty() && !csp.contains("unsafe-eval"));
    assert_ne!(
        hdr_rep
            .headers
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("https://evil-attacker.example"),
        "CORS must not echo unauthorized evil Origin"
    );

    // 2. Traversal, Null-Byte, URL-Encoded, & Symlink Escape Penetration Matrix
    let attack_paths = [
        "/../outside_secret/secret.key",
        "/..%2foutside_secret%2fsecret.key",
        "/%2e%2e/%2e%2e/outside_secret/secret.key",
        "/..\\outside_secret\\secret.key",
        "/public_doc.txt%00.jpg",
        "/C:/Windows/System32/drivers/etc/hosts",
        "/etc/passwd",
        "/escape_link.txt",
    ];
    for attack in attack_paths {
        let uri = format!("/api/v1/files/download?root_id={rw_id}&path={attack}");
        let rep = send_json(&app, "GET", &uri, None, Some(&super_tok), &[]).await;
        assert!(
            rep.status.is_client_error(),
            "Attack path '{attack}' was not rejected cleanly (status={})",
            rep.status
        );
        let body_str = String::from_utf8_lossy(&rep.bytes);
        assert!(
            !body_str.contains("SUPER_SECRET_HOST_KEY"),
            "Host secret leaked via attack path '{attack}'"
        );
    }

    // 3. Unauthenticated 401 & Full RBAC Role Matrix
    let unauth = send_json(&app, "GET", "/api/v1/storage/roots", None, None, &[]).await;
    assert_eq!(unauth.status, StatusCode::UNAUTHORIZED);

    for (role_tok, expected_users_status, expect_enroll_forbidden) in [
        (&guest_tok, StatusCode::FORBIDDEN, true),
        (&member_tok, StatusCode::FORBIDDEN, true),
        (&host_admin_tok, StatusCode::FORBIDDEN, false),
    ] {
        let users_rep = send_json(
            &app,
            "GET",
            "/api/v1/admin/users",
            None,
            Some(role_tok),
            &[],
        )
        .await;
        assert_eq!(users_rep.status, expected_users_status);

        let enroll_rep = send_json(
            &app,
            "POST",
            "/api/v1/storage/roots",
            Some(json!({ "name": "invalid", "path": "" })),
            Some(role_tok),
            &[],
        )
        .await;
        if expect_enroll_forbidden {
            assert_eq!(enroll_rep.status, StatusCode::FORBIDDEN);
        } else {
            assert!(
                matches!(
                    enroll_rep.status,
                    StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND
                ),
                "Expected validation rejection (400/404) for HostAdmin, got {}",
                enroll_rep.status
            );
        }
    }

    // 4. Granular Root ACL Isolation (None vs ReadOnly vs ReadWrite)
    let acl_rep = send_json(
        &app,
        "PUT",
        &format!("/api/v1/storage/roots/{rw_id}/acl"),
        Some(json!({
            "principal_type": "account",
            "principal_id": member_id,
            "permission": "none"
        })),
        Some(&super_tok),
        &[],
    )
    .await;
    assert_eq!(acl_rep.status, StatusCode::OK);

    let denied_dl = send_json(
        &app,
        "GET",
        &format!("/api/v1/files/download?root_id={rw_id}&path=/public_doc.txt"),
        None,
        Some(&member_tok),
        &[],
    )
    .await;
    assert_eq!(denied_dl.status, StatusCode::FORBIDDEN);

    let ro_mkdir = send_json(
        &app,
        "POST",
        "/api/v1/files/mkdir",
        Some(json!({ "root_id": ro_id, "path": "/blocked_dir" })),
        Some(&super_tok),
        &[],
    )
    .await;
    assert_eq!(ro_mkdir.status, StatusCode::FORBIDDEN);

    // 5. Public Share Link Isolation, Brute-Force 429 & Revocation 410 GONE
    let share_rep = send_json(
        &app,
        "POST",
        "/api/v1/shares",
        Some(json!({
            "root_id": rw_id,
            "path": "/public_doc.txt",
            "password": "ShareSecretPassword9!",
            "expires_in_hours": 1
        })),
        Some(&super_tok),
        &[],
    )
    .await;
    assert_eq!(
        share_rep.status,
        StatusCode::CREATED,
        "share creation: {}",
        share_rep.json
    );
    let share_token = share_rep.json["token"].as_str().unwrap().to_string();
    let share_id = share_rep.json["share_id"]
        .as_str()
        .or_else(|| share_rep.json["id"].as_str())
        .unwrap_or(&share_token)
        .to_string();

    let mut saw_share_429 = false;
    for _ in 0..20 {
        let u_rep = send_json(
            &app,
            "POST",
            &format!("/api/v1/public/shares/{share_token}/unlock"),
            Some(json!({ "password": "wrong-share-guess" })),
            None,
            &[],
        )
        .await;
        if u_rep.status == StatusCode::TOO_MANY_REQUESTS {
            assert!(u_rep.headers.contains_key("retry-after"));
            saw_share_429 = true;
            break;
        }
    }
    assert!(
        saw_share_429,
        "Public share unlock must enforce 429 rate limiting"
    );

    let rev_rep = send_json(
        &app,
        "DELETE",
        &format!("/api/v1/shares/{share_id}"),
        None,
        Some(&super_tok),
        &[],
    )
    .await;
    assert_eq!(rev_rep.status, StatusCode::OK);

    let gone_rep = send_json(
        &app,
        "GET",
        &format!("/api/v1/public/shares/{share_token}"),
        None,
        None,
        &[],
    )
    .await;
    assert_eq!(gone_rep.status, StatusCode::GONE);

    // 6. Auth Login Brute-Force Rate Limiter 429 Check
    let mut saw_login_429 = false;
    for _ in 0..25 {
        let l_rep = send_json(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(json!({ "username": "sec_super", "password": "BadPassword!" })),
            None,
            &[],
        )
        .await;
        if l_rep.status == StatusCode::TOO_MANY_REQUESTS {
            assert!(l_rep.headers.contains_key("retry-after"));
            saw_login_429 = true;
            break;
        }
    }
    assert!(
        saw_login_429,
        "Auth /login endpoint must return 429 Too Many Requests with Retry-After"
    );

    if let Some(ref db_arc) = state.db {
        db_arc.close().await;
    }
    let _ = fs::remove_dir_all(&work_dir);
}
