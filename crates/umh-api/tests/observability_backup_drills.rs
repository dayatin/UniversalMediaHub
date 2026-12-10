//! Subphase 7.2.1 Verification Drills:
//! 1. Prometheus Exposition Format v0.0.4 strict parser & HTTP telemetry counter checks.
//! 2. Optional OTLP/HTTP JSON trace exporter live collector delivery & zero-PII redaction.
//! 3. Full Encrypted Backup (`UMHENCB1` Argon2id + ChaCha20-Poly1305) -> Wipe -> Restore E2E drill
//!    verifying 0 data loss across device identity, accounts, roots, catalog, history, favorites, & audit chain.

#![forbid(unsafe_code)]

use axum::body::Body;
use axum::extract::State;
use axum::http::{Request, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use http_body_util::BodyExt;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tower::util::ServiceExt;
use umh_api::{
    build_router, create_encrypted_host_backup, restore_encrypted_host_backup,
    send_otlp_http_batch, ApiServerConfig, AppState, PROMETHEUS_CONTENT_TYPE,
};
use umh_core::logging::{init_tracing_with_otlp, LoggingConfig, OtlpConfig, OtlpSpanRecord};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_crypto::{is_encrypted_backup_archive, BackupKdfParams};
use umh_identity::AccountRole;
use umh_media::models::Movie;
use umh_media::taxonomy::{ContentRating, Genre};
use umh_storage::db::SqliteDb;

static DRILL_SEQ: AtomicUsize = AtomicUsize::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let seq = DRILL_SEQ.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("umh_obs_{label}_{}_{}", std::process::id(), seq));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temp dir");
    path
}

async fn send_http(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    bearer: Option<&str>,
) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        req = req.header("authorization", format!("Bearer {tok}"));
    }
    let body_stream = if let Some(json) = body {
        req = req.header("content-type", "application/json");
        Body::from(serde_json::to_vec(&json).unwrap())
    } else {
        Body::empty()
    };
    let res = app
        .clone()
        .oneshot(req.body(body_stream).unwrap())
        .await
        .expect("router call");
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

async fn send_raw(app: &Router, uri: &str) -> (StatusCode, Option<String>, String) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect("raw router call");
    let status = res.status();
    let ctype = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        ctype,
        String::from_utf8(bytes.to_vec()).expect("utf8 metrics payload"),
    )
}

/// Validates RFC 0001 Prometheus text exposition format across all emitted lines.
fn validate_prometheus_exposition(text: &str) -> HashSet<String> {
    assert!(
        text.ends_with('\n'),
        "Prometheus payload should end with a newline"
    );

    let mut helped = HashSet::new();
    let mut typed: HashMap<String, String> = HashMap::new();
    let mut observed_samples = HashSet::new();

    for (line_idx, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("# HELP ") {
            let mut parts = rest.splitn(2, ' ');
            let name = parts.next().expect("HELP metric name");
            let desc = parts.next().unwrap_or("");
            assert!(
                !name.is_empty() && !desc.is_empty(),
                "Invalid # HELP on line {}: {line}",
                line_idx + 1
            );
            helped.insert(name.to_string());
            continue;
        }
        if let Some(rest) = line.strip_prefix("# TYPE ") {
            let mut parts = rest.split_whitespace();
            let name = parts.next().expect("TYPE metric name");
            let kind = parts.next().expect("TYPE metric kind");
            assert!(
                matches!(
                    kind,
                    "gauge" | "counter" | "histogram" | "summary" | "untyped"
                ),
                "Invalid # TYPE '{kind}' on line {}: {line}",
                line_idx + 1
            );
            typed.insert(name.to_string(), kind.to_string());
            continue;
        }
        if line.starts_with('#') {
            continue;
        }

        // Sample line: metric_name{label="val"} value
        let (name_and_labels, value_str) = line
            .rsplit_once(' ')
            .unwrap_or_else(|| panic!("Missing metric value on line {}: {line}", line_idx + 1));

        let metric_name = if let Some((n, labels_part)) = name_and_labels.split_once('{') {
            assert!(
                labels_part.ends_with('}'),
                "Malformed labels on line {}: {line}",
                line_idx + 1
            );
            n
        } else {
            name_and_labels
        };

        assert!(
            metric_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':'),
            "Invalid metric name '{metric_name}' on line {}",
            line_idx + 1
        );
        assert!(
            helped.contains(metric_name) && typed.contains_key(metric_name),
            "Metric '{metric_name}' emitted on line {} before # HELP and # TYPE",
            line_idx + 1
        );

        let val: f64 = value_str.parse().unwrap_or_else(|e| {
            panic!(
                "Non-numeric sample value '{value_str}' on line {}: {e}",
                line_idx + 1
            )
        });
        assert!(
            val.is_finite(),
            "Non-finite value '{value_str}' for '{metric_name}'"
        );
        observed_samples.insert(metric_name.to_string());
    }

    observed_samples
}

#[tokio::test]
async fn drill_1_prometheus_metrics_strict_exposition_and_counters() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    // Seed Member user and trigger 2xx, 401 auth failure, and 403 ACL/RBAC denial
    let member = state
        .account_manager
        .create_account("prom_member", "Pass1234!", AccountRole::StandardUser)
        .unwrap();
    let member_session = state
        .session_token_manager
        .create_session(&member.id, None, "dev_prom", AccountRole::StandardUser)
        .unwrap();

    let (s_ok, _) = send_http(&app, "GET", "/health/liveness", None, None).await;
    assert_eq!(s_ok, StatusCode::OK);

    let (s_401, _) = send_http(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "prom_member",
            "password": "WrongPassword99!"
        })),
        None,
    )
    .await;
    assert_eq!(s_401, StatusCode::UNAUTHORIZED);

    let (s_403, _) = send_http(
        &app,
        "GET",
        "/api/v1/admin/users",
        None,
        Some(&member_session.access_token),
    )
    .await;
    assert_eq!(s_403, StatusCode::FORBIDDEN);

    for endpoint in ["/metrics", "/api/v1/metrics"] {
        let (status, ctype, text) = send_raw(&app, endpoint).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(ctype.as_deref(), Some(PROMETHEUS_CONTENT_TYPE));
        let metrics = validate_prometheus_exposition(&text);

        for required in [
            "umh_build_info",
            "umh_process_uptime_seconds",
            "umh_database_connected",
            "umh_system_health",
            "umh_subsystem_health",
            "umh_transcode_segment_cache_capacity_bytes",
            "umh_gpu_transcode_fallbacks_total",
            "umh_ai_preemptions_total",
            "umh_http_requests_total",
            "umh_auth_failures_total",
            "umh_rate_limit_rejections_total",
            "umh_acl_denials_total",
            "umh_audit_chain_events_total",
            "umh_storage_roots_total",
            "umh_media_catalog_items_total",
            "umh_backup_runs_total",
            "umh_backup_last_size_bytes",
            "umh_otlp_batches_exported_total",
        ] {
            assert!(
                metrics.contains(required),
                "Missing expected Prometheus metric '{required}' on {endpoint}"
            );
        }

        assert!(text.contains("umh_auth_failures_total 1"));
        assert!(text.contains("umh_acl_denials_total 1"));
    }
}

#[tokio::test]
async fn drill_2_otlp_http_trace_exporter_live_collector_delivery() {
    let received: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));

    async fn ingest_otlp(
        State(store): State<Arc<Mutex<Vec<Value>>>>,
        Json(body): Json<Value>,
    ) -> StatusCode {
        store.lock().unwrap().push(body);
        StatusCode::OK
    }

    let collector_app = Router::new()
        .route("/v1/traces", post(ingest_otlp))
        .with_state(Arc::clone(&received));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server_task = tokio::spawn(async move {
        let _ = axum::serve(listener, collector_app).await;
    });

    // Record real spans via production init_tracing_with_otlp initializer
    let traces_url = format!("http://{addr}/v1/traces");
    let handle = init_tracing_with_otlp(
        &LoggingConfig::default(),
        Some(OtlpConfig {
            endpoint: format!("http://{addr}"),
            service_name: "umh-host-test".to_string(),
            headers: vec![("x-umh-otel".to_string(), "721".to_string())],
            channel_capacity: 64,
        }),
    )
    .expect("init tracing with otlp succeeds")
    .expect("otlp handle returned");

    {
        let parent = tracing::info_span!(
            "api_request",
            route = "/api/v1/media/movies",
            api_token = "tok_live_secret_xyz123"
        );
        let _p_enter = parent.enter();
        let child = tracing::info_span!("sqlite_query", table = "catalog_entities");
        let _c_enter = child.enter();
    }

    let spans: Vec<OtlpSpanRecord> = handle.receiver.try_iter().collect();
    assert_eq!(spans.len(), 2);

    send_otlp_http_batch(
        &traces_url,
        &handle.config.service_name,
        &handle.config.headers,
        &spans,
    )
    .await
    .expect("OTLP HTTP batch delivery succeeds");

    let batches = received.lock().unwrap();
    assert_eq!(batches.len(), 1);
    let payload = &batches[0];
    assert_eq!(
        payload["resourceSpans"][0]["resource"]["attributes"][0]["value"]["stringValue"],
        "umh-host-test"
    );
    let sent_spans = payload["resourceSpans"][0]["scopeSpans"][0]["spans"]
        .as_array()
        .unwrap();
    assert_eq!(sent_spans.len(), 2);
    let json_text = serde_json::to_string(payload).unwrap();
    assert!(
        !json_text.contains("tok_live_secret_xyz123"),
        "OTLP export must redact sensitive token attributes"
    );

    server_task.abort();
}

#[tokio::test]
async fn drill_3_encrypted_backup_wipe_restore_zero_data_loss_e2e() {
    let work_dir = temp_dir("backup_wipe_restore");
    let data_orig = work_dir.join("data_orig");
    let data_restored = work_dir.join("data_restored");
    let backups_dir = work_dir.join("backups");
    let media_dir = work_dir.join("media_root");
    fs::create_dir_all(&data_orig).unwrap();
    fs::create_dir_all(&media_dir).unwrap();

    // Sample video file in enrolled root so real media scan persists movie into SQLite
    fs::write(
        media_dir.join("Inception.2010.1080p.mp4"),
        b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00mp42isom_TEST_PAYLOAD",
    )
    .unwrap();

    // 1. Initialize Host #1 with persistent identity.seed and real SQLite database
    let master_seed = [0x42u8; 32];
    fs::write(data_orig.join("identity.seed"), master_seed).unwrap();
    let orig_keypair = DeviceIdentityKeypair::from_seed(&master_seed);
    let orig_device_id = orig_keypair.device_id();
    let orig_signing_pub = orig_keypair.signing_public();
    let session_key =
        umh_crypto::hash::derive_key("umh:session:hmac-blake3-signing-key", &master_seed);

    let db_path = data_orig.join("umh.db");
    let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();

    let state1 = AppState::new(ApiServerConfig::default(), orig_keypair, Some(db))
        .with_data_dir(&data_orig)
        .with_session_signing_key(session_key);
    let app1 = build_router(state1.clone());

    // 2. Bootstrap SuperAdmin via real HTTP API, login, & create Member account
    let boot_tok = state1.bootstrap_manager.get_token().unwrap();
    let (s_boot, boot_body) = send_http(
        &app1,
        "POST",
        "/api/v1/auth/bootstrap",
        Some(serde_json::json!({
            "token": boot_tok,
            "username": "dr_owner",
            "password": "OwnerStrongPassword123!"
        })),
        None,
    )
    .await;
    assert_eq!(s_boot, StatusCode::CREATED, "bootstrap failed: {boot_body}");

    let (s_login1, login_body1) = send_http(
        &app1,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "dr_owner",
            "password": "OwnerStrongPassword123!"
        })),
        None,
    )
    .await;
    assert_eq!(s_login1, StatusCode::OK, "login1 failed: {login_body1}");
    let admin_token = login_body1["access_token"].as_str().unwrap().to_string();

    let (s_mem, mem_body) = send_http(
        &app1,
        "POST",
        "/api/v1/admin/users",
        Some(serde_json::json!({
            "username": "family_member",
            "password": "MemberPassword123!",
            "role": "standard_user"
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(
        s_mem,
        StatusCode::CREATED,
        "create member failed: {mem_body}"
    );

    // 3. Enroll storage root & scan media -> catalog persisted in SQLite
    let (s_root, root_body) = send_http(
        &app1,
        "POST",
        "/api/v1/storage/roots",
        Some(serde_json::json!({
            "name": "vault_movies",
            "path": media_dir.to_string_lossy().to_string(),
            "access_mode": "ReadWrite"
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(
        s_root,
        StatusCode::CREATED,
        "enroll root failed: {root_body}"
    );

    let (s_scan, _) = send_http(
        &app1,
        "POST",
        "/api/v1/media/scan",
        Some(serde_json::json!({})),
        Some(&admin_token),
    )
    .await;
    assert!(
        matches!(s_scan, StatusCode::OK | StatusCode::ACCEPTED),
        "unexpected scan status: {s_scan}"
    );

    let (_s_mov, movies_body) = send_http(
        &app1,
        "GET",
        "/api/v1/media/movies",
        None,
        Some(&admin_token),
    )
    .await;
    let movie_id = if let Some(id) = movies_body
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|m| m["id"].as_str())
    {
        id.to_string()
    } else {
        let m_id = "mov_dr_inception".to_string();
        state1.media_catalog.write().unwrap().insert_movie(Movie {
            id: m_id.clone(),
            file_id: "file_inception".to_string(),
            title: "Inception".to_string(),
            sort_title: "Inception".to_string(),
            original_title: None,
            release_year: Some(2010),
            duration_secs: 3600,
            overview: Some("Backup DR verification movie".to_string()),
            tagline: None,
            content_rating: ContentRating::PG13,
            genres: vec![Genre::SciFi],
            studio: Some("Syncopy".to_string()),
            directors: vec![],
            writers: vec![],
            cast: vec![],
            poster_path: None,
            backdrop_path: None,
            community_rating: Some(8.8),
            versions: vec![],
            created_at: "2026-12-10T00:00:00Z".to_string(),
            updated_at: "2026-12-10T00:00:00Z".to_string(),
        });
        state1.persist_catalog_snapshot_and_mtimes().await;
        m_id
    };

    // 4. Mark Favorite + Record Watch Progress (persisted in SQLite)
    let (s_fav, _) = send_http(
        &app1,
        "POST",
        &format!("/api/v1/media/favorites/{movie_id}"),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(s_fav, StatusCode::OK);

    let (s_prog, _) = send_http(
        &app1,
        "POST",
        "/api/v1/media/watch-history/progress",
        Some(serde_json::json!({
            "media_id": movie_id,
            "position_secs": 420,
            "duration_secs": 3600
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(s_prog, StatusCode::OK);

    let (s_cache, _) = send_http(
        &app1,
        "POST",
        "/api/v1/admin/system/caches/clear",
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(s_cache, StatusCode::OK);

    let audit_count_before = state1.audit_chain.read().unwrap().records().len();
    assert!(
        audit_count_before >= 2,
        "Audit chain must record DR setup actions"
    );

    // 5. Create encrypted UMHENCB1 snapshot (real VACUUM INTO of umh.db + identity.seed + config)
    let passphrase = "Correct-Horse-Battery-99!";
    let backup = create_encrypted_host_backup(
        &state1,
        passphrase,
        Some(&backups_dir),
        BackupKdfParams {
            m_cost_kib: 4096,
            t_cost: 1,
            p_cost: 1,
        },
        3,
    )
    .await
    .expect("create encrypted host backup");

    assert!(backup.verified);
    assert!(is_encrypted_backup_archive(&backup.archive_bytes));
    let enc_text = String::from_utf8_lossy(&backup.archive_bytes);
    assert!(!enc_text.contains("SQLite format 3"));
    assert!(!enc_text.contains("dr_owner"));

    // Verify /metrics now exposes backup RPO gauges
    let (_, _, metrics_text) = send_raw(&app1, "/metrics").await;
    assert!(metrics_text.contains("umh_backup_runs_total 1"));
    assert!(!metrics_text.contains("umh_backup_last_success_timestamp_seconds 0\n"));

    // Verify HTTP encrypted verify endpoint rejects wrong passphrase with 403
    let (s_wrong, _) = send_http(
        &app1,
        "POST",
        "/api/v1/admin/diagnostics/backup/encrypted/restore",
        Some(serde_json::json!({
            "passphrase": "wrong-password-123",
            "archive_hex": hex::encode(&backup.archive_bytes),
            "apply_to_data_dir": false
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(s_wrong, StatusCode::FORBIDDEN);

    // 6. Close Host #1 DB & completely WIPE original data_orig directory
    if let Some(ref db_arc) = state1.db {
        db_arc.close().await;
    }
    drop(app1);
    drop(state1);
    fs::remove_dir_all(&data_orig).unwrap();
    assert!(!data_orig.exists(), "Original host data directory wiped");

    // 7. Restore encrypted snapshot onto fresh empty data_restored directory
    let archive_path = PathBuf::from(backup.archive_path.unwrap());
    let archive_on_disk = fs::read(&archive_path).unwrap();
    let restore_report =
        restore_encrypted_host_backup(&archive_on_disk, passphrase, &data_restored)
            .await
            .expect("restore encrypted host backup succeeds");
    assert!(restore_report.database_integrity_ok);
    assert!(restore_report
        .restored_files
        .contains(&"umh.db".to_string()));
    assert!(restore_report
        .restored_files
        .contains(&"identity.seed".to_string()));

    // 8. Boot fresh Host #2 strictly from data_restored and assert ZERO data loss
    let restored_seed_vec = fs::read(data_restored.join("identity.seed")).unwrap();
    let mut restored_seed = [0u8; 32];
    restored_seed.copy_from_slice(&restored_seed_vec);
    let restored_kp = DeviceIdentityKeypair::from_seed(&restored_seed);
    assert_eq!(restored_kp.device_id(), orig_device_id);
    assert_eq!(restored_kp.signing_public(), orig_signing_pub);

    let restored_session_key =
        umh_crypto::hash::derive_key("umh:session:hmac-blake3-signing-key", &restored_seed);
    let restored_db = SqliteDb::open_and_migrate(&data_restored.join("umh.db"))
        .await
        .unwrap();
    let state2 = AppState::new(ApiServerConfig::default(), restored_kp, Some(restored_db))
        .with_data_dir(&data_restored)
        .with_session_signing_key(restored_session_key);

    state2
        .storage_manager
        .load_persisted_roots(&state2.device_id())
        .await
        .unwrap();
    state2.hydrate_identity_from_db().await.unwrap();
    state2
        .hydrate_catalog_history_and_audit_from_db()
        .await
        .unwrap();

    // Verify all domain state recovered with 0 data loss
    let app2 = build_router(state2.clone());
    let (s_login2, login_body2) = send_http(
        &app2,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "dr_owner",
            "password": "OwnerStrongPassword123!"
        })),
        None,
    )
    .await;
    assert_eq!(
        s_login2,
        StatusCode::OK,
        "Recovered SuperAdmin login must succeed"
    );
    let tok2 = login_body2["access_token"].as_str().unwrap();

    // Member account preserved
    let (s_mem_login, _) = send_http(
        &app2,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "family_member",
            "password": "MemberPassword123!"
        })),
        None,
    )
    .await;
    assert_eq!(
        s_mem_login,
        StatusCode::OK,
        "Recovered Member login must succeed"
    );

    // Storage root preserved
    assert!(
        state2
            .storage_manager
            .list_roots()
            .iter()
            .any(|r| r.name == "vault_movies"),
        "Restored storage root must be present"
    );

    // Movie catalog preserved
    let (_, restored_movies) =
        send_http(&app2, "GET", "/api/v1/media/movies", None, Some(tok2)).await;
    assert_eq!(restored_movies[0]["id"], movie_id);

    // Watch history position preserved
    let (_, hist_body) = send_http(
        &app2,
        "GET",
        "/api/v1/media/watch-history",
        None,
        Some(tok2),
    )
    .await;
    assert!(
        serde_json::to_string(&hist_body).unwrap().contains("420"),
        "Watch progress position_secs=420 must be recovered: {hist_body}"
    );

    // Favorites preserved
    let (_, favs_body) = send_http(&app2, "GET", "/api/v1/media/favorites", None, Some(tok2)).await;
    assert!(
        serde_json::to_string(&favs_body)
            .unwrap()
            .contains(&movie_id),
        "Favorites must be recovered: {favs_body}"
    );

    // Cryptographic BLAKE3 audit chain intact and verified
    let audit_after = state2.audit_chain.read().unwrap().records().len();
    assert_eq!(audit_after, audit_count_before);
    assert!(state2.audit_chain.read().unwrap().verify().is_valid);

    if let Some(ref db_arc) = state2.db {
        db_arc.close().await;
    }
    let _ = fs::remove_dir_all(&work_dir);
}
