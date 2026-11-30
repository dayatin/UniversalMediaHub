//! Integration test suite for Cryptographic Pairing Protocol & Device Enrollment endpoints (`FR-IAM-001`, `FR-IAM-002`, `FR-IAM-005`, `FR-IAM-006`, `FR-IAM-008`, `NFR-SEC-001`, `NFR-SEC-002`, `NFR-SEC-003`, `ADR-004`).

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use umh_api::{build_router, AppState};
use umh_crypto::{identity::DeviceIdentityKeypair, pairing::EnrollmentTicket};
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

#[tokio::test]
async fn test_pairing_challenge_initiation_and_qr() {
    let state = AppState::test_state();
    let app = build_router(state.clone());

    let client_keypair = DeviceIdentityKeypair::generate();
    let signing_hex = hex::encode(client_keypair.signing_public());
    let agreement_hex = hex::encode(client_keypair.agreement_public());

    // 1. Unpaired client initiates challenge
    let init_payload = json!({
        "device_signing_public": signing_hex,
        "device_agreement_public": agreement_hex,
        "device_name": "Living Room Apple TV",
        "requested_role": "Client",
    });

    let (status, body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/challenges",
        Some(init_payload),
        None,
    )
    .await;

    assert_eq!(status, StatusCode::CREATED);
    let challenge_id = body["challenge_id"].as_str().expect("challenge_id");
    let short_code = body["short_code"].as_str().expect("short_code");
    assert_eq!(short_code.len(), 9); // XXXX-XXXX (8 alphanumeric + 1 hyphen)
    assert!(short_code.contains('-'));

    assert_eq!(
        body["device_fingerprint"],
        client_keypair.visual_fingerprint()
    );
    assert_eq!(
        body["hub_fingerprint"],
        state.device_keypair.visual_fingerprint()
    );
    assert_eq!(body["remaining_secs"], 300);

    // 2. Query QR payload
    let (status, qr_body) = send_request(
        &app,
        "GET",
        &format!("/api/v1/pairing/challenges/{challenge_id}/qr"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let qr_payload = qr_body["qr_payload"].as_str().unwrap();
    assert!(qr_payload.starts_with("umh://pair?hub="));
    assert!(qr_payload.contains(challenge_id));

    // 3. Poll challenge status (initially PendingApproval)
    let (status, poll_body) = send_request(
        &app,
        "GET",
        &format!("/api/v1/pairing/challenges/{challenge_id}/status"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(poll_body["state"], "PendingApproval");
    assert_eq!(poll_body["is_approved"], false);
    assert_eq!(poll_body["ticket"], Value::Null);
}

#[tokio::test]
async fn test_short_code_verification_and_3_strike_lockout() {
    let state = AppState::test_state();
    let (_, admin_token) = create_auth_token(&state, "admin_verifier", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    let client_keypair = DeviceIdentityKeypair::generate();
    let (status, init_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/challenges",
        Some(json!({
            "device_signing_public": hex::encode(client_keypair.signing_public()),
            "device_agreement_public": hex::encode(client_keypair.agreement_public()),
            "device_name": "Testing TV",
            "requested_role": "Client",
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let challenge_id = init_body["challenge_id"].as_str().unwrap();

    // 1st attempt: wrong code -> 400 Bad Request
    let (status, err1) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/verify-code",
        Some(json!({ "short_code": "WRON-CODE", "challenge_id": challenge_id })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(err1["error"]["message"]
        .as_str()
        .unwrap()
        .contains("2 attempt(s) remaining"));

    // 2nd attempt: wrong code -> 400 Bad Request
    let (status, err2) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/verify-code",
        Some(json!({ "short_code": "WRON-COD2", "challenge_id": challenge_id })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(err2["error"]["message"]
        .as_str()
        .unwrap()
        .contains("1 attempt(s) remaining"));

    // 3rd attempt: wrong code -> 423 Locked (`CHALLENGE_LOCKED`)
    let (status, err3) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/verify-code",
        Some(json!({ "short_code": "WRON-COD3", "challenge_id": challenge_id })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::LOCKED);
    assert_eq!(err3["error"]["code"], "CHALLENGE_LOCKED");

    // 4th attempt: still 423 Locked
    let (status, _err4) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/verify-code",
        Some(json!({ "short_code": "WRON-COD4", "challenge_id": challenge_id })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::LOCKED);

    // Polling shows MaxAttemptsExceeded
    let (_, poll_body) = send_request(
        &app,
        "GET",
        &format!("/api/v1/pairing/challenges/{challenge_id}/status"),
        None,
        None,
    )
    .await;
    assert_eq!(poll_body["state"], "MaxAttemptsExceeded");

    // Attempting to approve locked challenge is rejected
    let (status, err_appr) = send_request(
        &app,
        "POST",
        &format!("/api/v1/pairing/challenges/{challenge_id}/approve"),
        Some(json!({})),
        Some(&admin_token),
    )
    .await;
    assert_ne!(status, StatusCode::OK);
    assert!(err_appr["error"]["message"]
        .as_str()
        .unwrap()
        .contains("Cannot approve"));
}

#[tokio::test]
async fn test_admin_short_code_verification_and_approval_happy_path() {
    let state = AppState::test_state();
    let (_, admin_token) = create_auth_token(&state, "admin_approver", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    let client_keypair = DeviceIdentityKeypair::generate();
    let (status, init_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/challenges",
        Some(json!({
            "device_signing_public": hex::encode(client_keypair.signing_public()),
            "device_agreement_public": hex::encode(client_keypair.agreement_public()),
            "device_name": "Living Room Apple TV",
            "requested_role": "Client",
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let challenge_id = init_body["challenge_id"].as_str().unwrap();
    let short_code = init_body["short_code"].as_str().unwrap();

    // 1. Admin verifies short code (without hyphen works too)
    let code_no_hyphen = short_code.replace('-', "");
    let (status, verify_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/verify-code",
        Some(json!({ "short_code": code_no_hyphen })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(verify_body["challenge_id"], challenge_id);
    assert_eq!(verify_body["device_name"], "Living Room Apple TV");
    assert_eq!(
        verify_body["device_fingerprint"],
        client_keypair.visual_fingerprint()
    );

    // 2. Admin approves challenge
    let (status, ticket_body) = send_request(
        &app,
        "POST",
        &format!("/api/v1/pairing/challenges/{challenge_id}/approve"),
        Some(json!({
            "assigned_role": "Client"
        })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ticket_body["hub_id"], state.device_keypair.device_id());
    assert_eq!(ticket_body["assigned_role"], "Client");
    assert!(ticket_body["hub_signature"].as_str().is_some());

    // 3. Unpaired client polls status and receives Approved + EnrollmentTicket
    let (status, poll_body) = send_request(
        &app,
        "GET",
        &format!("/api/v1/pairing/challenges/{challenge_id}/status"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(poll_body["state"], "Approved");
    assert_eq!(poll_body["is_approved"], true);
    assert!(poll_body["ticket"].is_object());
    assert_eq!(poll_body["ticket"]["device_id"], ticket_body["device_id"]);
}

#[tokio::test]
async fn test_guest_pairing_prohibition_and_role_guards() {
    let state = AppState::test_state();
    let (_, guest_token) = create_auth_token(&state, "guest_user", AccountRole::GuestUser);
    let (_, standard_token) = create_auth_token(&state, "std_user", AccountRole::StandardUser);
    let (_, super_token) = create_auth_token(&state, "super_user", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    let client_keypair = DeviceIdentityKeypair::generate();
    let (status, init_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/challenges",
        Some(json!({
            "device_signing_public": hex::encode(client_keypair.signing_public()),
            "device_agreement_public": hex::encode(client_keypair.agreement_public()),
            "device_name": "Storage Host Node",
            "requested_role": "StorageNode",
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let challenge_id = init_body["challenge_id"].as_str().unwrap();

    // 1. Guest user denied approval (`FR-IAM-008`)
    let (status, err_guest) = send_request(
        &app,
        "POST",
        &format!("/api/v1/pairing/challenges/{challenge_id}/approve"),
        Some(json!({})),
        Some(&guest_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(err_guest["error"]["code"], "GUEST_PAIRING_PROHIBITED");

    // 2. Standard user cannot approve a StorageNode (`FR-IAM-008`)
    let (status, err_std) = send_request(
        &app,
        "POST",
        &format!("/api/v1/pairing/challenges/{challenge_id}/approve"),
        Some(json!({ "assigned_role": "StorageNode" })),
        Some(&standard_token),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(err_std["error"]["code"], "INSUFFICIENT_PERMISSIONS");

    // 3. SuperAdmin approves StorageNode successfully
    let (status, ticket_body) = send_request(
        &app,
        "POST",
        &format!("/api/v1/pairing/challenges/{challenge_id}/approve"),
        Some(json!({ "assigned_role": "StorageNode", "granted_root_ids": ["root_vault_01"] })),
        Some(&super_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ticket_body["assigned_role"], "StorageNode");
    assert_eq!(ticket_body["granted_root_ids"][0], "root_vault_01");
}

#[tokio::test]
async fn test_ticket_redemption_and_proof_of_possession() {
    let state = AppState::test_state();
    let (admin_id, admin_token) =
        create_auth_token(&state, "redeem_admin", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    let client_keypair = DeviceIdentityKeypair::generate();
    let (status, init_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/challenges",
        Some(json!({
            "device_signing_public": hex::encode(client_keypair.signing_public()),
            "device_agreement_public": hex::encode(client_keypair.agreement_public()),
            "device_name": "Maya's iPad Pro",
            "requested_role": "Client",
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let challenge_id = init_body["challenge_id"].as_str().unwrap();

    // Approve challenge
    let (status, ticket_val) = send_request(
        &app,
        "POST",
        &format!("/api/v1/pairing/challenges/{challenge_id}/approve"),
        Some(json!({ "assigned_account_id": admin_id })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ticket: EnrollmentTicket = serde_json::from_value(ticket_val).unwrap();

    // 1. Client signs ticket.device_id to prove possession of private key
    let proof_signature = client_keypair.sign(ticket.device_id.as_bytes());

    // 2. Client redeems ticket
    let (status, redeem_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/redeem",
        Some(json!({
            "ticket": ticket,
            "device_signature": hex::encode(proof_signature),
        })),
        None,
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    let token_pair = &redeem_body["token_pair"];
    let access_token = token_pair["access_token"].as_str().expect("access_token");
    assert_eq!(redeem_body["device_id"], ticket.device_id);
    assert_eq!(redeem_body["device_role"], "Client");

    // 3. Make authenticated API call using issued access token (`FR-IAM-006`)
    let (status, me_body) =
        send_request(&app, "GET", "/api/v1/auth/me", None, Some(access_token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me_body["account"]["username"], "redeem_admin");

    // 4. Invalid device signature -> 401 Unauthorized (`PROOF_OF_POSSESSION_FAILED`)
    let bogus_sig = [0x55u8; 64];
    let (status, err_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/redeem",
        Some(json!({
            "ticket": ticket,
            "device_signature": hex::encode(bogus_sig),
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(err_body["error"]["code"], "PROOF_OF_POSSESSION_FAILED");
}

#[tokio::test]
async fn test_device_rejection_lifecycle() {
    let state = AppState::test_state();
    let (_, admin_token) = create_auth_token(&state, "reject_admin", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    let client_keypair = DeviceIdentityKeypair::generate();
    let (status, init_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/challenges",
        Some(json!({
            "device_signing_public": hex::encode(client_keypair.signing_public()),
            "device_agreement_public": hex::encode(client_keypair.agreement_public()),
            "device_name": "Untrusted Device",
            "requested_role": "Client",
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let challenge_id = init_body["challenge_id"].as_str().unwrap();

    // Reject challenge
    let (status, rej_body) = send_request(
        &app,
        "POST",
        &format!("/api/v1/pairing/challenges/{challenge_id}/reject"),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rej_body["status"], "rejected");

    // Polling shows Rejected
    let (status, poll_body) = send_request(
        &app,
        "GET",
        &format!("/api/v1/pairing/challenges/{challenge_id}/status"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(poll_body["state"], "Rejected");
    assert_eq!(poll_body["is_approved"], false);
}

#[tokio::test]
async fn test_enrolled_devices_listing_and_instant_revocation() {
    let state = AppState::test_state();
    let (admin_id, admin_token) =
        create_auth_token(&state, "device_admin", AccountRole::SuperAdmin);
    let app = build_router(state.clone());

    let client_keypair = DeviceIdentityKeypair::generate();
    let (status, init_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/challenges",
        Some(json!({
            "device_signing_public": hex::encode(client_keypair.signing_public()),
            "device_agreement_public": hex::encode(client_keypair.agreement_public()),
            "device_name": "Maya's iPhone",
            "requested_role": "Client",
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let challenge_id = init_body["challenge_id"].as_str().unwrap();

    // Approve
    let (status, ticket_val) = send_request(
        &app,
        "POST",
        &format!("/api/v1/pairing/challenges/{challenge_id}/approve"),
        Some(json!({ "assigned_account_id": admin_id })),
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ticket: EnrollmentTicket = serde_json::from_value(ticket_val).unwrap();
    let device_id = ticket.device_id.clone();

    // 1. List enrolled devices
    let (status, dev_list) =
        send_request(&app, "GET", "/api/v1/devices", None, Some(&admin_token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dev_list["total_count"], 1);
    assert_eq!(dev_list["devices"][0]["device_id"], device_id);
    assert_eq!(dev_list["devices"][0]["is_revoked"], false);

    // 2. Query device detail
    let (status, dev_detail) = send_request(
        &app,
        "GET",
        &format!("/api/v1/devices/{device_id}"),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dev_detail["device_id"], device_id);

    // 3. Redeem ticket to obtain active session
    let proof_signature = client_keypair.sign(ticket.device_id.as_bytes());
    let (status, redeem_body) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/redeem",
        Some(json!({
            "ticket": ticket,
            "device_signature": hex::encode(proof_signature),
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let active_access_token = redeem_body["token_pair"]["access_token"].as_str().unwrap();

    // Verify token works
    let (status, _) = send_request(
        &app,
        "GET",
        "/api/v1/auth/me",
        None,
        Some(active_access_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // 4. Instantly Revoke Device (`FR-IAM-006`, `NFR-SEC-003`)
    let (status, rev_resp) = send_request(
        &app,
        "DELETE",
        &format!("/api/v1/devices/{device_id}"),
        None,
        Some(&admin_token),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rev_resp["status"], "revoked");

    // 5. Verify instant session revocation (<= 2s SLA)
    let (status, auth_err) = send_request(
        &app,
        "GET",
        "/api/v1/auth/me",
        None,
        Some(active_access_token),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(auth_err["error"]["code"], "TOKEN_REVOKED");

    // 6. Attempting to redeem ticket for revoked device is rejected (`DEVICE_REVOKED`)
    let (status, rev_err) = send_request(
        &app,
        "POST",
        "/api/v1/pairing/redeem",
        Some(json!({
            "ticket": ticket,
            "device_signature": hex::encode(proof_signature),
        })),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(rev_err["error"]["code"], "DEVICE_REVOKED");
}
