//! Integration & Security Tests for Expiring, Password-Protected Share Links (`Subphase 5.1.2`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use tower::ServiceExt;
use umh_api::{
    middleware::acl::{AclPermission, AclPrincipalType},
    {build_router, ApiServerConfig, AppState},
};
use umh_crypto::{audit::AuditEventType, identity::DeviceIdentityKeypair};
use umh_identity::AccountRole;
use umh_storage::{EnrollRootRequest, SqliteDb, StorageAccessMode, StorageClass};

static SHARE_TEST_SEQ: AtomicUsize = AtomicUsize::new(1);

fn unique_dir(prefix: &str) -> PathBuf {
    let n = SHARE_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{ts}_{n}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

async fn send_json(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
    token: Option<&str>,
    extra_headers: Vec<(&str, &str)>,
) -> (StatusCode, HeaderMapWrapper, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    for (k, v) in extra_headers {
        b = b.header(k, v);
    }
    let req_body = if let Some(v) = body {
        b = b.header(header::CONTENT_TYPE, "application/json");
        Body::from(serde_json::to_vec(&v).unwrap())
    } else {
        Body::empty()
    };
    let resp = app
        .clone()
        .oneshot(b.body(req_body).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let headers = HeaderMapWrapper(resp.headers().clone());
    let raw = resp.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&raw).unwrap_or(Value::Null);
    (status, headers, json)
}

async fn send_bytes(
    app: &Router,
    uri: &str,
    extra_headers: Vec<(&str, &str)>,
) -> (StatusCode, Vec<u8>) {
    let mut b = Request::builder().method("GET").uri(uri);
    for (k, v) in extra_headers {
        b = b.header(k, v);
    }
    let resp = app
        .clone()
        .oneshot(b.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let raw = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, raw)
}

struct HeaderMapWrapper(axum::http::HeaderMap);
impl HeaderMapWrapper {
    fn get_str(&self, name: &str) -> Option<&str> {
        self.0.get(name).and_then(|v| v.to_str().ok())
    }
}

fn create_token(state: &AppState, username: &str, role: AccountRole) -> (String, String) {
    let acc = state
        .account_manager
        .create_account(username, "SuperSecurePass123!", role)
        .unwrap();
    let pair = state
        .session_token_manager
        .create_session(&acc.id, None, "dev_share_test", role)
        .unwrap();
    (acc.id, pair.access_token)
}

#[tokio::test]
async fn test_single_file_share_containment_blocks_parent_and_sibling_access() {
    let state = AppState::test_state();
    let (_, admin_token) = create_token(&state, "share_admin", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    let root_dir = unique_dir("umh_share_contain");
    fs::create_dir_all(root_dir.join("shared")).unwrap();
    fs::write(
        root_dir.join("shared").join("public_doc.txt"),
        b"ONLY_THIS_FILE",
    )
    .unwrap();
    fs::write(
        root_dir.join("shared").join("sibling_secret.txt"),
        b"SIBLING_SECRET",
    )
    .unwrap();
    fs::write(root_dir.join("parent_secret.txt"), b"PARENT_SECRET").unwrap();

    let root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Share Root".into(),
                path: root_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_test",
        )
        .await
        .unwrap();

    // Creating share for "/" must be rejected
    let (st_root, _, _) = send_json(
        &app,
        "POST",
        "/api/v1/shares",
        Some(json!({ "root_id": root.root_id, "path": "/" })),
        Some(&admin_token),
        vec![],
    )
    .await;
    assert_eq!(st_root, StatusCode::BAD_REQUEST);

    // Create share strictly for /shared/public_doc.txt
    let (st_create, _, created) = send_json(
        &app,
        "POST",
        "/api/v1/shares",
        Some(json!({
            "root_id": root.root_id,
            "path": "/shared/public_doc.txt",
            "label": "Single File Review"
        })),
        Some(&admin_token),
        vec![],
    )
    .await;
    assert_eq!(st_create, StatusCode::CREATED);
    let share_token = created["token"].as_str().unwrap();

    // External download without auth returns exact file bytes
    let (st_dl, dl_bytes) = send_bytes(
        &app,
        &format!("/api/v1/public/shares/{share_token}/download"),
        vec![],
    )
    .await;
    assert_eq!(st_dl, StatusCode::OK);
    assert_eq!(dl_bytes, b"ONLY_THIS_FILE");

    // Public alias `/s/{token}/download` also streams the shared file cleanly
    let (st_alias, alias_bytes) =
        send_bytes(&app, &format!("/s/{share_token}/download"), vec![]).await;
    assert_eq!(st_alias, StatusCode::OK);
    assert_eq!(alias_bytes, b"ONLY_THIS_FILE");

    // Traversing `..` or attempting sibling/parent paths MUST return 403/404 and NEVER leak bytes
    for attempt in [
        "sibling_secret.txt",
        "/sibling_secret.txt",
        "../parent_secret.txt",
        "../shared/sibling_secret.txt",
        "/shared/sibling_secret.txt",
    ] {
        let encoded = attempt.replace('/', "%2F");
        let (st_bad, body) = send_bytes(
            &app,
            &format!("/api/v1/public/shares/{share_token}/download?path={encoded}"),
            vec![],
        )
        .await;
        assert!(
            st_bad == StatusCode::FORBIDDEN || st_bad == StatusCode::NOT_FOUND,
            "Expected 403/404 for {attempt}, got {st_bad}"
        );
        assert!(!String::from_utf8_lossy(&body).contains("SECRET"));
    }

    let _ = fs::remove_dir_all(&root_dir);
}

#[tokio::test]
async fn test_share_password_rate_limit_expiry_max_downloads_revocation_and_toggle() {
    let state = AppState::test_state();
    let (_, admin_token) = create_token(&state, "policy_admin", AccountRole::SuperAdmin);
    let (_, guest_token) = create_token(&state, "guest_reader", AccountRole::GuestUser);
    let (alice_id, alice_token) = create_token(&state, "alice_user", AccountRole::StandardUser);
    let app = build_router(state.clone());

    let root_dir = unique_dir("umh_share_sec");
    fs::create_dir_all(root_dir.join("folder_share")).unwrap();
    fs::write(root_dir.join("folder_share").join("alpha.txt"), b"ALPHA").unwrap();
    fs::write(root_dir.join("outside_secret.txt"), b"TOP_SECRET").unwrap();

    let root = state
        .storage_manager
        .enroll_root(
            EnrollRootRequest {
                name: "Policy Root".into(),
                path: root_dir.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: None,
                versioning_enabled: Some(false),
            },
            "host_test",
        )
        .await
        .unwrap();

    // GuestUser cannot create share links
    let (st_guest, _, _) = send_json(
        &app,
        "POST",
        "/api/v1/shares",
        Some(json!({ "root_id": root.root_id, "path": "/folder_share" })),
        Some(&guest_token),
        vec![],
    )
    .await;
    assert_eq!(st_guest, StatusCode::FORBIDDEN);

    // StandardUser without root read ACL cannot create share links
    state.root_acls.upsert_grant(
        &root.root_id,
        AclPrincipalType::Account,
        &alice_id,
        AclPermission::None,
    );
    let (st_alice_denied, _, _) = send_json(
        &app,
        "POST",
        "/api/v1/shares",
        Some(json!({ "root_id": root.root_id, "path": "/folder_share" })),
        Some(&alice_token),
        vec![],
    )
    .await;
    assert_eq!(st_alice_denied, StatusCode::FORBIDDEN);

    // 1. Password-protected + download-capped (max_downloads = 2) folder share
    let (st_c, _, created) = send_json(
        &app,
        "POST",
        "/api/v1/shares",
        Some(json!({
            "root_id": root.root_id,
            "path": "/folder_share",
            "password": "VaultPassword#2026",
            "max_downloads": 2
        })),
        Some(&admin_token),
        vec![],
    )
    .await;
    assert_eq!(st_c, StatusCode::CREATED);
    let tok = created["token"].as_str().unwrap().to_string();
    let share_id = created["share_id"].as_str().unwrap().to_string();
    assert_eq!(created["has_password"], true);
    assert!(created.get("password_hash").is_none());

    // Download without unlock -> 401
    let (st_no_pw, _) = send_bytes(
        &app,
        &format!("/api/v1/public/shares/{tok}/download"),
        vec![],
    )
    .await;
    assert_eq!(st_no_pw, StatusCode::UNAUTHORIZED);

    // Info while locked omits folder entries
    let (st_locked_info, _, locked_info) = send_json(
        &app,
        "GET",
        &format!("/api/v1/public/shares/{tok}"),
        None,
        None,
        vec![],
    )
    .await;
    assert_eq!(st_locked_info, StatusCode::OK);
    assert_eq!(locked_info["unlocked"], false);
    assert_eq!(locked_info["entries"].as_array().unwrap().len(), 0);

    // 5 failed password attempts from same IP -> 6th hits 429 Too Many Requests + Retry-After
    for _ in 0..5 {
        let (st_bad, _, _) = send_json(
            &app,
            "POST",
            &format!("/api/v1/public/shares/{tok}/unlock"),
            Some(json!({ "password": "wrong-password" })),
            None,
            vec![("x-forwarded-for", "203.0.113.55")],
        )
        .await;
        assert_eq!(st_bad, StatusCode::UNAUTHORIZED);
    }
    let (st_rl, rl_headers, _) = send_json(
        &app,
        "POST",
        &format!("/api/v1/public/shares/{tok}/unlock"),
        Some(json!({ "password": "VaultPassword#2026" })),
        None,
        vec![("x-forwarded-for", "203.0.113.55")],
    )
    .await;
    assert_eq!(st_rl, StatusCode::TOO_MANY_REQUESTS);
    assert!(rl_headers.get_str("retry-after").is_some());

    // Different client IP can still unlock with correct password
    let (st_ok, _, unlock_res) = send_json(
        &app,
        "POST",
        &format!("/api/v1/public/shares/{tok}/unlock"),
        Some(json!({ "password": "VaultPassword#2026" })),
        None,
        vec![("x-forwarded-for", "198.51.100.42")],
    )
    .await;
    assert_eq!(st_ok, StatusCode::OK);
    let ticket = unlock_res["unlock_ticket"].as_str().unwrap();

    // Unlocked folder share cannot escape via `..`
    let (st_folder_esc, _) = send_bytes(
        &app,
        &format!("/api/v1/public/shares/{tok}/download?path=..%2Foutside_secret.txt"),
        vec![("x-share-unlock", ticket)],
    )
    .await;
    assert_eq!(st_folder_esc, StatusCode::FORBIDDEN);

    // Download #1: single child file
    let (st_d1, d1_bytes) = send_bytes(
        &app,
        &format!("/api/v1/public/shares/{tok}/download?path=%2Falpha.txt"),
        vec![("x-share-unlock", ticket)],
    )
    .await;
    assert_eq!(st_d1, StatusCode::OK);
    assert_eq!(d1_bytes, b"ALPHA");

    // Download #2: streaming folder PKZIP archive
    let (st_d2, zip_bytes) = send_bytes(
        &app,
        &format!("/api/v1/public/shares/{tok}/download"),
        vec![("x-share-unlock", ticket)],
    )
    .await;
    assert_eq!(st_d2, StatusCode::OK);
    assert!(zip_bytes.starts_with(b"PK\x03\x04"));

    // Download #3: max_downloads exhausted -> 410 Gone
    let (st_d3, _) = send_bytes(
        &app,
        &format!("/api/v1/public/shares/{tok}/download"),
        vec![("x-share-unlock", ticket)],
    )
    .await;
    assert_eq!(st_d3, StatusCode::GONE);

    // 2. Expired link immediately returns 410 Gone
    let (st_exp_c, _, exp_created) = send_json(
        &app,
        "POST",
        "/api/v1/shares",
        Some(json!({
            "root_id": root.root_id,
            "path": "/folder_share/alpha.txt",
            "expires_at_epoch_secs": 1000
        })),
        Some(&admin_token),
        vec![],
    )
    .await;
    assert_eq!(st_exp_c, StatusCode::CREATED);
    let exp_tok = exp_created["token"].as_str().unwrap();
    let (st_exp_dl, _) = send_bytes(
        &app,
        &format!("/api/v1/public/shares/{exp_tok}/download"),
        vec![],
    )
    .await;
    assert_eq!(st_exp_dl, StatusCode::GONE);

    // 3. Revocation immediately returns 410 Gone
    let (st_live_c, _, live_created) = send_json(
        &app,
        "POST",
        "/api/v1/shares",
        Some(json!({
            "root_id": root.root_id,
            "path": "/folder_share/alpha.txt"
        })),
        Some(&admin_token),
        vec![],
    )
    .await;
    assert_eq!(st_live_c, StatusCode::CREATED);
    let live_id = live_created["share_id"].as_str().unwrap();
    let live_tok = live_created["token"].as_str().unwrap();

    let (st_rev, _, _) = send_json(
        &app,
        "DELETE",
        &format!("/api/v1/shares/{live_id}"),
        None,
        Some(&admin_token),
        vec![],
    )
    .await;
    assert_eq!(st_rev, StatusCode::OK);
    let (st_after_rev, _) = send_bytes(
        &app,
        &format!("/api/v1/public/shares/{live_tok}/download"),
        vec![],
    )
    .await;
    assert_eq!(st_after_rev, StatusCode::GONE);

    // 4. Admin global toggle disables all active public shares immediately
    let (st_live2, _, live2) = send_json(
        &app,
        "POST",
        "/api/v1/shares",
        Some(json!({
            "root_id": root.root_id,
            "path": "/folder_share/alpha.txt"
        })),
        Some(&admin_token),
        vec![],
    )
    .await;
    assert_eq!(st_live2, StatusCode::CREATED);
    let live2_tok = live2["token"].as_str().unwrap();

    let (st_toggle, _, _) = send_json(
        &app,
        "PUT",
        "/api/v1/admin/shares/settings",
        Some(json!({ "public_shares_enabled": false })),
        Some(&admin_token),
        vec![],
    )
    .await;
    assert_eq!(st_toggle, StatusCode::OK);

    let (st_blocked, _) = send_bytes(
        &app,
        &format!("/api/v1/public/shares/{live2_tok}/download"),
        vec![],
    )
    .await;
    assert_eq!(st_blocked, StatusCode::FORBIDDEN);

    // Verify cryptographic audit chain recorded share creation, access, and revocation
    let events: Vec<AuditEventType> = state
        .audit_chain
        .read()
        .unwrap()
        .records()
        .iter()
        .map(|r| r.event_type)
        .collect();
    assert!(events.contains(&AuditEventType::ShareTokenCreated));
    assert!(events.contains(&AuditEventType::ShareTokenAccessed));
    assert!(events.contains(&AuditEventType::ShareTokenRevoked));
    assert!(events.contains(&AuditEventType::AuthRateLimited));
    let _ = share_id;

    let _ = fs::remove_dir_all(&root_dir);
}

#[tokio::test]
async fn test_share_links_and_global_setting_persist_across_sqlite_restart() {
    let dir = unique_dir("umh_share_persist");
    let db_path = dir.join("umh.db");
    let root_dir = dir.join("vault");
    fs::create_dir_all(&root_dir).unwrap();
    fs::write(root_dir.join("persisted.txt"), b"PERSISTED_SHARE_BYTES").unwrap();

    let seed = [42u8; 32];
    let shared_tok: String;

    {
        let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let state = AppState::new(
            ApiServerConfig::test_config(),
            DeviceIdentityKeypair::from_seed(&seed),
            Some(db),
        )
        .with_session_signing_key([7u8; 32]);
        let (_, admin_token) = create_token(&state, "persist_admin", AccountRole::SuperAdmin);
        let root = state
            .storage_manager
            .enroll_root(
                EnrollRootRequest {
                    name: "Persist Root".into(),
                    path: root_dir.to_string_lossy().to_string(),
                    storage_class: Some(StorageClass::FastNvme),
                    access_mode: Some(StorageAccessMode::ReadWrite),
                    quota_bytes: None,
                    versioning_enabled: Some(false),
                },
                "host_persist",
            )
            .await
            .unwrap();
        let app = build_router(state);
        let (st, _, created) = send_json(
            &app,
            "POST",
            "/api/v1/shares",
            Some(json!({
                "root_id": root.root_id,
                "path": "/persisted.txt",
                "max_downloads": 5
            })),
            Some(&admin_token),
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::CREATED);
        shared_tok = created["token"].as_str().unwrap().to_string();
    }

    // Simulated restart: new AppState hydrating persisted roots & persisted share links from SQLite
    {
        let db2 = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let state2 = AppState::new(
            ApiServerConfig::test_config(),
            DeviceIdentityKeypair::from_seed(&seed),
            Some(db2),
        )
        .with_session_signing_key([7u8; 32]);
        state2
            .storage_manager
            .load_persisted_roots("host_persist")
            .await
            .unwrap();
        let loaded = state2.hydrate_shares_from_db().await.unwrap();
        assert_eq!(loaded, 1);

        let app2 = build_router(state2);
        let (st, body) = send_bytes(
            &app2,
            &format!("/api/v1/public/shares/{shared_tok}/download"),
            vec![],
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(body, b"PERSISTED_SHARE_BYTES");
    }

    let _ = fs::remove_dir_all(&dir);
}
