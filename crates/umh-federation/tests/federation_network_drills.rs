//! Multi-hub network simulation drills and security test suite for Phase 3.3 (`FR-ADV-004`, `NFR-SEC-003`, `NFR-SEC-005`).

use ed25519_dalek::{Signer, SigningKey};
use std::collections::HashMap;

use umh_federation::audit::{FederationAuditEventType, FederationAuditLedger};
use umh_federation::catalog::{
    CatalogSyncEngine, FederatedCatalogSnapshot, FederatedLibraryMetadata, FederatedMediaItem,
};
use umh_federation::error::FederationError;
use umh_federation::manager::FederationManager;
use umh_federation::pairing::{FederationLinkProposal, PairingCoordinator};
use umh_federation::proxy::RemotePlaybackRequest;
use umh_federation::rbac::{FederatedCapabilityScope, FederatedCapabilityToken};
use umh_federation::revocation::FederationRevocationEngine;
use umh_federation::transfer::{FederatedFileManifest, FederatedTransferServer};
use umh_federation::FederationPeerStatus;

fn generate_test_key(seed: u8) -> SigningKey {
    let mut bytes = [seed; 32];
    bytes[0] = seed.wrapping_add(1);
    SigningKey::from_bytes(&bytes)
}

#[test]
fn test_mutual_pairing_handshake_flow() {
    let now = 1_700_000_000u64;

    // Hub Alpha
    let key_alpha = generate_test_key(1);
    let manager_alpha = FederationManager::new(
        key_alpha,
        "hub_alpha".to_string(),
        "Alpha Primary Hub".to_string(),
        "https://alpha.example.com".to_string(),
    );

    // Hub Beta
    let key_beta = generate_test_key(2);
    let manager_beta = FederationManager::new(
        key_beta,
        "hub_beta".to_string(),
        "Beta Primary Hub".to_string(),
        "https://beta.example.com".to_string(),
    );

    // Step 1: Alpha creates invitation (24h TTL)
    let invitation = manager_alpha.create_invitation(86400, now);
    assert!(invitation.verify(now).is_ok());

    // Step 2: Beta receives invitation and responds with proposal
    let shared_libs = vec![
        "lib_scifi_movies".to_string(),
        "lib_ambient_music".to_string(),
    ];
    let proposal = manager_beta
        .respond_to_invitation(&invitation, shared_libs, now + 10)
        .expect("Beta proposal generated");
    assert!(proposal.verify().is_ok());

    // Step 3: Alpha accepts proposal and establishes link
    let peer_record = manager_alpha
        .accept_proposal(&proposal, now + 20)
        .expect("Alpha accepted proposal");

    assert_eq!(peer_record.peer_hub_id, "hub_beta");
    assert_eq!(peer_record.status, FederationPeerStatus::ConnectedReadOnly);
    assert_eq!(peer_record.shared_libraries.len(), 2);

    let peers = manager_alpha.list_peers();
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0].peer_hub_id, "hub_beta");

    // Audit log verification
    assert!(manager_alpha.verify_audit_log().is_ok());
}

#[test]
fn test_expired_or_tampered_invitation_rejection() {
    let now = 1_700_000_000u64;
    let key_alpha = generate_test_key(1);
    let coordinator = PairingCoordinator::new(
        key_alpha,
        "hub_alpha".to_string(),
        "Alpha Hub".to_string(),
        "https://alpha.local".to_string(),
    );

    // 1. Expired invitation
    let invite_short = coordinator.create_invitation(10, now);
    assert!(invite_short.verify(now + 5).is_ok());
    let err = invite_short.verify(now + 15).unwrap_err();
    match err {
        FederationError::TokenExpired(msg) => {
            assert!(msg.contains("expired"));
        }
        other => panic!("Expected TokenExpired, got: {other:?}"),
    }

    // 2. Tampered endpoint
    let mut invite_tampered = coordinator.create_invitation(3600, now);
    invite_tampered.endpoint_url = "https://malicious-attacker.com".to_string();
    let sig_err = invite_tampered.verify(now + 100).unwrap_err();
    match sig_err {
        FederationError::SignatureInvalid(_) => {}
        other => panic!("Expected SignatureInvalid, got: {other:?}"),
    }
}

#[test]
fn test_strict_read_only_invariant_rejection() {
    let key = generate_test_key(1);
    let now = 1_700_000_000u64;

    // 1. Forbidden write scope directly rejected at validation
    let bad_scope = FederatedCapabilityScope::ForbiddenWrite("root_movies_01".to_string());
    assert!(bad_scope.validate_read_only().is_err());

    // 2. Attempting to issue token with mutation scope fails immediately
    let res = FederatedCapabilityToken::issue(
        &key,
        "hub_alpha".to_string(),
        "hub_beta".to_string(),
        vec![bad_scope],
        3600,
        now,
    );
    match res {
        Err(FederationError::ReadOnlyViolation(msg)) => {
            assert!(msg.contains("strictly read-only"));
        }
        other => panic!("Expected ReadOnlyViolation, got: {other:?}"),
    }

    // 3. Legitimate read-only scopes pass validation
    let valid_scopes = vec![
        FederatedCapabilityScope::BrowseLibrary("lib_movies".to_string()),
        FederatedCapabilityScope::StreamMedia("mov_100".to_string()),
        FederatedCapabilityScope::DownloadFile("file_200".to_string()),
    ];
    let good_token = FederatedCapabilityToken::issue(
        &key,
        "hub_alpha".to_string(),
        "hub_beta".to_string(),
        valid_scopes,
        3600,
        now,
    )
    .expect("Valid token issued");

    let pubkey_hex = hex::encode(key.verifying_key().as_bytes());
    assert!(good_token
        .verify_and_authorize(
            &pubkey_hex,
            "hub_beta",
            &FederatedCapabilityScope::StreamMedia("mov_100".to_string()),
            now + 100
        )
        .is_ok());
}

#[test]
fn test_catalog_synchronization_and_offline_invariants() {
    let key_beta = generate_test_key(2);
    let pubkey_beta_hex = hex::encode(key_beta.verifying_key().as_bytes());
    let now = 1_700_000_000u64;

    let mut cat_engine = CatalogSyncEngine::new();

    let mut snapshot = FederatedCatalogSnapshot {
        origin_hub_id: "hub_beta".to_string(),
        snapshot_timestamp_sec: now,
        libraries: vec![FederatedLibraryMetadata {
            library_id: "lib_4k_hdr".to_string(),
            title: "4K HDR Cinema".to_string(),
            media_type: "movies".to_string(),
            item_count: 1,
            last_modified_sec: now,
        }],
        items: vec![FederatedMediaItem {
            item_id: "mov_interstellar".to_string(),
            library_id: "lib_4k_hdr".to_string(),
            title: "Interstellar".to_string(),
            year: Some(2014),
            genres: vec!["Sci-Fi".to_string(), "Adventure".to_string()],
            poster_url: Some("https://beta.example.com/art/interstellar.jpg".to_string()),
            duration_seconds: Some(10140),
            content_hash_blake3: "hash_interstellar_12345".to_string(),
        }],
        signature: String::new(),
    };

    snapshot.sign(&key_beta);

    // Ingest snapshot into local engine
    assert!(cat_engine
        .ingest_snapshot(snapshot, &pubkey_beta_hex)
        .is_ok());
    assert!(cat_engine.is_peer_online("hub_beta"));

    let libs = cat_engine.get_libraries("hub_beta");
    assert_eq!(libs.len(), 1);
    assert_eq!(libs[0].title, "4K HDR Cinema");

    let items = cat_engine.get_items("hub_beta", "lib_4k_hdr");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Interstellar");

    // Search
    let search_results = cat_engine.search("stellar");
    assert_eq!(search_results.len(), 1);
    assert_eq!(search_results[0].0, "hub_beta");

    // Peer goes offline (USB unplugged or network partition)
    cat_engine.mark_peer_offline("hub_beta");
    assert!(!cat_engine.is_peer_online("hub_beta"));

    // Invariant: Non-destructive offline preservation
    let cached_items = cat_engine.get_items("hub_beta", "lib_4k_hdr");
    assert_eq!(
        cached_items.len(),
        1,
        "Cached metadata preserved during offline period"
    );
}

#[test]
fn test_remote_playback_authorization_and_proxy_descriptors() {
    let key_alpha = generate_test_key(1);
    let key_beta = generate_test_key(2);
    let now = 1_700_000_000u64;

    let manager_alpha = FederationManager::new(
        key_alpha.clone(),
        "hub_alpha".to_string(),
        "Hub Alpha".to_string(),
        "https://alpha.example.com".to_string(),
    );

    let proposal = FederationLinkProposal {
        invitation_id: "inv_123".to_string(),
        joiner_hub_id: "hub_beta".to_string(),
        joiner_name: "Hub Beta".to_string(),
        joiner_public_key: hex::encode(key_beta.verifying_key().as_bytes()),
        endpoint_url: "https://beta.example.com".to_string(),
        nonce: "nonce_123".to_string(),
        shared_library_ids: vec!["lib_01".to_string()],
        timestamp_sec: now,
        signature: String::new(),
    };
    let mut signed_prop = proposal;
    let digest = signed_prop.signing_bytes();
    signed_prop.signature = hex::encode(key_beta.sign(&digest).to_bytes());

    manager_alpha
        .accept_proposal(&signed_prop, now)
        .expect("Accepted");

    // Alpha issues capability token granting Beta permission to stream mov_interstellar
    let token = FederatedCapabilityToken::issue(
        &key_alpha,
        "hub_alpha".to_string(),
        "hub_beta".to_string(),
        vec![FederatedCapabilityScope::StreamMedia(
            "mov_interstellar".to_string(),
        )],
        7200,
        now,
    )
    .expect("Token issued");

    let stream_req = RemotePlaybackRequest {
        media_id: "mov_interstellar".to_string(),
        capability_token: token,
        supported_codecs: vec!["h264".to_string(), "aac".to_string()],
        max_bandwidth_kbps: Some(15000),
    };

    let descriptor = manager_alpha
        .authorize_playback(&stream_req, now + 10)
        .expect("Stream authorized");

    assert_eq!(descriptor.media_id, "mov_interstellar");
    assert!(descriptor.direct_play_supported);
    assert!(descriptor.stream_url.contains("master.m3u8"));
}

#[test]
fn test_cross_hub_secure_file_chunk_transfer() {
    let key = generate_test_key(1);
    let pubkey_hex = hex::encode(key.verifying_key().as_bytes());
    let now = 1_700_000_000u64;

    // 256 KB test payload
    let test_bytes = vec![0xABu8; 256 * 1024];
    let manifest = FederatedFileManifest::create(
        "file_backup_01".to_string(),
        "database_snapshot.tar.zst".to_string(),
        &test_bytes,
        64 * 1024, // 64 KB chunks -> 4 chunks
    )
    .expect("Manifest created");

    assert_eq!(manifest.total_chunks, 4);

    let token = FederatedCapabilityToken::issue(
        &key,
        "hub_alpha".to_string(),
        "hub_beta".to_string(),
        vec![FederatedCapabilityScope::DownloadFile(
            "file_backup_01".to_string(),
        )],
        3600,
        now,
    )
    .expect("Token issued");

    // Fetch chunk 0
    let chunk0 =
        FederatedTransferServer::get_chunk(&manifest, &test_bytes, 0, &token, &pubkey_hex, now)
            .expect("Chunk 0 served");

    assert_eq!(chunk0.chunk_index, 0);
    assert_eq!(chunk0.data.len(), 64 * 1024);
    assert!(chunk0.verify_integrity());

    // Path traversal rejection
    let traversal_res = FederatedFileManifest::create(
        "file_evil".to_string(),
        "../../etc/shadow".to_string(),
        b"secret",
        64 * 1024,
    );
    assert!(traversal_res.is_err());
}

#[test]
fn test_unilateral_instant_revocation_drill() {
    let now = 1_700_000_000u64;
    let mut rev_engine = FederationRevocationEngine::new();

    // Link is active initially
    assert_eq!(
        rev_engine.check_peer_status("hub_beta").unwrap(),
        FederationPeerStatus::ConnectedReadOnly
    );

    // Administrator executes unilateral revocation
    let start_timer = std::time::Instant::now();
    rev_engine.revoke_link(
        "hub_beta",
        "Administrative policy revocation",
        "superadmin_alex",
        now,
    );
    let elapsed = start_timer.elapsed();

    // Invariant check: executes in <= 2 seconds (in fact, < 1ms)
    assert!(elapsed.as_millis() < 2000, "Revocation took {:?}", elapsed);

    // Immediate check confirms peer is revoked
    let err = rev_engine.check_peer_status("hub_beta").unwrap_err();
    match err {
        FederationError::PeerRevoked { peer_id, reason } => {
            assert_eq!(peer_id, "hub_beta");
            assert!(reason.contains("policy revocation"));
        }
        other => panic!("Expected PeerRevoked, got: {other:?}"),
    }

    // Token check fails
    let tok_err = rev_engine
        .check_token_validity("token_xyz", "hub_beta")
        .unwrap_err();
    assert!(matches!(tok_err, FederationError::PeerRevoked { .. }));

    // Unrevoke link
    assert!(rev_engine.unrevoke_link("hub_beta"));
    assert_eq!(
        rev_engine.check_peer_status("hub_beta").unwrap(),
        FederationPeerStatus::ConnectedReadOnly
    );
}

#[test]
fn test_tamper_evident_blake3_audit_chain() {
    let mut ledger = FederationAuditLedger::new();
    let now = 1_700_000_000u64;

    ledger.record_event(
        FederationAuditEventType::InvitationCreated,
        "hub_beta",
        "admin_alex",
        HashMap::new(),
        now,
    );

    ledger.record_event(
        FederationAuditEventType::PairingEstablished,
        "hub_beta",
        "admin_alex",
        HashMap::new(),
        now + 10,
    );

    ledger.record_event(
        FederationAuditEventType::CatalogSynchronized,
        "hub_beta",
        "sync_worker",
        HashMap::new(),
        now + 20,
    );

    ledger.record_event(
        FederationAuditEventType::StreamRequested,
        "hub_beta",
        "remote_client",
        HashMap::new(),
        now + 30,
    );

    // Initial chain integrity passes
    assert!(ledger.verify_integrity().is_ok());
    assert_eq!(ledger.entries().len(), 4);

    // Tamper with event sequence 1 actor identity
    let mut tampered_ledger = ledger.clone();
    tampered_ledger.entries[1].actor_identity = "attacker_mallory".to_string();

    let tamper_err = tampered_ledger.verify_integrity().unwrap_err();
    match tamper_err {
        FederationError::TamperedAuditChain { sequence, .. } => {
            assert_eq!(sequence, 1, "Detected tamper at exact sequence 1");
        }
        other => panic!("Expected TamperedAuditChain, got: {other:?}"),
    }
}
