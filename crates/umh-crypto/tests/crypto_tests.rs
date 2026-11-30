//! Comprehensive integration tests for `umh-crypto`.
//!
//! Validates device identity keypairs, Diffie-Hellman key agreement, BLAKE3 fingerprints,
//! signature verification, memory keystore, and encrypted file keystore lifecycle.

#![forbid(unsafe_code)]

use std::time::{SystemTime, UNIX_EPOCH};
use umh_crypto::{
    compute_device_id, compute_visual_fingerprint, derive_key, hash, hash_hex, keyed_hash,
    verify_visual_fingerprint, DeviceIdentityKeypair, DeviceKeystore, EncryptedFileKeystore,
    MemoryKeystore, KEYSTORE_MAGIC_V1,
};

#[test]
fn test_blake3_standard_test_vectors() {
    // Official BLAKE3 test vector for empty string
    let empty_hash = hash(b"");
    let empty_hex = hex::encode(empty_hash);
    assert_eq!(
        empty_hex,
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );

    // Hash hex matches byte hash
    assert_eq!(hash_hex(b""), empty_hex);

    // Known key derivation test
    let ikm = b"secret-ikm-data";
    let subkey1 = derive_key("context-a", ikm);
    let subkey2 = derive_key("context-b", ikm);
    assert_ne!(subkey1, subkey2);

    // Keyed hash authentication
    let key = [0x5au8; 32];
    let mac = keyed_hash(&key, b"data payload");
    assert_ne!(mac, [0u8; 32]);
}

#[test]
fn test_device_keypair_and_fingerprint_pipeline() {
    let keypair = DeviceIdentityKeypair::generate();
    let signing_pk = keypair.signing_public();
    let agreement_pk = keypair.agreement_public();

    assert_ne!(signing_pk, [0u8; 32]);
    assert_ne!(agreement_pk, [0u8; 32]);

    let dev_id = keypair.device_id();
    assert_eq!(dev_id, compute_device_id(&signing_pk));
    assert_eq!(dev_id.len(), 64);

    let visual_fp = keypair.visual_fingerprint();
    assert_eq!(visual_fp, compute_visual_fingerprint(&signing_pk));
    assert!(visual_fp.starts_with("UMH-DEV-"));
    assert!(verify_visual_fingerprint(&signing_pk, &visual_fp));

    let pub_id = keypair.public_identity();
    assert_eq!(pub_id.device_id, dev_id);
    assert_eq!(pub_id.visual_fingerprint, visual_fp);
    assert_eq!(pub_id.signing_public, signing_pk);
    assert_eq!(pub_id.agreement_public, agreement_pk);
}

#[test]
fn test_ed25519_digital_signature_lifecycle() {
    let device = DeviceIdentityKeypair::generate();
    let payload = b"Universal Media Hub device pairing admission ticket #1024";

    let signature = device.sign(payload);
    assert_eq!(signature.len(), 64);

    // 1. Valid signature passes
    assert!(DeviceIdentityKeypair::verify(&device.signing_public(), payload, &signature).is_ok());

    // 2. Tampered payload fails
    let tampered_payload = b"Universal Media Hub device pairing admission ticket #1025";
    assert!(
        DeviceIdentityKeypair::verify(&device.signing_public(), tampered_payload, &signature)
            .is_err()
    );

    // 3. Corrupted signature fails
    let mut corrupt_signature = signature;
    corrupt_signature[0] ^= 0xff;
    assert!(
        DeviceIdentityKeypair::verify(&device.signing_public(), payload, &corrupt_signature)
            .is_err()
    );

    // 4. Different device public key fails
    let intruder = DeviceIdentityKeypair::generate();
    assert!(
        DeviceIdentityKeypair::verify(&intruder.signing_public(), payload, &signature).is_err()
    );

    // 5. Malformed public key bytes fail cleanly
    let malformed_pk = [0u8; 32]; // invalid Ed25519 point
    let res = DeviceIdentityKeypair::verify(&malformed_pk, payload, &signature);
    assert!(res.is_err());
}

#[test]
fn test_x25519_diffie_hellman_e2e_agreement() {
    let alice = DeviceIdentityKeypair::generate();
    let bob = DeviceIdentityKeypair::generate();
    let charlie = DeviceIdentityKeypair::generate();

    let shared_ab = alice.diffie_hellman(&bob.agreement_public());
    let shared_ba = bob.diffie_hellman(&alice.agreement_public());

    // Symmetric key agreement holds
    assert_eq!(shared_ab, shared_ba);
    assert_ne!(shared_ab, [0u8; 32]);

    // Third-party eavesdropper cannot derive the same secret
    let shared_ac = alice.diffie_hellman(&charlie.agreement_public());
    assert_ne!(shared_ab, shared_ac);
}

#[tokio::test]
async fn test_memory_keystore_crud() {
    let keystore = MemoryKeystore::new();

    // Initially empty
    assert!(keystore.get_public_identity().await.unwrap().is_none());

    // Load or generate creates new keypair
    let kp1 = keystore.load_or_generate().await.unwrap();
    let pub_id = keystore
        .get_public_identity()
        .await
        .unwrap()
        .expect("identity present");
    assert_eq!(pub_id.device_id, kp1.device_id());

    // Subsequent call returns identical keypair
    let kp2 = keystore.load_or_generate().await.unwrap();
    assert_eq!(kp1.device_id(), kp2.device_id());
    assert_eq!(kp1.signing_public(), kp2.signing_public());
    assert_eq!(kp1.agreement_public(), kp2.agreement_public());

    // Delete removes keypair
    keystore.delete_keypair().await.unwrap();
    assert!(keystore.get_public_identity().await.unwrap().is_none());
}

#[tokio::test]
async fn test_encrypted_file_keystore_lifecycle() {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let temp_dir = std::env::temp_dir().join(format!("umh_keystore_test_{now}"));
    let keystore_path = temp_dir.join("device_identity.keystore");

    let master_passphrase = b"super-secret-user-master-passphrase-2026";
    let keystore = EncryptedFileKeystore::with_derived_key(&keystore_path, master_passphrase);

    // 1. Initial state: file does not exist
    assert!(keystore.get_public_identity().await.unwrap().is_none());

    // 2. Generate and store
    let keypair = keystore.load_or_generate().await.unwrap();
    let dev_id = keypair.device_id();
    let signing_pk = keypair.signing_public();
    let agreement_pk = keypair.agreement_public();

    // 3. Verify file exists and has magic header
    assert!(tokio::fs::try_exists(&keystore_path).await.unwrap());
    let raw_file = tokio::fs::read(&keystore_path).await.unwrap();
    assert!(raw_file.len() > KEYSTORE_MAGIC_V1.len() + 12 + 16);
    assert_eq!(&raw_file[..KEYSTORE_MAGIC_V1.len()], KEYSTORE_MAGIC_V1);

    // 4. Reload from disk using identical key
    let keystore_reloaded =
        EncryptedFileKeystore::with_derived_key(&keystore_path, master_passphrase);
    let loaded_keypair = keystore_reloaded.load_or_generate().await.unwrap();

    assert_eq!(loaded_keypair.device_id(), dev_id);
    assert_eq!(loaded_keypair.signing_public(), signing_pk);
    assert_eq!(loaded_keypair.agreement_public(), agreement_pk);

    // 5. Test signatures cross-reload
    let msg = b"cross-reload verification test";
    let sig = loaded_keypair.sign(msg);
    assert!(DeviceIdentityKeypair::verify(&signing_pk, msg, &sig).is_ok());

    // 6. Decryption with wrong key fails with UMHError::Crypto
    let wrong_passphrase = b"incorrect-passphrase-attempt-2026";
    let keystore_intruder =
        EncryptedFileKeystore::with_derived_key(&keystore_path, wrong_passphrase);
    let err = keystore_intruder.load_or_generate().await;
    assert!(err.is_err());
    let err_msg = err.err().unwrap().to_string();
    assert!(err_msg.contains("Cryptographic error") || err_msg.contains("Keystore decryption"));

    // 7. Tampered ciphertext fails authentication tag check
    let mut tampered_file = raw_file.clone();
    let last_byte_idx = tampered_file.len() - 1;
    tampered_file[last_byte_idx] ^= 0x01;
    tokio::fs::write(&keystore_path, tampered_file)
        .await
        .unwrap();

    let tamper_err = keystore_reloaded.load_or_generate().await;
    assert!(tamper_err.is_err());

    // 8. Delete keypair cleans up file
    keystore_reloaded.delete_keypair().await.unwrap();
    assert!(!tokio::fs::try_exists(&keystore_path).await.unwrap());

    // Clean up test directory
    let _ = tokio::fs::remove_dir_all(&temp_dir).await;
}
