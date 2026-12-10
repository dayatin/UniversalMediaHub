//! Integration test suite for Identity & Authentication REST API endpoints (`FR-IAM-001`..`004`, `FR-IAM-009`, `NFR-SEC-003`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;
use umh_api::{build_router, AppState};
use umh_identity::AccountRole;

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

#[tokio::test]
async fn test_first_run_bootstrap_flow() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    let bootstrap_token = state
        .bootstrap_manager
        .get_token()
        .expect("token generated");

    // 1. Invalid bootstrap token -> 401 Unauthorized
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/bootstrap",
        Some(serde_json::json!({
            "token": "invalid_wrong_token",
            "username": "admin",
            "password": "ValidPassword123!"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["error"]["code"], "INVALID_BOOTSTRAP_TOKEN");

    // 2. Weak password -> 400 Bad Request
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/bootstrap",
        Some(serde_json::json!({
            "token": bootstrap_token,
            "username": "admin",
            "password": "123"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err_body["error"]["code"], "PASSWORD_TOO_WEAK");

    // 3. Valid bootstrap redemption -> 201 Created
    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/bootstrap",
        Some(serde_json::json!({
            "token": bootstrap_token,
            "username": "superadmin",
            "password": "SuperSecurePassword2026!"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["account"]["username"], "superadmin");
    assert_eq!(body["account"]["role"], "super_admin");

    // 4. Subsequent bootstrap attempt -> 409 Conflict
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/bootstrap",
        Some(serde_json::json!({
            "token": bootstrap_token,
            "username": "hacker",
            "password": "AnotherPassword123!"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(err_body["error"]["code"], "BOOTSTRAP_ALREADY_COMPLETED");
}

#[tokio::test]
async fn test_login_and_me_endpoints() {
    let state = AppState::test_state();
    // Pre-create standard user account
    state
        .account_manager
        .create_account("alice", "AlicePassword123!", AccountRole::StandardUser)
        .expect("account created");

    let app = build_router(state);

    // 1. Invalid login password -> 401 Unauthorized
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "alice",
            "password": "WrongPassword123!"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["error"]["code"], "INVALID_CREDENTIALS");

    // 2. Valid login -> 200 OK + TokenPair
    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "alice",
            "password": "AlicePassword123!",
            "device_id": "dev_laptop_001"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let access_token = body["access_token"].as_str().expect("access_token exists");
    let _refresh_token = body["refresh_token"]
        .as_str()
        .expect("refresh_token exists");
    let session_id = body["session_id"].as_str().expect("session_id exists");
    assert_eq!(body["token_type"], "Bearer");
    assert_eq!(body["device_id"], "dev_laptop_001");
    assert_eq!(body["role"], "standard_user");

    // 3. GET /api/v1/auth/me without token -> 401 Unauthorized
    let (status, err_body) = send_request(&app, "GET", "/api/v1/auth/me", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["error"]["code"], "AUTHENTICATION_REQUIRED");

    // 4. GET /api/v1/auth/me with valid token -> 200 OK
    let (status, me_body) =
        send_request(&app, "GET", "/api/v1/auth/me", None, Some(access_token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me_body["account"]["username"], "alice");
    assert_eq!(me_body["device_id"], "dev_laptop_001");
    assert_eq!(me_body["session_id"], session_id);
}

#[tokio::test]
async fn test_refresh_token_rotation_and_reuse_defense() {
    let state = AppState::test_state();
    state
        .account_manager
        .create_account("bob", "BobPassword123!", AccountRole::StandardUser)
        .expect("bob created");

    let app = build_router(state);

    // Initial login
    let (_, login_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "bob",
            "password": "BobPassword123!",
            "device_id": "dev_phone_bob"
        })),
        None,
    )
    .await;

    let session_id = login_body["session_id"].as_str().unwrap();
    let initial_refresh_token = login_body["refresh_token"].as_str().unwrap();
    let initial_access_token = login_body["access_token"].as_str().unwrap();

    // 1. Refresh with wrong device binding -> 401 Unauthorized / DEVICE_MISMATCH
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/refresh",
        Some(serde_json::json!({
            "session_id": session_id,
            "refresh_token": initial_refresh_token,
            "device_id": "dev_hacker_tablet"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["error"]["code"], "DEVICE_MISMATCH");

    // 2. Legitimate refresh with correct device -> 200 OK
    let (status, refreshed_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/refresh",
        Some(serde_json::json!({
            "session_id": session_id,
            "refresh_token": initial_refresh_token,
            "device_id": "dev_phone_bob"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let new_access_token = refreshed_body["access_token"].as_str().unwrap();
    let new_refresh_token = refreshed_body["refresh_token"].as_str().unwrap();
    assert_ne!(new_access_token, initial_access_token);
    assert_ne!(new_refresh_token, initial_refresh_token);

    // 3. Replay attack: reusing initial_refresh_token triggers immediate session termination!
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/refresh",
        Some(serde_json::json!({
            "session_id": session_id,
            "refresh_token": initial_refresh_token,
            "device_id": "dev_phone_bob"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["error"]["code"], "REFRESH_TOKEN_REUSED");

    // 4. Verify that new_access_token was terminated as part of session family revocation
    let (status, _) =
        send_request(&app, "GET", "/api/v1/auth/me", None, Some(new_access_token)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn test_logout_and_instant_revocation_sla() {
    let state = AppState::test_state();
    state
        .account_manager
        .create_account("charlie", "CharliePass123!", AccountRole::StandardUser)
        .expect("charlie created");

    let app = build_router(state);

    let (_, login_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "charlie",
            "password": "CharliePass123!"
        })),
        None,
    )
    .await;

    let access_token = login_body["access_token"].as_str().unwrap();

    // Call /logout
    let (status, logout_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/logout",
        None,
        Some(access_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(logout_body["revoked"], true);

    // Subsequent call with the same token is rejected immediately (≤2s SLA)
    let (status, err_body) =
        send_request(&app, "GET", "/api/v1/auth/me", None, Some(access_token)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["error"]["code"], "TOKEN_REVOKED");
}

#[tokio::test]
async fn test_profile_switching_and_pin_protection() {
    let state = AppState::test_state();
    let acc = state
        .account_manager
        .create_account("dan", "DanPassword123!", AccountRole::StandardUser)
        .expect("dan created");

    // Create a kid profile (no PIN) and adult profile (with PIN "4321")
    let kids_prof = state
        .account_manager
        .create_profile(&acc.id, "Dan Kids", true, None)
        .expect("kids profile");
    let adult_prof = state
        .account_manager
        .create_profile(&acc.id, "Dan Private", false, Some("4321"))
        .expect("adult profile");

    let app = build_router(state);

    let (_, login_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "dan",
            "password": "DanPassword123!"
        })),
        None,
    )
    .await;

    let access_token = login_body["access_token"].as_str().unwrap();

    // 1. Switch to kids profile (no PIN needed)
    let (status, switch_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/profile/switch",
        Some(serde_json::json!({
            "profile_id": kids_prof.id
        })),
        Some(access_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(switch_body["profile_id"], kids_prof.id);
    let kids_token = switch_body["access_token"].as_str().unwrap();

    // Verify /me reflects active kids profile
    let (_, me_body) = send_request(&app, "GET", "/api/v1/auth/me", None, Some(kids_token)).await;
    assert_eq!(me_body["active_profile"]["name"], "Dan Kids");
    assert_eq!(me_body["active_profile"]["is_kids"], true);

    // 2. Switch to adult profile without PIN -> 401 PIN_REQUIRED
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/profile/switch",
        Some(serde_json::json!({
            "profile_id": adult_prof.id
        })),
        Some(kids_token),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["error"]["code"], "PIN_REQUIRED");

    // 3. Switch to adult profile with wrong PIN -> 401 INVALID_PIN
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/profile/switch",
        Some(serde_json::json!({
            "profile_id": adult_prof.id,
            "pin": "9999"
        })),
        Some(kids_token),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["error"]["code"], "INVALID_PIN");

    // 4. Switch to adult profile with correct PIN -> 200 OK
    let (status, switch_adult_body) = send_request(
        &app,
        "POST",
        "/api/v1/auth/profile/switch",
        Some(serde_json::json!({
            "profile_id": adult_prof.id,
            "pin": "4321"
        })),
        Some(kids_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(switch_adult_body["profile_id"], adult_prof.id);
}

#[tokio::test]
async fn test_active_sessions_and_revocation() {
    let state = AppState::test_state();
    state
        .account_manager
        .create_account("eva", "EvaPassword123!", AccountRole::StandardUser)
        .expect("eva created");

    let app = build_router(state);

    // Login from device 1
    let (_, dev1_login) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "eva",
            "password": "EvaPassword123!",
            "device_id": "dev_eva_phone"
        })),
        None,
    )
    .await;
    let dev1_token = dev1_login["access_token"].as_str().unwrap();
    let _dev1_session_id = dev1_login["session_id"].as_str().unwrap();

    // Login from device 2
    let (_, dev2_login) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "eva",
            "password": "EvaPassword123!",
            "device_id": "dev_eva_tv"
        })),
        None,
    )
    .await;
    let dev2_token = dev2_login["access_token"].as_str().unwrap();
    let dev2_session_id = dev2_login["session_id"].as_str().unwrap();

    // List active sessions
    let (status, sessions_list) =
        send_request(&app, "GET", "/api/v1/auth/sessions", None, Some(dev1_token)).await;
    assert_eq!(status, StatusCode::OK);
    let arr = sessions_list.as_array().unwrap();
    assert_eq!(arr.len(), 2);

    // Revoke device 2 session from device 1
    let (status, revoke_res) = send_request(
        &app,
        "POST",
        "/api/v1/auth/sessions/revoke",
        Some(serde_json::json!({
            "session_id": dev2_session_id
        })),
        Some(dev1_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(revoke_res["revoked"], true);

    // Device 2 is now rejected
    let (status, _) = send_request(&app, "GET", "/api/v1/auth/me", None, Some(dev2_token)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Device 1 remains active
    let (status, _) = send_request(&app, "GET", "/api/v1/auth/me", None, Some(dev1_token)).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn test_change_password_endpoint() {
    let state = AppState::test_state();
    state
        .account_manager
        .create_account("frank", "FrankOldPass123!", AccountRole::StandardUser)
        .expect("frank created");

    let app = build_router(state);

    let (_, login) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "frank",
            "password": "FrankOldPass123!"
        })),
        None,
    )
    .await;
    let token = login["access_token"].as_str().unwrap();

    // Change password with wrong current password -> 401
    let (status, _err) = send_request(
        &app,
        "POST",
        "/api/v1/auth/change-password",
        Some(serde_json::json!({
            "current_password": "WrongPassword!",
            "new_password": "FrankNewPassword456!"
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Change password with valid credentials -> 200 OK
    let (status, res) = send_request(
        &app,
        "POST",
        "/api/v1/auth/change-password",
        Some(serde_json::json!({
            "current_password": "FrankOldPass123!",
            "new_password": "FrankNewPassword456!"
        })),
        Some(token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(res["message"], "Password changed successfully");

    // Login with old password fails
    let (status, _) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "frank",
            "password": "FrankOldPass123!"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Login with new password succeeds
    let (status, new_login) = send_request(
        &app,
        "POST",
        "/api/v1/auth/login",
        Some(serde_json::json!({
            "username": "frank",
            "password": "FrankNewPassword456!"
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(new_login["account_id"], login["account_id"]);
}

#[tokio::test]
async fn test_identity_sessions_and_devices_persist_across_restarts() {
    use umh_api::config::ApiServerConfig;
    use umh_crypto::identity::DeviceIdentityKeypair;
    use umh_storage::db::SqliteDb;

    let temp_dir = std::env::temp_dir().join("umh_subphase_1_1_1_persistence_test");
    let _ = std::fs::remove_dir_all(&temp_dir);
    let _ = std::fs::create_dir_all(&temp_dir);
    let db_path = temp_dir.join("umh.db");

    let signing_key = [0x42u8; 32];
    let host_seed = [0x24u8; 32];

    let (session_id, refresh_token, device_id, revoked_access, enrolled_device_id);

    // Boot #1: Empty SQLite DB -> bootstrap -> login -> enroll device -> logout second session
    {
        let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let state = AppState::new(
            ApiServerConfig::test_config(),
            DeviceIdentityKeypair::from_seed(&host_seed),
            Some(db),
        )
        .with_session_signing_key(signing_key);
        let hydrated_count = state.hydrate_identity_from_db().await.unwrap();
        assert_eq!(hydrated_count, 0);
        let app = build_router(state.clone());

        let (_, boot_status) =
            send_request(&app, "GET", "/api/v1/auth/bootstrap/status", None, None).await;
        assert_eq!(boot_status["bootstrap_pending"], true);

        let token = state.bootstrap_manager.get_token().unwrap();
        let (status, boot_res) = send_request(
            &app,
            "POST",
            "/api/v1/auth/bootstrap",
            Some(serde_json::json!({
                "token": token,
                "username": "persist_admin",
                "password": "PersistPassword123!",
                "profile_name": "PrimaryOwner"
            })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(boot_res["account"]["username"], "persist_admin");

        // Primary session (kept active)
        let (status, login1) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(serde_json::json!({
                "username": "persist_admin",
                "password": "PersistPassword123!",
                "device_id": "dev-laptop-1"
            })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let access1 = login1["access_token"].as_str().unwrap().to_string();
        session_id = login1["session_id"].as_str().unwrap().to_string();
        refresh_token = login1["refresh_token"].as_str().unwrap().to_string();
        device_id = login1["device_id"].as_str().unwrap().to_string();

        // Secondary session (logged out & revoked before restart)
        let (status, login2) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(serde_json::json!({
                "username": "persist_admin",
                "password": "PersistPassword123!"
            })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        revoked_access = login2["access_token"].as_str().unwrap().to_string();
        let (status, _) = send_request(
            &app,
            "POST",
            "/api/v1/auth/logout",
            None,
            Some(&revoked_access),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        // Initiate and approve device pairing
        let dev_kp = DeviceIdentityKeypair::generate();
        let (status, chal) = send_request(
            &app,
            "POST",
            "/api/v1/pairing/challenges",
            Some(serde_json::json!({
                "device_signing_public": hex::encode(dev_kp.signing_public()),
                "device_agreement_public": hex::encode(dev_kp.agreement_public()),
                "device_name": "Living Room TV",
                "requested_role": "Client"
            })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let cid = chal["challenge_id"].as_str().unwrap();

        let (status, ticket) = send_request(
            &app,
            "POST",
            &format!("/api/v1/pairing/challenges/{cid}/approve"),
            Some(serde_json::json!({
                "assigned_role": "Client",
                "granted_root_ids": ["root-alpha"]
            })),
            Some(&access1),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        enrolled_device_id = ticket["device_id"].as_str().unwrap().to_string();
    }

    // Boot #2: Fresh AppState on same SQLite DB -> verify accounts, profiles, sessions, devices & revocations survive
    let refreshed_access;
    {
        let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let state = AppState::new(
            ApiServerConfig::test_config(),
            DeviceIdentityKeypair::from_seed(&host_seed),
            Some(db),
        )
        .with_session_signing_key(signing_key);
        let hydrated_count = state.hydrate_identity_from_db().await.unwrap();
        assert_eq!(hydrated_count, 1);
        assert!(!state.bootstrap_manager.is_pending());
        let app = build_router(state);

        let (_, boot_status) =
            send_request(&app, "GET", "/api/v1/auth/bootstrap/status", None, None).await;
        assert_eq!(boot_status["bootstrap_pending"], false);

        // Existing credentials work immediately
        let (status, re_login) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(serde_json::json!({
                "username": "persist_admin",
                "password": "PersistPassword123!"
            })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let re_access = re_login["access_token"].as_str().unwrap().to_string();

        // Profile hydrated under account
        let (status, me_res) =
            send_request(&app, "GET", "/api/v1/auth/me", None, Some(&re_access)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(me_res["profiles"][0]["name"], "PrimaryOwner");

        // Pre-reboot refresh token rotates cleanly
        let (status, ref_res) = send_request(
            &app,
            "POST",
            "/api/v1/auth/refresh",
            Some(serde_json::json!({
                "session_id": session_id,
                "refresh_token": refresh_token,
                "device_id": device_id
            })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        refreshed_access = ref_res["access_token"].as_str().unwrap().to_string();

        // Pre-reboot logged-out session stays revoked across restart
        let (status, _) =
            send_request(&app, "GET", "/api/v1/auth/me", None, Some(&revoked_access)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        // Enrolled device survived restart -> revoke it now
        let (status, devs) = send_request(
            &app,
            "GET",
            "/api/v1/devices",
            None,
            Some(&refreshed_access),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(devs["total_count"], 1);
        assert_eq!(devs["devices"][0]["device_id"], enrolled_device_id);
        assert_eq!(devs["devices"][0]["granted_root_ids"][0], "root-alpha");

        let (status, _) = send_request(
            &app,
            "DELETE",
            &format!("/api/v1/devices/{enrolled_device_id}"),
            None,
            Some(&refreshed_access),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        // Change password and verify persistence on Boot #3
        let (status, _) = send_request(
            &app,
            "POST",
            "/api/v1/auth/change-password",
            Some(serde_json::json!({
                "current_password": "PersistPassword123!",
                "new_password": "PersistPassword456!"
            })),
            Some(&refreshed_access),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    // Boot #3: Confirm password change and device revocation both persisted
    {
        let db = SqliteDb::open_and_migrate(&db_path).await.unwrap();
        let state = AppState::new(
            ApiServerConfig::test_config(),
            DeviceIdentityKeypair::from_seed(&host_seed),
            Some(db),
        )
        .with_session_signing_key(signing_key);
        let _ = state.hydrate_identity_from_db().await.unwrap();
        let app = build_router(state);

        let (status, _) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(serde_json::json!({
                "username": "persist_admin",
                "password": "PersistPassword123!"
            })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        let (status, new_login) = send_request(
            &app,
            "POST",
            "/api/v1/auth/login",
            Some(serde_json::json!({
                "username": "persist_admin",
                "password": "PersistPassword456!"
            })),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let access = new_login["access_token"].as_str().unwrap();

        let (status, devs) = send_request(&app, "GET", "/api/v1/devices", None, Some(access)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(devs["devices"][0]["is_revoked"], true);
    }

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[tokio::test]
async fn test_rate_limiting_login_bootstrap_and_pairing_with_retry_after() {
    let state = AppState::test_state();
    let _ = state
        .account_manager
        .create_account("alice", "AliceValidPass123!", AccountRole::StandardUser)
        .unwrap();
    let app = build_router(state.clone());

    // 1. Send 10 failed login attempts from IP 198.51.100.10 against "alice" -> all 401
    for i in 0..10 {
        let req = Request::builder()
            .method("POST")
            .uri("/api/v1/auth/login")
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-forwarded-for", "198.51.100.10")
            .body(Body::from(
                serde_json::to_vec(&serde_json::json!({
                    "username": "alice",
                    "password": format!("WrongPass{i}!")
                }))
                .unwrap(),
            ))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    // 2. 11th attempt must return 429 Too Many Requests with Retry-After header
    let req_11 = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", "198.51.100.10")
        .body(Body::from(
            serde_json::to_vec(&serde_json::json!({
                "username": "alice",
                "password": "AliceValidPass123!"
            }))
            .unwrap(),
        ))
        .unwrap();
    let res_11 = app.clone().oneshot(req_11).await.unwrap();
    assert_eq!(res_11.status(), StatusCode::TOO_MANY_REQUESTS);
    let retry_after = res_11
        .headers()
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .expect("Retry-After header required on 429 response");
    assert!(retry_after >= 1);
    let body_bytes = res_11.into_body().collect().await.unwrap().to_bytes();
    let body_json: Value = serde_json::from_slice(&body_bytes).unwrap();
    assert_eq!(body_json["error"]["code"], "RATE_LIMITED");

    // Account bucket also protects "alice" even if client rotates IP
    let req_rotated = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", "198.51.100.99")
        .body(Body::from(
            serde_json::to_vec(&serde_json::json!({
                "username": "alice",
                "password": "AliceValidPass123!"
            }))
            .unwrap(),
        ))
        .unwrap();
    let res_rotated = app.clone().oneshot(req_rotated).await.unwrap();
    assert_eq!(res_rotated.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(res_rotated.headers().contains_key(header::RETRY_AFTER));

    // 3. Bootstrap rate limit (>10 attempts/min on same IP triggers 429 + Retry-After)
    for _ in 0..10 {
        let req = Request::builder()
            .method("POST")
            .uri("/api/v1/auth/bootstrap")
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-forwarded-for", "203.0.113.5")
            .body(Body::from(
                serde_json::to_vec(&serde_json::json!({
                    "token": "bad_token",
                    "username": "admin",
                    "password": "ValidPassword123!"
                }))
                .unwrap(),
            ))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }
    let req_boot_11 = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/bootstrap")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", "203.0.113.5")
        .body(Body::from(
            serde_json::to_vec(&serde_json::json!({
                "token": "bad_token",
                "username": "admin",
                "password": "ValidPassword123!"
            }))
            .unwrap(),
        ))
        .unwrap();
    let res_boot_11 = app.clone().oneshot(req_boot_11).await.unwrap();
    assert_eq!(res_boot_11.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(res_boot_11.headers().contains_key(header::RETRY_AFTER));

    // 4. Pairing challenge rate limit (>20 attempts/min on same IP triggers 429 + Retry-After)
    for _ in 0..20 {
        let req = Request::builder()
            .method("POST")
            .uri("/api/v1/pairing/challenges")
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-forwarded-for", "203.0.113.77")
            .body(Body::from(
                serde_json::to_vec(&serde_json::json!({
                    "device_signing_public": "00",
                    "device_agreement_public": "00",
                    "device_name": "FloodClient",
                    "requested_role": "Client"
                }))
                .unwrap(),
            ))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }
    let req_pair_21 = Request::builder()
        .method("POST")
        .uri("/api/v1/pairing/challenges")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", "203.0.113.77")
        .body(Body::from(
            serde_json::to_vec(&serde_json::json!({
                "device_signing_public": "00",
                "device_agreement_public": "00",
                "device_name": "FloodClient",
                "requested_role": "Client"
            }))
            .unwrap(),
        ))
        .unwrap();
    let res_pair_21 = app.clone().oneshot(req_pair_21).await.unwrap();
    assert_eq!(res_pair_21.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(res_pair_21.headers().contains_key(header::RETRY_AFTER));

    // Confirm BLAKE3 audit chain captured AuthRateLimited events
    let lock = state.audit_chain.read().unwrap();
    assert!(lock
        .records()
        .iter()
        .any(|r| format!("{:?}", r.event_type) == "AuthRateLimited"));
}
