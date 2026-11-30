//! Integration tests for zero-trust cryptographic pairing protocol.
//!
//! Validates client and storage node enrollment handshakes, QR payload generation,
//! short-code normalization, 5-minute TTL expiration, tamper rejection, and pruning.

#![forbid(unsafe_code)]

use umh_crypto::{
    DeviceIdentityKeypair, DeviceRole, PairingApproval, PairingRequest, PairingSessionManager,
    PairingState, PAIRING_CHALLENGE_TTL_SECS,
};

#[tokio::test]
async fn test_pairing_mobile_client_e2e_flow() {
    let hub = DeviceIdentityKeypair::generate();
    let mobile = DeviceIdentityKeypair::generate();
    let manager = PairingSessionManager::new();

    let request = PairingRequest {
        device_signing_public: mobile.signing_public(),
        device_agreement_public: mobile.agreement_public(),
        device_name: "Maya's iPhone 16 Pro".into(),
        requested_role: DeviceRole::Client,
        client_nonce: [0xaa; 32],
    };

    let start_time = 1_700_000_000;
    let challenge = manager
        .create_challenge(&hub, request, start_time)
        .await
        .unwrap();

    // Verify challenge structure
    assert_eq!(challenge.state, PairingState::PendingApproval);
    assert_eq!(challenge.device_fingerprint, mobile.visual_fingerprint());
    assert_eq!(challenge.hub_fingerprint, hub.visual_fingerprint());
    assert_eq!(
        challenge.expires_at_epoch_secs,
        start_time + PAIRING_CHALLENGE_TTL_SECS
    );
    assert!(challenge.qr_payload.contains(&challenge.challenge_id));

    // Admin verifies short code (case-insensitive and without hyphen)
    let raw_code = challenge.short_code.to_lowercase().replace('-', "");
    let info = manager
        .verify_and_lookup_short_code(&raw_code, start_time + 30)
        .await
        .unwrap();

    assert_eq!(info.device_name, "Maya's iPhone 16 Pro");
    assert_eq!(info.device_fingerprint, mobile.visual_fingerprint());
    assert_eq!(info.requested_role, DeviceRole::Client);
    assert_eq!(info.remaining_secs, PAIRING_CHALLENGE_TTL_SECS - 30);

    // Admin approves mobile client
    let approval = PairingApproval {
        challenge_id: challenge.challenge_id.clone(),
        assigned_account_id: "usr_maya_power".into(),
        assigned_role: DeviceRole::Client,
        granted_root_ids: vec![],
    };

    let ticket = manager
        .approve_challenge(&hub, approval, start_time + 45)
        .await
        .unwrap();

    // Mobile device verifies Hub's signature on the ticket
    assert_eq!(ticket.device_id, mobile.device_id());
    assert_eq!(ticket.assigned_account_id, "usr_maya_power");
    assert_eq!(ticket.assigned_role, DeviceRole::Client);
    assert!(PairingSessionManager::verify_enrollment_ticket(
        &hub.signing_public(),
        &ticket,
        start_time + 50
    )
    .is_ok());

    // Mobile device polls and retrieves approved ticket
    let poll_status = manager
        .get_challenge_status(&challenge.challenge_id, start_time + 55)
        .await
        .unwrap();

    match poll_status {
        PairingState::Approved { ticket: polled } => {
            assert_eq!(polled.hub_signature, ticket.hub_signature);
        }
        other => panic!("Expected Approved state, got {:?}", other),
    }
}

#[tokio::test]
async fn test_pairing_storage_node_enrollment() {
    let hub = DeviceIdentityKeypair::generate();
    let nas = DeviceIdentityKeypair::generate();
    let manager = PairingSessionManager::new();

    let request = PairingRequest {
        device_signing_public: nas.signing_public(),
        device_agreement_public: nas.agreement_public(),
        device_name: "Synology DS923+ NAS Node".into(),
        requested_role: DeviceRole::StorageNode,
        client_nonce: [0xbb; 32],
    };

    let now = 1_700_100_000;
    let challenge = manager.create_challenge(&hub, request, now).await.unwrap();

    let approval = PairingApproval {
        challenge_id: challenge.challenge_id.clone(),
        assigned_account_id: "usr_alex_admin".into(),
        assigned_role: DeviceRole::StorageNode,
        granted_root_ids: vec!["root_media_vault".into(), "root_backups".into()],
    };

    let ticket = manager
        .approve_challenge(&hub, approval, now + 20)
        .await
        .unwrap();

    assert_eq!(ticket.assigned_role, DeviceRole::StorageNode);
    assert_eq!(
        ticket.granted_root_ids,
        vec!["root_media_vault", "root_backups"]
    );
    assert!(PairingSessionManager::verify_enrollment_ticket(
        &hub.signing_public(),
        &ticket,
        now + 25
    )
    .is_ok());
}

#[tokio::test]
async fn test_tampered_enrollment_ticket_rejection() {
    let hub = DeviceIdentityKeypair::generate();
    let client = DeviceIdentityKeypair::generate();
    let manager = PairingSessionManager::new();

    let request = PairingRequest {
        device_signing_public: client.signing_public(),
        device_agreement_public: client.agreement_public(),
        device_name: "Test Client".into(),
        requested_role: DeviceRole::Client,
        client_nonce: [0xcc; 32],
    };

    let now = 1_700_200_000;
    let challenge = manager.create_challenge(&hub, request, now).await.unwrap();

    let approval = PairingApproval {
        challenge_id: challenge.challenge_id.clone(),
        assigned_account_id: "usr_guest_sam".into(),
        assigned_role: DeviceRole::Client,
        granted_root_ids: vec![],
    };

    let ticket = manager
        .approve_challenge(&hub, approval, now + 10)
        .await
        .unwrap();

    // 1. Valid ticket passes
    assert!(PairingSessionManager::verify_enrollment_ticket(
        &hub.signing_public(),
        &ticket,
        now + 15
    )
    .is_ok());

    // 2. Tampered assigned account ID fails verification
    let mut tampered_ticket = ticket.clone();
    tampered_ticket.assigned_account_id = "usr_superadmin".into();
    assert!(PairingSessionManager::verify_enrollment_ticket(
        &hub.signing_public(),
        &tampered_ticket,
        now + 15
    )
    .is_err());

    // 3. Escalated role (Client -> StorageNode) fails verification
    let mut role_escalated = ticket.clone();
    role_escalated.assigned_role = DeviceRole::StorageNode;
    assert!(PairingSessionManager::verify_enrollment_ticket(
        &hub.signing_public(),
        &role_escalated,
        now + 15
    )
    .is_err());

    // 4. Corrupted signature byte fails verification
    let mut bad_sig = ticket.clone();
    bad_sig.hub_signature[0] ^= 0xff;
    assert!(PairingSessionManager::verify_enrollment_ticket(
        &hub.signing_public(),
        &bad_sig,
        now + 15
    )
    .is_err());

    // 5. Wrong Hub public key fails verification
    let fake_hub = DeviceIdentityKeypair::generate();
    assert!(PairingSessionManager::verify_enrollment_ticket(
        &fake_hub.signing_public(),
        &ticket,
        now + 15
    )
    .is_err());

    // 6. Expired ticket fails verification
    assert!(PairingSessionManager::verify_enrollment_ticket(
        &hub.signing_public(),
        &ticket,
        ticket.expires_at_epoch_secs + 1
    )
    .is_err());
}

#[tokio::test]
async fn test_challenge_rejection_and_pruning() {
    let hub = DeviceIdentityKeypair::generate();
    let client = DeviceIdentityKeypair::generate();
    let manager = PairingSessionManager::new();

    let request = PairingRequest {
        device_signing_public: client.signing_public(),
        device_agreement_public: client.agreement_public(),
        device_name: "Untrusted Device".into(),
        requested_role: DeviceRole::Client,
        client_nonce: [0xdd; 32],
    };

    let now = 1_700_300_000;
    let challenge = manager.create_challenge(&hub, request, now).await.unwrap();

    // Admin explicitly rejects
    manager
        .reject_challenge(&challenge.challenge_id)
        .await
        .unwrap();

    let status = manager
        .get_challenge_status(&challenge.challenge_id, now + 10)
        .await
        .unwrap();
    assert_eq!(status, PairingState::Rejected);

    // Cannot approve rejected challenge
    let approval = PairingApproval {
        challenge_id: challenge.challenge_id.clone(),
        assigned_account_id: "usr_test".into(),
        assigned_role: DeviceRole::Client,
        granted_root_ids: vec![],
    };
    assert!(manager
        .approve_challenge(&hub, approval, now + 15)
        .await
        .is_err());

    // Advance time past 5-minute TTL and prune
    let pruned = manager
        .prune_expired(now + PAIRING_CHALLENGE_TTL_SECS + 10)
        .await;
    assert_eq!(pruned, 1);

    // Pruned challenge is no longer in manager
    assert!(manager
        .get_challenge_status(&challenge.challenge_id, now + 400)
        .await
        .is_err());
}
