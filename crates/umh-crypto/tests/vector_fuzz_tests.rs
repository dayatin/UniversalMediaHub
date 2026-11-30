//! Known-Answer Tests (KATs) and Boundary/Fuzzing Verification Suite.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-IAM-004`, `FR-IAM-005`, `FR-IAM-010`, `FR-ADM-001`,
//! `NFR-SEC-002`, `NFR-SEC-003`, `NFR-SEC-004`).
//!
//! Validates:
//! 1. RFC 8032 Known-Answer Tests for Ed25519 digital signatures.
//! 2. RFC 7748 Known-Answer Tests for X25519 Diffie-Hellman key exchange.
//! 3. BLAKE3 Official Known-Answer Tests (hash, keyed hash, key derivation).
//! 4. Short-code alphabet invariants, normalization, and malformed boundary fuzzing.
//! 5. Pairing challenge 3-strike rate-limiting lockout and 5-minute TTL boundary fuzzing.
//! 6. Enrollment ticket forgery, role elevation tampering, and replay prevention.
//! 7. Visual fingerprint format validation and constant-time verification fuzzing.
//! 8. Comprehensive cryptographic tamper fuzzing across hash-chained audit log structures.

use umh_crypto::audit::{
    compute_entry_hash, compute_genesis_hash, verify_audit_chain, AuditActor, AuditChainBuilder,
    AuditClientContext, AuditEventType, AuditOutcome, AuditRecord,
};
use umh_crypto::fingerprint::{
    compute_device_id, compute_visual_fingerprint, verify_visual_fingerprint,
    VISUAL_FINGERPRINT_PREFIX,
};
use umh_crypto::hash::{derive_key, hash, hash_hex, keyed_hash};
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_crypto::pairing::{
    DeviceRole, PairingApproval, PairingRequest, PairingSessionManager, PairingState,
    PAIRING_CHALLENGE_TTL_SECS,
};

// ============================================================================
// 1. RFC 8032 Ed25519 Known-Answer Tests (KATs)
// ============================================================================

#[test]
fn test_rfc8032_ed25519_known_answer_vectors() {
    // RFC 8032 Section 7.1 — Test 1: Empty message
    {
        let secret_bytes =
            hex::decode("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
                .expect("Valid hex");
        let expected_public =
            hex::decode("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
                .expect("Valid hex");
        let expected_sig = hex::decode(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
             5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        )
        .expect("Valid hex");

        let mut sec_arr = [0u8; 32];
        sec_arr.copy_from_slice(&secret_bytes);
        let keypair = DeviceIdentityKeypair::from_bytes(&sec_arr, &[0u8; 32]);

        assert_eq!(
            keypair.signing_public().as_slice(),
            expected_public.as_slice()
        );

        let sig = keypair.sign(b"");
        assert_eq!(sig.as_slice(), expected_sig.as_slice());

        let mut pub_arr = [0u8; 32];
        pub_arr.copy_from_slice(&expected_public);
        let mut sig_arr = [0u8; 64];
        sig_arr.copy_from_slice(&expected_sig);

        assert!(DeviceIdentityKeypair::verify(&pub_arr, b"", &sig_arr).is_ok());

        // Negative: non-empty message fails
        assert!(DeviceIdentityKeypair::verify(&pub_arr, b"tampered", &sig_arr).is_err());
    }

    // RFC 8032 Section 7.1 — Test 2: 1-octet message "72" ('r')
    {
        let secret_bytes =
            hex::decode("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb")
                .expect("Valid hex");
        let expected_public =
            hex::decode("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c")
                .expect("Valid hex");
        let expected_sig = hex::decode(
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
             085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        )
        .expect("Valid hex");

        let mut sec_arr = [0u8; 32];
        sec_arr.copy_from_slice(&secret_bytes);
        let keypair = DeviceIdentityKeypair::from_bytes(&sec_arr, &[0u8; 32]);

        assert_eq!(
            keypair.signing_public().as_slice(),
            expected_public.as_slice()
        );

        let msg = b"\x72";
        let sig = keypair.sign(msg);
        assert_eq!(sig.as_slice(), expected_sig.as_slice());

        let mut pub_arr = [0u8; 32];
        pub_arr.copy_from_slice(&expected_public);
        let mut sig_arr = [0u8; 64];
        sig_arr.copy_from_slice(&expected_sig);

        assert!(DeviceIdentityKeypair::verify(&pub_arr, msg, &sig_arr).is_ok());

        // Negative: bit-flipped signature fails strict verification
        sig_arr[0] ^= 0x01;
        assert!(DeviceIdentityKeypair::verify(&pub_arr, msg, &sig_arr).is_err());
    }

    // RFC 8032 Section 7.1 — Test 3: 2-octet message "6162" ('ab')
    {
        let secret_bytes =
            hex::decode("c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7")
                .expect("Valid hex");
        let expected_public =
            hex::decode("fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025")
                .expect("Valid hex");
        let expected_sig = hex::decode(
            "dec15e315f3051dc7dc6b31c3496ceffc227add6f9f459ae1ad63cb662b0d151\
             91e54e08c2a9c60a09f376956f9ccc6c001f3346f531cc747026522756cafa07",
        )
        .expect("Valid hex");

        let mut sec_arr = [0u8; 32];
        sec_arr.copy_from_slice(&secret_bytes);
        let keypair = DeviceIdentityKeypair::from_bytes(&sec_arr, &[0u8; 32]);

        assert_eq!(
            keypair.signing_public().as_slice(),
            expected_public.as_slice()
        );

        let msg = b"ab";
        let sig = keypair.sign(msg);
        assert_eq!(sig.as_slice(), expected_sig.as_slice());

        let mut pub_arr = [0u8; 32];
        pub_arr.copy_from_slice(&expected_public);
        let mut sig_arr = [0u8; 64];
        sig_arr.copy_from_slice(&expected_sig);

        assert!(DeviceIdentityKeypair::verify(&pub_arr, msg, &sig_arr).is_ok());

        // Negative: bit-flipped public key fails verification
        pub_arr[0] ^= 0x01;
        assert!(DeviceIdentityKeypair::verify(&pub_arr, msg, &sig_arr).is_err());
    }
}

// ============================================================================
// 2. RFC 7748 X25519 Known-Answer Tests (KATs)
// ============================================================================

#[test]
fn test_rfc7748_x25519_known_answer_vectors() {
    // RFC 7748 Section 6.1 — Curve25519 Alice & Bob Diffie-Hellman Key Agreement
    let alice_secret_bytes =
        hex::decode("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a")
            .expect("Valid hex");
    let alice_public_expected =
        hex::decode("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a")
            .expect("Valid hex");

    let bob_secret_bytes =
        hex::decode("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb")
            .expect("Valid hex");
    let bob_public_expected =
        hex::decode("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f")
            .expect("Valid hex");

    let shared_secret_expected =
        hex::decode("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742")
            .expect("Valid hex");

    let mut alice_sec_arr = [0u8; 32];
    alice_sec_arr.copy_from_slice(&alice_secret_bytes);
    let alice_keypair = DeviceIdentityKeypair::from_bytes(&[0u8; 32], &alice_sec_arr);

    let mut bob_sec_arr = [0u8; 32];
    bob_sec_arr.copy_from_slice(&bob_secret_bytes);
    let bob_keypair = DeviceIdentityKeypair::from_bytes(&[0u8; 32], &bob_sec_arr);

    // Verify derived public keys match RFC 7748 vectors
    assert_eq!(
        alice_keypair.agreement_public().as_slice(),
        alice_public_expected.as_slice()
    );
    assert_eq!(
        bob_keypair.agreement_public().as_slice(),
        bob_public_expected.as_slice()
    );

    // Alice calculates shared secret with Bob's public key
    let mut bob_pub_arr = [0u8; 32];
    bob_pub_arr.copy_from_slice(&bob_public_expected);
    let alice_shared = alice_keypair.diffie_hellman(&bob_pub_arr);

    // Bob calculates shared secret with Alice's public key
    let mut alice_pub_arr = [0u8; 32];
    alice_pub_arr.copy_from_slice(&alice_public_expected);
    let bob_shared = bob_keypair.diffie_hellman(&alice_pub_arr);

    // Both shared secrets must match each other and the RFC 7748 expected vector
    assert_eq!(alice_shared, bob_shared);
    assert_eq!(alice_shared.as_slice(), shared_secret_expected.as_slice());

    // Mismatched peer public key produces entirely different shared secret
    let mut corrupt_peer_pub = bob_pub_arr;
    corrupt_peer_pub[0] ^= 0x01;
    let mismatched_shared = alice_keypair.diffie_hellman(&corrupt_peer_pub);
    assert_ne!(alice_shared, mismatched_shared);
}

// ============================================================================
// 3. BLAKE3 Official Known-Answer Tests (KATs)
// ============================================================================

#[test]
fn test_blake3_official_known_answer_vectors() {
    // Empty input KAT
    assert_eq!(
        hash_hex(b""),
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );

    // 1-byte null KAT [0x00]
    assert_eq!(
        hash_hex(&[0x00]),
        "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213"
    );

    // 3-byte KAT b"abc"
    assert_eq!(
        hash_hex(b"abc"),
        "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
    );

    // Binary hash output matches hex string
    let abc_digest = hash(b"abc");
    assert_eq!(hex::encode(abc_digest), hash_hex(b"abc"));

    // Keyed hash consistency and non-zero
    let key = [0x55u8; 32];
    let keyed1 = keyed_hash(&key, b"Universal Media Hub payload");
    let keyed2 = keyed_hash(&key, b"Universal Media Hub payload");
    assert_eq!(keyed1, keyed2);
    assert_ne!(keyed1, [0u8; 32]);

    // Key derivation context differentiation
    let ikm = b"Master Keying Material 2026-11-29";
    let subkey1 = derive_key("umh:auth:session:v1", ikm);
    let subkey2 = derive_key("umh:auth:session:v2", ikm);
    assert_ne!(subkey1, subkey2);
}

// ============================================================================
// 4. Short-Code Alphabet Invariants, Normalization & Boundary Fuzzing
// ============================================================================

#[test]
fn test_short_code_charset_and_boundary_fuzzing() {
    let ambiguous_chars = ['0', 'O', 'o', '1', 'I', 'i', 'l'];

    // Generate 200 random short codes and verify invariants
    for _ in 0..200 {
        let code = PairingSessionManager::generate_short_code();
        assert_eq!(code.len(), 9); // "XXXX-XXXX" = 4 + 1 + 4 = 9
        assert_eq!(&code[4..5], "-");

        let left = &code[0..4];
        let right = &code[5..9];

        for ch in code.chars() {
            if ch == '-' {
                continue;
            }
            // Invariant: MUST NOT contain visually ambiguous characters
            assert!(
                !ambiguous_chars.contains(&ch),
                "Short code {code} contains forbidden ambiguous character {ch}"
            );
            // Invariant: Must be uppercase alphanumeric in the defined base32 charset
            assert!(
                ch.is_ascii_uppercase() || ch.is_ascii_digit(),
                "Short code {code} contains non-alphanumeric character {ch}"
            );
        }

        assert_eq!(left.len(), 4);
        assert_eq!(right.len(), 4);
    }
}

#[tokio::test]
async fn test_pairing_normalization_and_malformed_inputs() {
    let manager = PairingSessionManager::new();
    let hub_key = DeviceIdentityKeypair::generate();
    let client_key = DeviceIdentityKeypair::generate();

    let request = PairingRequest {
        device_signing_public: client_key.signing_public(),
        device_agreement_public: client_key.agreement_public(),
        device_name: "Pixel 9 Pro".into(),
        requested_role: DeviceRole::Client,
        client_nonce: [0x77u8; 32],
    };

    let now = 1_000_000;
    let challenge = manager
        .create_challenge(&hub_key, request, now)
        .await
        .expect("Challenge creation succeeds");

    let original_code = challenge.short_code.clone();

    // 1. Lowercase normalization test ("xxxx-xxxx" matches "XXXX-XXXX")
    let lowercase_code = original_code.to_lowercase();
    let info = manager
        .verify_and_lookup_short_code(&lowercase_code, now + 10)
        .await
        .expect("Lowercase short code must normalize and succeed");
    assert_eq!(info.challenge_id, challenge.challenge_id);

    // 2. Unhyphenated normalization test ("XXXXXXXX" matches "XXXX-XXXX")
    let unhyphenated = original_code.replace('-', "");
    let info2 = manager
        .verify_and_lookup_short_code(&unhyphenated, now + 15)
        .await
        .expect("Unhyphenated short code must normalize and succeed");
    assert_eq!(info2.challenge_id, challenge.challenge_id);

    // 3. Mixed case and unhyphenated ("xXxX-xXxX")
    let mixed_case: String = original_code
        .chars()
        .enumerate()
        .map(|(i, c)| {
            if i % 2 == 0 {
                c.to_ascii_lowercase()
            } else {
                c.to_ascii_uppercase()
            }
        })
        .collect();
    let info3 = manager
        .verify_and_lookup_short_code(&mixed_case, now + 20)
        .await
        .expect("Mixed-case short code must normalize and succeed");
    assert_eq!(info3.challenge_id, challenge.challenge_id);

    // 4. Malformed inputs fuzzing: nonexistent codes safely return errors without panic
    let malformed_inputs = [
        "",
        "A",
        "ABC",
        "ABCD",
        "ABCD-",
        "-ABCD",
        "ABCD-EFGH-IJKL",
        "0000-0000",
        "1111-1111",
        "IIII-OOOO",
        "!@#$-%^&*",
        "' OR 1=1--",
        "../../etc/passwd",
        "\0\0\0\0-\0\0\0\0",
        "VERY-LONG-INPUT-DESIGNED-TO-ATTEMPT-BUFFER-OVERFLOW-BOUNDARY-VIOLATION-IN-RUST",
    ];

    for malformed in malformed_inputs {
        let res = manager
            .verify_and_lookup_short_code(malformed, now + 25)
            .await;
        assert!(res.is_err(), "Malformed input '{malformed}' must fail");
    }
}

// ============================================================================
// 5. 3-Strike Lockout & 5-Minute TTL Boundary Fuzzing
// ============================================================================

#[tokio::test]
async fn test_pairing_3_strike_lockout_and_ttl_boundary() {
    let manager = PairingSessionManager::new();
    let hub_key = DeviceIdentityKeypair::generate();
    let client_key = DeviceIdentityKeypair::generate();

    let request = PairingRequest {
        device_signing_public: client_key.signing_public(),
        device_agreement_public: client_key.agreement_public(),
        device_name: "Sony Bravia Android TV".into(),
        requested_role: DeviceRole::Client,
        client_nonce: [0x88u8; 32],
    };

    let start_time = 2_000_000;
    let challenge = manager
        .create_challenge(&hub_key, request, start_time)
        .await
        .expect("Challenge creation succeeds");

    // Strike 1 on this specific challenge
    let err1 = manager
        .verify_challenge_short_code(&challenge.challenge_id, "2222-2222", start_time + 10)
        .await
        .unwrap_err();
    assert!(err1.to_string().contains("Invalid short code"));

    // Strike 2
    let err2 = manager
        .verify_challenge_short_code(&challenge.challenge_id, "3333-3333", start_time + 20)
        .await
        .unwrap_err();
    assert!(err2.to_string().contains("Invalid short code"));

    // Strike 3: Reaches MAX_PAIRING_FAILED_ATTEMPTS (3)
    let err3 = manager
        .verify_challenge_short_code(&challenge.challenge_id, "4444-4444", start_time + 30)
        .await
        .unwrap_err();
    assert!(
        err3.to_string()
            .contains("3 failed verification attempts reached"),
        "Strike 3 must lock the challenge: {err3}"
    );

    // Strike 4: Even submitting the CORRECT code now MUST be rejected because it is locked
    let err4 = manager
        .verify_challenge_short_code(
            &challenge.challenge_id,
            &challenge.short_code,
            start_time + 40,
        )
        .await
        .unwrap_err();
    assert!(
        err4.to_string().contains("locked"),
        "Locked challenge must reject correct code: {err4}"
    );

    // State check
    let state = manager
        .get_challenge_status(&challenge.challenge_id, start_time + 50)
        .await
        .expect("Status query succeeds");
    assert_eq!(state, PairingState::MaxAttemptsExceeded);

    // TTL Boundary Fuzzing
    let client_key2 = DeviceIdentityKeypair::generate();
    let request2 = PairingRequest {
        device_signing_public: client_key2.signing_public(),
        device_agreement_public: client_key2.agreement_public(),
        device_name: "iPad Air".into(),
        requested_role: DeviceRole::Client,
        client_nonce: [0x99u8; 32],
    };

    let ttl_start = 3_000_000;
    let challenge2 = manager
        .create_challenge(&hub_key, request2, ttl_start)
        .await
        .expect("Challenge creation succeeds");

    // Exactly 1 second before TTL expiration (TTL = 300s): MUST SUCCEED
    let info_valid = manager
        .verify_and_lookup_short_code(
            &challenge2.short_code,
            ttl_start + PAIRING_CHALLENGE_TTL_SECS - 1,
        )
        .await
        .expect("Lookup within TTL must succeed");
    assert_eq!(info_valid.remaining_secs, 1);

    // Exactly at TTL expiration (start + 300): MUST FAIL WITH EXPIRED
    let err_expired = manager
        .verify_and_lookup_short_code(
            &challenge2.short_code,
            ttl_start + PAIRING_CHALLENGE_TTL_SECS,
        )
        .await
        .unwrap_err();
    assert!(
        err_expired.to_string().contains("expired"),
        "Lookup at TTL boundary must fail: {err_expired}"
    );

    // Far past expiration: MUST FAIL
    let err_past = manager
        .verify_and_lookup_short_code(&challenge2.short_code, ttl_start + 10_000)
        .await
        .unwrap_err();
    assert!(err_past.to_string().contains("expired"));
}

// ============================================================================
// 6. Enrollment Ticket Forgery, Role Elevation & Replay Prevention
// ============================================================================

#[tokio::test]
async fn test_enrollment_ticket_tamper_fuzzing() {
    let manager = PairingSessionManager::new();
    let hub_key = DeviceIdentityKeypair::generate();
    let client_key = DeviceIdentityKeypair::generate();

    let request = PairingRequest {
        device_signing_public: client_key.signing_public(),
        device_agreement_public: client_key.agreement_public(),
        device_name: "Desktop Workstation".into(),
        requested_role: DeviceRole::Client,
        client_nonce: [0x42u8; 32],
    };

    let now = 4_000_000;
    let challenge = manager
        .create_challenge(&hub_key, request, now)
        .await
        .expect("Challenge creation succeeds");

    let approval = PairingApproval {
        challenge_id: challenge.challenge_id.clone(),
        assigned_account_id: "acc_usr_admin_01".into(),
        assigned_role: DeviceRole::Client,
        granted_root_ids: vec!["root_media_01".into()],
    };

    let ticket = manager
        .approve_challenge(&hub_key, approval, now + 10)
        .await
        .expect("Challenge approval succeeds");

    // 1. Legitimate ticket passes verification
    assert!(PairingSessionManager::verify_enrollment_ticket(
        &hub_key.signing_public(),
        &ticket,
        now + 100
    )
    .is_ok());

    // 2. Tamper: Role elevation attack (Client -> StorageNode)
    let mut role_elevation = ticket.clone();
    role_elevation.assigned_role = DeviceRole::StorageNode;
    assert!(
        PairingSessionManager::verify_enrollment_ticket(
            &hub_key.signing_public(),
            &role_elevation,
            now + 100
        )
        .is_err(),
        "Role elevation tampering MUST fail verification"
    );

    // 3. Tamper: Unauthorized account reassignment
    let mut account_tamper = ticket.clone();
    account_tamper.assigned_account_id = "acc_usr_superadmin".into();
    assert!(
        PairingSessionManager::verify_enrollment_ticket(
            &hub_key.signing_public(),
            &account_tamper,
            now + 100
        )
        .is_err(),
        "Account ID tampering MUST fail verification"
    );

    // 4. Tamper: Unauthorized storage root expansion
    let mut root_tamper = ticket.clone();
    root_tamper
        .granted_root_ids
        .push("root_confidential_vault".into());
    assert!(
        PairingSessionManager::verify_enrollment_ticket(
            &hub_key.signing_public(),
            &root_tamper,
            now + 100
        )
        .is_err(),
        "Storage root tampering MUST fail verification"
    );

    // 5. Tamper: Expiration boundary check
    assert!(
        PairingSessionManager::verify_enrollment_ticket(
            &hub_key.signing_public(),
            &ticket,
            ticket.expires_at_epoch_secs + 1
        )
        .is_err(),
        "Expired ticket MUST fail verification"
    );

    // 6. Tamper: Signature bit flip
    let mut sig_flip = ticket.clone();
    sig_flip.hub_signature[0] ^= 0x01;
    assert!(
        PairingSessionManager::verify_enrollment_ticket(
            &hub_key.signing_public(),
            &sig_flip,
            now + 100
        )
        .is_err(),
        "Bit-flipped signature MUST fail verification"
    );

    // 7. Tamper: Wrong Hub verifying key
    let imposter_hub = DeviceIdentityKeypair::generate();
    assert!(
        PairingSessionManager::verify_enrollment_ticket(
            &imposter_hub.signing_public(),
            &ticket,
            now + 100
        )
        .is_err(),
        "Verification by imposter hub MUST fail"
    );
}

// ============================================================================
// 7. Visual Fingerprint Format Validation & Fuzzing
// ============================================================================

#[test]
fn test_visual_fingerprint_boundary_and_fuzzing() {
    // 1. Boundary key vectors: all zeros and all ones
    let zeros_pk = [0x00u8; 32];
    let ones_pk = [0xFFu8; 32];

    let fp_zeros = compute_visual_fingerprint(&zeros_pk);
    let fp_ones = compute_visual_fingerprint(&ones_pk);

    assert_eq!(fp_zeros.len(), 22);
    assert_eq!(fp_ones.len(), 22);
    assert!(fp_zeros.starts_with(VISUAL_FINGERPRINT_PREFIX));
    assert!(fp_ones.starts_with(VISUAL_FINGERPRINT_PREFIX));
    assert_ne!(fp_zeros, fp_ones);

    assert!(verify_visual_fingerprint(&zeros_pk, &fp_zeros));
    assert!(verify_visual_fingerprint(&ones_pk, &fp_ones));

    // 2. Format validation: UMH-DEV-XXXX-XXXX-XXXX
    let test_key = [0x42u8; 32];
    let fp = compute_visual_fingerprint(&test_key);
    let parts: Vec<&str> = fp.split('-').collect();
    assert_eq!(parts.len(), 5);
    assert_eq!(parts[0], "UMH");
    assert_eq!(parts[1], "DEV");
    assert_eq!(parts[2].len(), 4);
    assert_eq!(parts[3].len(), 4);
    assert_eq!(parts[4].len(), 4);

    // Check each character is uppercase hex
    for chunk in &parts[2..5] {
        for ch in chunk.chars() {
            assert!(
                ch.is_ascii_hexdigit() && (!ch.is_alphabetic() || ch.is_ascii_uppercase()),
                "Character {ch} in fingerprint {fp} is not uppercase hex"
            );
        }
    }

    // 3. Constant-time verification fuzzing: mutating ANY character fails
    let fp_bytes = fp.into_bytes();
    for i in 0..fp_bytes.len() {
        let mut corrupted = fp_bytes.clone();
        // Mutate character
        corrupted[i] = if corrupted[i] == b'A' { b'B' } else { b'A' };
        let corrupted_str = String::from_utf8(corrupted).expect("Valid utf8");
        assert!(
            !verify_visual_fingerprint(&test_key, &corrupted_str),
            "Corrupted fingerprint at index {i} must not verify"
        );
    }

    // Length alterations
    assert!(!verify_visual_fingerprint(&test_key, ""));
    assert!(!verify_visual_fingerprint(&test_key, "UMH-DEV-1234"));
    assert!(!verify_visual_fingerprint(
        &test_key,
        "UMH-DEV-1234-5678-90AB-CDEF"
    ));

    // Device ID is canonical lowercase 64-char hex
    let dev_id = compute_device_id(&test_key);
    assert_eq!(dev_id.len(), 64);
    assert_eq!(dev_id, dev_id.to_lowercase());
}

// ============================================================================
// 8. Hash-Chained Audit Log Cryptographic Tamper & Boundary Fuzzing
// ============================================================================

fn sample_fuzz_context() -> AuditClientContext {
    AuditClientContext {
        client_ip: "192.168.1.50".into(),
        device_fingerprint: Some("UMH-DEV-7F3A-9C12-E4B8".into()),
        connection_tier: "DirectLAN".into(),
    }
}

#[test]
fn test_audit_chain_tamper_fuzzing_comprehensive() {
    let host_id = "umh-host-prod-primary-01";
    let mut builder = AuditChainBuilder::new(host_id);

    let events = [
        AuditEventType::AuthLoginSuccess,
        AuditEventType::DevicePairingConfirmed,
        AuditEventType::StorageRootEnrolled,
        AuditEventType::FileCreated,
        AuditEventType::ShareTokenCreated,
        AuditEventType::UserRoleModified,
    ];

    let base_time_ms = 1_700_000_000_000;

    for (i, evt) in events.iter().enumerate() {
        let record = builder.append(
            base_time_ms + (i as u64 * 1000),
            AuditActor::Account {
                account_id: "acc_usr_admin".into(),
                profile_id: None,
            },
            *evt,
            format!("urn:umh:resource:{i}"),
            sample_fuzz_context(),
            AuditOutcome::Success,
            format!(r#"{{"step":{i},"status":"active"}}"#),
        );
        assert_eq!(record.sequence_number, i as u64);
    }

    let records: Vec<AuditRecord> = builder.records().to_vec();
    assert_eq!(records.len(), 6);

    // 1. Untampered chain verifies successfully
    let valid_res = verify_audit_chain(host_id, &records);
    assert!(valid_res.is_valid);
    assert_eq!(valid_res.total_records_verified, 6);
    assert_eq!(valid_res.broken_sequence_number, None);

    // 2. Empty chain verification
    let empty_res = verify_audit_chain(host_id, &[]);
    assert!(empty_res.is_valid);
    assert_eq!(empty_res.total_records_verified, 0);

    // 3. Wrong host_id verification fails at genesis hash (Record 0)
    let wrong_host_res = verify_audit_chain("imposter-host-id", &records);
    assert!(!wrong_host_res.is_valid);
    assert_eq!(wrong_host_res.broken_sequence_number, Some(0));
    assert!(wrong_host_res
        .failure_reason
        .unwrap()
        .contains("prev_chain_hash does not match expected parent hash"));

    // 4. Field Mutation Fuzzing across every record
    for target_idx in 0..records.len() {
        // Mutate Actor
        {
            let mut tampered = records.clone();
            tampered[target_idx].actor = AuditActor::Anonymous;
            let res = verify_audit_chain(host_id, &tampered);
            assert!(!res.is_valid);
            assert_eq!(res.broken_sequence_number, Some(target_idx as u64));
            assert!(res
                .failure_reason
                .unwrap()
                .contains("Tampered audit record payload"));
        }

        // Mutate EventType
        {
            let mut tampered = records.clone();
            tampered[target_idx].event_type = AuditEventType::AuthLoginFailure;
            let res = verify_audit_chain(host_id, &tampered);
            assert!(!res.is_valid);
            assert_eq!(res.broken_sequence_number, Some(target_idx as u64));
            assert!(res
                .failure_reason
                .unwrap()
                .contains("Tampered audit record payload"));
        }

        // Mutate Outcome
        {
            let mut tampered = records.clone();
            tampered[target_idx].outcome = AuditOutcome::Denied {
                reason: "Unauthorized access".into(),
            };
            let res = verify_audit_chain(host_id, &tampered);
            assert!(!res.is_valid);
            assert_eq!(res.broken_sequence_number, Some(target_idx as u64));
            assert!(res
                .failure_reason
                .unwrap()
                .contains("Tampered audit record payload"));
        }

        // Mutate Resource URN
        {
            let mut tampered = records.clone();
            tampered[target_idx].resource_urn = "urn:umh:tampered:unauthorized".into();
            let res = verify_audit_chain(host_id, &tampered);
            assert!(!res.is_valid);
            assert_eq!(res.broken_sequence_number, Some(target_idx as u64));
            assert!(res
                .failure_reason
                .unwrap()
                .contains("Tampered audit record payload"));
        }

        // Mutate Client Context IP
        {
            let mut tampered = records.clone();
            tampered[target_idx].client_context.client_ip = "10.0.0.99".into();
            let res = verify_audit_chain(host_id, &tampered);
            assert!(!res.is_valid);
            assert_eq!(res.broken_sequence_number, Some(target_idx as u64));
            assert!(res
                .failure_reason
                .unwrap()
                .contains("Tampered audit record payload"));
        }

        // Mutate Details JSON payload
        {
            let mut tampered = records.clone();
            tampered[target_idx].details_json = r#"{"injected":"unauthorized"}"#.into();
            let res = verify_audit_chain(host_id, &tampered);
            assert!(!res.is_valid);
            assert_eq!(res.broken_sequence_number, Some(target_idx as u64));
            assert!(res
                .failure_reason
                .unwrap()
                .contains("Tampered audit record payload"));
        }
    }

    // 5. Structural Attack Fuzzing: Row deletion in middle
    {
        let mut tampered = records.clone();
        tampered.remove(2); // Remove 3rd record
        let res = verify_audit_chain(host_id, &tampered);
        assert!(!res.is_valid);
        // Sequence jumped from 1 to 3, broken at sequence 3
        assert_eq!(res.broken_sequence_number, Some(3));
        assert!(res
            .failure_reason
            .unwrap()
            .contains("Sequence gap or reordering detected"));
    }

    // 6. Structural Attack Fuzzing: Row reordering / swap
    {
        let mut tampered = records.clone();
        tampered.swap(1, 2);
        let res = verify_audit_chain(host_id, &tampered);
        assert!(!res.is_valid);
        assert_eq!(res.broken_sequence_number, Some(2));
    }

    // 7. Structural Attack Fuzzing: Timestamp rollback
    {
        let mut tampered = records.clone();
        // Set timestamp of record 3 earlier than record 2
        tampered[3].timestamp_utc_ms = tampered[2].timestamp_utc_ms - 1;
        // Even if we update entry_hash using canonical serialization for record 3
        let canonical_bytes = tampered[3].canonical_bytes();
        let recomputed_hash = compute_entry_hash(&tampered[3].prev_chain_hash, &canonical_bytes);
        tampered[3].entry_hash = recomputed_hash;

        let res = verify_audit_chain(host_id, &tampered);
        assert!(!res.is_valid);
        assert_eq!(res.broken_sequence_number, Some(3));
        assert!(res
            .failure_reason
            .unwrap()
            .contains("Timestamp rollback detected"));
    }

    // 8. Genesis hash check
    let expected_genesis = compute_genesis_hash(host_id);
    assert_eq!(records[0].prev_chain_hash, expected_genesis);
}
