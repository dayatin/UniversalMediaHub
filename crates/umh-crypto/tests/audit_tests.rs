//! Integration tests for tamper-evident cryptographic audit logging.
//!
//! Validates Genesis hash computation, BLAKE3 hash chaining, verification check (`FR-ADM-001`),
//! tamper detection (payload mutation, row deletion, reordering, timestamp rollback),
//! and state resumption.

#![forbid(unsafe_code)]

use umh_crypto::{
    compute_genesis_hash, verify_audit_chain, AuditActor, AuditChainBuilder, AuditClientContext,
    AuditEventType, AuditOutcome, AuditRecord,
};

fn sample_client_context() -> AuditClientContext {
    AuditClientContext {
        client_ip: "192.168.1.105".into(),
        device_fingerprint: Some("UMH-DEV-7F3A-9C12-E4B8".into()),
        connection_tier: "DirectLAN".into(),
    }
}

#[test]
fn test_genesis_hash_consistency() {
    let host_id = "umh-host-primary-001";
    let h1 = compute_genesis_hash(host_id);
    let h2 = compute_genesis_hash(host_id);
    assert_eq!(h1, h2);
    assert_ne!(h1, [0u8; 32]);

    let other_h = compute_genesis_hash("umh-host-primary-002");
    assert_ne!(h1, other_h);
}

#[test]
fn test_audit_chain_happy_path_building_and_verification() {
    let host_id = "umh-host-prod-node";
    let mut builder = AuditChainBuilder::new(host_id);

    assert_eq!(builder.next_sequence_number(), 0);
    assert_eq!(builder.head_hash(), compute_genesis_hash(host_id));

    // Record 0: System Bootstrap
    let r0 = builder.append(
        1_700_000_000_000,
        AuditActor::System,
        AuditEventType::StorageRootEnrolled,
        "urn:umh:root:fast-nvme-01",
        sample_client_context(),
        AuditOutcome::Success,
        r#"{"mount":"G:\\Media","size_gb":4000}"#,
    );
    assert_eq!(r0.sequence_number, 0);
    assert_eq!(r0.prev_chain_hash, compute_genesis_hash(host_id));
    assert!(r0.verify_integrity().is_ok());

    // Record 1: Admin Login
    let r1 = builder.append(
        1_700_000_001_000,
        AuditActor::Account {
            account_id: "usr_alex_admin".into(),
            profile_id: None,
        },
        AuditEventType::AuthLoginSuccess,
        "urn:umh:account:usr_alex_admin",
        sample_client_context(),
        AuditOutcome::Success,
        r#"{"mfa":true}"#,
    );
    assert_eq!(r1.sequence_number, 1);
    assert_eq!(r1.prev_chain_hash, r0.entry_hash);
    assert!(r1.verify_integrity().is_ok());

    // Record 2: Pairing Initiated
    let r2 = builder.append(
        1_700_000_002_000,
        AuditActor::Anonymous,
        AuditEventType::DevicePairingInitiated,
        "urn:umh:device:tv-living-room",
        sample_client_context(),
        AuditOutcome::Success,
        r#"{"role":"Client"}"#,
    );
    assert_eq!(r2.sequence_number, 2);
    assert_eq!(r2.prev_chain_hash, r1.entry_hash);

    // Record 3: Permission Denied Attempt
    let r3 = builder.append(
        1_700_000_003_000,
        AuditActor::Account {
            account_id: "usr_guest_sam".into(),
            profile_id: Some("prof_kids".into()),
        },
        AuditEventType::FileDeleted,
        "urn:umh:file:movies/forbidden.mp4",
        sample_client_context(),
        AuditOutcome::Denied {
            reason: "Read-only access grant on movies root".into(),
        },
        "{}",
    );
    assert_eq!(r3.sequence_number, 3);
    assert_eq!(r3.prev_chain_hash, r2.entry_hash);

    // Verify entire unbroken chain
    let verification = builder.verify();
    assert!(verification.is_valid);
    assert_eq!(verification.total_records_verified, 4);
    assert_eq!(verification.broken_sequence_number, None);
    assert_eq!(verification.failure_reason, None);
}

#[test]
fn test_tamper_detection_field_mutation() {
    let host_id = "umh-host-tamper-test";
    let mut builder = AuditChainBuilder::new(host_id);

    builder.append(
        1_700_000_000_000,
        AuditActor::System,
        AuditEventType::UserCreated,
        "urn:umh:user:alex",
        sample_client_context(),
        AuditOutcome::Success,
        "{}",
    );

    builder.append(
        1_700_000_001_000,
        AuditActor::Account {
            account_id: "usr_alex".into(),
            profile_id: None,
        },
        AuditEventType::FileCreated,
        "urn:umh:file:data.bin",
        sample_client_context(),
        AuditOutcome::Success,
        "{}",
    );

    let mut records: Vec<AuditRecord> = builder.records().to_vec();

    // Adversary tampers with Record 1 (changing actor from usr_alex to usr_intruder)
    records[1].actor = AuditActor::Account {
        account_id: "usr_intruder".into(),
        profile_id: None,
    };

    let result = verify_audit_chain(host_id, &records);
    assert!(!result.is_valid);
    assert_eq!(result.broken_sequence_number, Some(1));
    assert!(result
        .failure_reason
        .unwrap()
        .contains("Tampered audit record payload"));
}

#[test]
fn test_tamper_detection_row_deletion() {
    let host_id = "umh-host-delete-test";
    let mut builder = AuditChainBuilder::new(host_id);

    for i in 0..5 {
        builder.append(
            1_700_000_000_000 + i * 1000,
            AuditActor::System,
            AuditEventType::AuthLoginSuccess,
            format!("urn:umh:user:{i}"),
            sample_client_context(),
            AuditOutcome::Success,
            "{}",
        );
    }

    let mut records: Vec<AuditRecord> = builder.records().to_vec();

    // Adversary deletes Record 2 to erase evidence
    records.remove(2);

    let result = verify_audit_chain(host_id, &records);
    assert!(!result.is_valid);
    // Detected at position 2 because sequence jumped from 1 to 3
    assert_eq!(result.broken_sequence_number, Some(3));
    assert!(result
        .failure_reason
        .unwrap()
        .contains("Sequence gap or reordering detected"));
}

#[test]
fn test_tamper_detection_reordering() {
    let host_id = "umh-host-reorder-test";
    let mut builder = AuditChainBuilder::new(host_id);

    for i in 0..4 {
        builder.append(
            1_700_000_000_000 + i * 1000,
            AuditActor::System,
            AuditEventType::AuthLoginSuccess,
            format!("urn:umh:user:{i}"),
            sample_client_context(),
            AuditOutcome::Success,
            "{}",
        );
    }

    let mut records: Vec<AuditRecord> = builder.records().to_vec();

    // Swap record 1 and record 2
    records.swap(1, 2);

    let result = verify_audit_chain(host_id, &records);
    assert!(!result.is_valid);
    assert_eq!(result.broken_sequence_number, Some(2));
    assert!(result
        .failure_reason
        .unwrap()
        .contains("Sequence gap or reordering detected"));
}

#[test]
fn test_tamper_detection_timestamp_rollback() {
    let host_id = "umh-host-ts-test";
    let mut builder = AuditChainBuilder::new(host_id);

    builder.append(
        1_700_000_010_000,
        AuditActor::System,
        AuditEventType::AuthLoginSuccess,
        "urn:umh:user:1",
        sample_client_context(),
        AuditOutcome::Success,
        "{}",
    );

    // Record 1 has an earlier timestamp than Record 0
    let r1 = builder.append(
        1_700_000_005_000, // Rolled back 5 seconds
        AuditActor::System,
        AuditEventType::AuthLoginSuccess,
        "urn:umh:user:2",
        sample_client_context(),
        AuditOutcome::Success,
        "{}",
    );

    assert_eq!(r1.sequence_number, 1);

    let result = builder.verify();
    assert!(!result.is_valid);
    assert_eq!(result.broken_sequence_number, Some(1));
    assert!(result
        .failure_reason
        .unwrap()
        .contains("Timestamp rollback detected"));
}

#[test]
fn test_audit_chain_resumption() {
    let host_id = "umh-host-resume-test";
    let mut builder1 = AuditChainBuilder::new(host_id);

    for i in 0..3 {
        builder1.append(
            1_700_000_000_000 + i * 1000,
            AuditActor::System,
            AuditEventType::FileModified,
            format!("urn:umh:file:{i}"),
            sample_client_context(),
            AuditOutcome::Success,
            "{}",
        );
    }

    let saved_records = builder1.records().to_vec();
    assert_eq!(saved_records.len(), 3);

    // Resume from storage in builder2
    let mut builder2 = AuditChainBuilder::resume_from_existing(host_id, saved_records).unwrap();
    assert_eq!(builder2.next_sequence_number(), 3);
    assert_eq!(builder2.head_hash(), builder1.head_hash());

    // Append two more records
    builder2.append(
        1_700_000_003_000,
        AuditActor::System,
        AuditEventType::FileDeleted,
        "urn:umh:file:3",
        sample_client_context(),
        AuditOutcome::Success,
        "{}",
    );

    builder2.append(
        1_700_000_004_000,
        AuditActor::System,
        AuditEventType::FileCreated,
        "urn:umh:file:4",
        sample_client_context(),
        AuditOutcome::Success,
        "{}",
    );

    let verification = builder2.verify();
    assert!(verification.is_valid);
    assert_eq!(verification.total_records_verified, 5);

    // Resuming with tampered records fails
    let mut corrupt_records = builder2.records().to_vec();
    corrupt_records[0].resource_urn = "urn:umh:tampered".into();
    assert!(AuditChainBuilder::resume_from_existing(host_id, corrupt_records).is_err());
}
