//! Integration tests for Visual Folder Browser, Remote Access Configurator, and Quick-Connect Onboarding.

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tower::ServiceExt;
use umh_api::{build_router, ApiServerConfig, AppState};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_identity::AccountRole;

struct TestTempDir {
    path: PathBuf,
}

impl TestTempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("umh_auto_test_{}", rand::random::<u64>()));
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TestTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

async fn setup_app() -> (axum::Router, String, String, TestTempDir) {
    let dir = TestTempDir::new();
    let kp = DeviceIdentityKeypair::generate();
    let state = AppState::new(ApiServerConfig::test_config(), kp, None).with_data_dir(dir.path());

    let admin = state
        .account_manager
        .create_account("admin", "AdminPass123!", AccountRole::SuperAdmin)
        .unwrap();
    let admin_tok = state
        .session_token_manager
        .create_session(&admin.id, None, "dev_admin", AccountRole::SuperAdmin)
        .unwrap()
        .access_token;

    let std_user = state
        .account_manager
        .create_account("viewer", "ViewerPass123!", AccountRole::StandardUser)
        .unwrap();
    let viewer_tok = state
        .session_token_manager
        .create_session(&std_user.id, None, "dev_viewer", AccountRole::StandardUser)
        .unwrap()
        .access_token;

    (build_router(state), admin_tok, viewer_tok, dir)
}

async fn read_json(resp: axum::response::Response) -> (StatusCode, Value) {
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

#[tokio::test]
async fn browse_host_lists_subfolders_and_enforces_admin_access() {
    let (app, admin_tok, viewer_tok, temp) = setup_app().await;
    let sub_ok = temp.path().join("Movies");
    std::fs::create_dir_all(&sub_ok).unwrap();

    // Standard user must be denied host directory browsing
    let deny_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/storage/browse-host")
                .header("Authorization", format!("Bearer {viewer_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(deny_resp.status(), StatusCode::FORBIDDEN);

    // Admin listing shortcuts without query succeeds
    let root_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/storage/browse-host")
                .header("Authorization", format!("Bearer {admin_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let (st, root_json) = read_json(root_resp).await;
    assert_eq!(st, StatusCode::OK);
    assert!(root_json["entries"].is_array());
    assert_eq!(root_json["can_enroll_current"], false);

    // Admin drilling into temp directory finds created "Movies" subfolder safely
    let path_str = temp.path().to_string_lossy().into_owned();
    let sub_resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!(
                    "/api/v1/storage/browse-host?path={}",
                    path_str.replace('\\', "/").replace(' ', "%20")
                ))
                .header("Authorization", format!("Bearer {admin_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let (st2, sub_json) = read_json(sub_resp).await;
    assert_eq!(st2, StatusCode::OK);
    assert_eq!(sub_json["can_enroll_current"], true);
    let entries = sub_json["entries"].as_array().unwrap();
    assert!(entries.iter().any(|e| e["name"] == "Movies"));
}

#[tokio::test]
async fn remote_access_saves_canonical_domain_and_quick_connect_claims_once() {
    let (app, admin_tok, _viewer_tok, dir) = setup_app().await;

    // 1. Admin configures canonical HTTPS domain
    let put_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/admin/remote-access")
                .header("Authorization", format!("Bearer {admin_tok}"))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    json!({
                        "public_url": "daya.tail393c57.ts.net/",
                        "preferred_mode": "tailscale"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let (st, put_json) = read_json(put_resp).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(put_json["canonical_url"], "https://daya.tail393c57.ts.net");
    assert!(dir.path().join("remote_access.json").exists());

    // Wildcard origins in allowed_web_origins MUST be rejected with 400 Bad Request
    let wildcard_put = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/v1/admin/remote-access")
                .header("Authorization", format!("Bearer {admin_tok}"))
                .header("Content-Type", "application/json")
                .body(Body::from(
                    json!({
                        "public_url": "https://daya.tail393c57.ts.net",
                        "allowed_web_origins": ["https://*.pages.dev"]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(wildcard_put.status(), StatusCode::BAD_REQUEST);

    // 2. Generate Quick-Connect link & code; verify canonical domain is embedded
    let qc_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/pairing/quick-connect")
                .header("Authorization", format!("Bearer {admin_tok}"))
                .header("Content-Type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    let (st2, qc_json) = read_json(qc_resp).await;
    assert_eq!(st2, StatusCode::CREATED);
    let code = qc_json["code"].as_str().unwrap().to_string();
    assert_eq!(code.len(), 9);
    assert_eq!(qc_json["hub_url"], "https://daya.tail393c57.ts.net");
    assert!(qc_json["connect_uri"]
        .as_str()
        .unwrap()
        .starts_with("umh://connect?url=https%3A%2F%2Fdaya.tail393c57.ts.net&code="));

    // 3. TV/Phone claims code (dash-insensitive) and receives JWT session tokens
    let raw_code_no_dash = code.replace('-', "").to_lowercase();
    let claim_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/pairing/quick-connect/claim")
                .header("Content-Type", "application/json")
                .body(Body::from(
                    json!({
                        "code": raw_code_no_dash,
                        "device_name": "Living Room TV"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    let (st3, claim_json) = read_json(claim_resp).await;
    assert_eq!(st3, StatusCode::OK);
    assert!(!claim_json["token_pair"]["access_token"]
        .as_str()
        .unwrap()
        .is_empty());

    // 4. Replay of the same single-use code is rejected
    let replay_resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/pairing/quick-connect/claim")
                .header("Content-Type", "application/json")
                .body(Body::from(json!({ "code": code }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay_resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn cloudflare_pages_and_custom_web_origins_are_permitted_by_cors() {
    use umh_api::routes::remote_access::{
        is_web_origin_permitted, is_web_origin_permitted_with_env, save_settings,
        RemoteAccessSettings,
    };

    // 1. Hardcoded wildcard *.pages.dev / *.workers.dev / * MUST NEVER be accepted implicitly
    assert!(!is_web_origin_permitted("https://evil.pages.dev", &[]));
    assert!(!is_web_origin_permitted(
        "https://universal-media-hub.pages.dev",
        &[]
    ));
    assert!(!is_web_origin_permitted(
        "https://universal-media-hub.dayatin.workers.dev",
        &[]
    ));
    assert!(!is_web_origin_permitted("https://evil.example.com", &[]));
    assert!(!is_web_origin_permitted("http://insecure.pages.dev", &[]));

    // Wildcards present in raw allowlist slices MUST also be ignored
    let wildcard_poisoned = vec![
        "*".to_string(),
        "https://*.pages.dev".to_string(),
        "https://*.myhub.net".to_string(),
        "https://umh.customdomain.org/".to_string(),
    ];
    assert!(is_web_origin_permitted(
        "https://umh.customdomain.org",
        &wildcard_poisoned
    ));
    assert!(!is_web_origin_permitted(
        "https://evil.pages.dev",
        &wildcard_poisoned
    ));
    assert!(!is_web_origin_permitted(
        "https://watch.myhub.net",
        &wildcard_poisoned
    ));
    assert!(!is_web_origin_permitted(
        "https://other.org",
        &wildcard_poisoned
    ));

    // 2. UMH_ALLOWED_WEB_ORIGINS env allowlist supports comma-separated exact origins only
    assert!(is_web_origin_permitted_with_env(
        "https://umh-dayatin.pages.dev",
        &[],
        Some("https://*.pages.dev, https://umh-dayatin.pages.dev/")
    ));
    assert!(!is_web_origin_permitted_with_env(
        "https://evil.pages.dev",
        &[],
        Some("https://*.pages.dev, https://umh-dayatin.pages.dev/")
    ));

    // 3. remote_access.json exact allowlist grants CORS + Private Network Access ONLY to the allowlisted origin,
    // while rejecting https://evil.pages.dev with neither ACAO nor Access-Control-Allow-Private-Network.
    let restricted_cfg = ApiServerConfig {
        cors_allowed_origins: vec!["http://localhost:8080".to_string()],
        ..ApiServerConfig::default()
    };
    let pna_dir = TestTempDir::new();
    save_settings(
        pna_dir.path(),
        &RemoteAccessSettings {
            public_url: Some("https://daya.tail393c57.ts.net".to_string()),
            preferred_mode: Some("tailscale".to_string()),
            allowed_web_origins: vec!["https://umh-dayatin.pages.dev".to_string()],
            updated_at_epoch_secs: 1,
        },
    )
    .unwrap();
    let pna_state = AppState::new(restricted_cfg, DeviceIdentityKeypair::generate(), None)
        .with_data_dir(pna_dir.path());
    let app = build_router(pna_state);
    let pna_allow = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/api/v1/system/ping")
                .header("Origin", "https://umh-dayatin.pages.dev")
                .header("Access-Control-Request-Method", "GET")
                .header("Access-Control-Request-Private-Network", "true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pna_allow.status(), StatusCode::OK);
    assert_eq!(
        pna_allow
            .headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("https://umh-dayatin.pages.dev")
    );
    assert_eq!(
        pna_allow
            .headers()
            .get("access-control-allow-private-network")
            .and_then(|v| v.to_str().ok()),
        Some("true")
    );

    for attacker in ["https://evil.pages.dev", "https://evil.example.com"] {
        let pna_deny = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/api/v1/system/ping")
                    .header("Origin", attacker)
                    .header("Access-Control-Request-Method", "GET")
                    .header("Access-Control-Request-Private-Network", "true")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(
            pna_deny
                .headers()
                .get("access-control-allow-origin")
                .is_none(),
            "Expected no ACAO header for {attacker}"
        );
        assert!(
            pna_deny
                .headers()
                .get("access-control-allow-private-network")
                .is_none(),
            "Expected no PNA header for {attacker}"
        );
    }
}
