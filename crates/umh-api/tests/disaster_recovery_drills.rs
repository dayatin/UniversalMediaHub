//! Comprehensive Disaster Recovery & Bare-Metal Replacement Drills.
//!
//! Governed by: NFR-REL-001, NFR-SEC-001, ADR-005, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use umh_api::AppState;
use umh_core::diagnostics::disaster_recovery::{DisasterRecoveryManager, BACKUP_CONTAINER_MAGIC};
use umh_identity::AccountRole;

static DR_COUNTER: AtomicUsize = AtomicUsize::new(1);

fn unique_temp_dir(label: &str) -> PathBuf {
    let id = DR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("umh_dr_{}_{}_{}", label, std::process::id(), id));
    let _ = fs::create_dir_all(&path);
    path
}

#[tokio::test]
async fn drill_1_full_system_snapshot_and_blake3_integrity() {
    let state = AppState::test_state();

    // 1. Seed realistic production-like system state
    let acc = state
        .account_manager
        .create_account("dr_admin", "SuperSecureDrPass123!", AccountRole::SuperAdmin)
        .expect("Admin created");

    let session = state
        .session_token_manager
        .create_session(&acc.id, None, "bare_metal_box_1", AccountRole::SuperAdmin)
        .expect("Session created");

    // 2. Prepare artifacts to snapshot
    let dr_mgr = DisasterRecoveryManager::new();
    let db_bytes = b"SQLite format 3\0SimulatedSqliteDatabaseSnapshotWithWal";
    let config_bytes = br#"{
        "server_name": "DrProductionHub",
        "node_role": "Standalone",
        "storage_roots": [{"name": "primary_vault", "path": "/data/vault"}]
    }"#;
    let key_bytes = b"ED25519_PRIVATE_KEY_SIMULATED_KEYPAIR_32_BYTES_!";

    let artifacts: &[(&str, &[u8])] = &[
        ("sqlite_main.db", db_bytes),
        ("config.json", config_bytes),
        ("identity.keys", key_bytes),
    ];

    let bundle = dr_mgr
        .create_bundle(
            "dr-bundle-uuid-001",
            "hub-primary-001",
            "0.1.0",
            artifacts,
            1735000000000,
        )
        .expect("DR bundle creation succeeds");

    assert!(bundle.starts_with(BACKUP_CONTAINER_MAGIC));

    // 3. Verify bundle cryptographic integrity
    let report = dr_mgr
        .verify_bundle(&bundle)
        .expect("Verification succeeds");
    assert!(report.is_valid);
    assert_eq!(report.bundle_id, "dr-bundle-uuid-001");
    assert_eq!(report.primary_hub_id, "hub-primary-001");
    assert_eq!(report.artifacts_found.len(), 3);
    assert_eq!(
        report.total_bytes,
        (db_bytes.len() + config_bytes.len() + key_bytes.len()) as u64
    );

    // Verify session token was valid before backup
    let claims = state
        .session_token_manager
        .verify_access_token(&session.access_token)
        .expect("Token claims verified");
    assert_eq!(claims.account_id, acc.id);
}

#[tokio::test]
async fn drill_2_bit_flip_tampering_and_quarantine() {
    let dr_mgr = DisasterRecoveryManager::new();
    let artifacts: &[(&str, &[u8])] = &[
        ("main.db", b"Critical database contents"),
        ("keys.pem", b"Super secret master keys"),
    ];

    let valid_bundle = dr_mgr
        .create_bundle("b_tamper_test", "h_node_1", "0.1.0", artifacts, 1000)
        .expect("Bundle created");

    // Corruption mode A: Corrupted Magic Header
    let mut corrupt_magic = valid_bundle.clone();
    corrupt_magic[0] = b'X';
    let res_magic = dr_mgr.verify_bundle(&corrupt_magic);
    assert!(
        res_magic.is_err() || !res_magic.unwrap().is_valid,
        "Corrupted magic header must fail verification"
    );

    // Corruption mode B: Bit-flip in Payload Data
    let mut corrupt_payload = valid_bundle.clone();
    corrupt_payload[valid_bundle.len() / 2] ^= 0x55;
    let report_payload = dr_mgr
        .verify_bundle(&corrupt_payload)
        .expect("Returns failure report");
    assert!(!report_payload.is_valid);
    assert!(report_payload.failure_reason.is_some());

    // Corruption mode C: Bit-flip in Trailing BLAKE3 Checksum
    let mut corrupt_checksum = valid_bundle.clone();
    let last = corrupt_checksum.len() - 1;
    corrupt_checksum[last] ^= 0xFF;
    let report_checksum = dr_mgr
        .verify_bundle(&corrupt_checksum)
        .expect("Returns failure report");
    assert!(!report_checksum.is_valid);
    assert!(report_checksum
        .failure_reason
        .unwrap()
        .contains("checksum mismatch"));

    // Extraction of corrupted bundle must be strictly blocked
    assert!(dr_mgr.extract_artifacts(&corrupt_checksum).is_err());
}

#[tokio::test]
async fn drill_3_bare_metal_restore_and_state_recovery() {
    let dr_mgr = DisasterRecoveryManager::new();
    let target_dir = unique_temp_dir("bare_metal_target");

    let db_payload = b"SQLite format 3\0RestoredStateDatabaseBytes1234567890";
    let config_payload = br#"{"database_url": "sqlite_main.db", "listen_port": 8080}"#;
    let cert_payload = b"-----BEGIN CERTIFICATE-----\nRESTORED_CERT\n-----END CERTIFICATE-----\n";

    let artifacts: &[(&str, &[u8])] = &[
        ("sqlite_main.db", db_payload),
        ("etc/config.json", config_payload),
        ("certs/tls.crt", cert_payload),
    ];

    let bundle = dr_mgr
        .create_bundle(
            "bundle_restore_1",
            "hub_restored_01",
            "0.1.0",
            artifacts,
            2000,
        )
        .expect("Bundle created");

    // Execute atomic bare-metal restoration to target directory
    let restored_count = dr_mgr
        .restore_to_directory(&bundle, &target_dir)
        .expect("Restoration to directory succeeds");

    assert_eq!(restored_count, 3);

    // Verify all restored files exist with exact binary fidelity
    assert_eq!(
        fs::read(target_dir.join("sqlite_main.db")).unwrap(),
        db_payload
    );
    assert_eq!(
        fs::read(target_dir.join("etc/config.json")).unwrap(),
        config_payload
    );
    assert_eq!(
        fs::read(target_dir.join("certs/tls.crt")).unwrap(),
        cert_payload
    );

    // Verify staging directory is cleanly wiped
    assert!(!target_dir.join(".umh_restore_staging").exists());

    let _ = fs::remove_dir_all(&target_dir);
}

#[tokio::test]
async fn drill_4_corrupted_atomic_restore_rollback() {
    let dr_mgr = DisasterRecoveryManager::new();
    let target_dir = unique_temp_dir("rollback_target");

    // Write a pre-existing canary file in the target directory
    let canary_file = target_dir.join("existing_canary.txt");
    fs::write(&canary_file, b"Original uncorrupted canary data").unwrap();

    let artifacts: &[(&str, &[u8])] = &[("new_db.db", b"Data bytes")];
    let mut bundle = dr_mgr
        .create_bundle("bundle_bad", "hub_1", "0.1.0", artifacts, 3000)
        .expect("Bundle created");

    // Corrupt bundle trailing hash
    let len = bundle.len();
    bundle[len - 2] ^= 0xAA;

    // Restore attempt MUST fail
    let res = dr_mgr.restore_to_directory(&bundle, &target_dir);
    assert!(res.is_err(), "Corrupted restore must return error");

    // Existing canary file must remain completely intact and untouched
    assert_eq!(
        fs::read(&canary_file).unwrap(),
        b"Original uncorrupted canary data"
    );

    // Partially restored file must not exist in final target directory
    assert!(!target_dir.join("new_db.db").exists());

    let _ = fs::remove_dir_all(&target_dir);
}
