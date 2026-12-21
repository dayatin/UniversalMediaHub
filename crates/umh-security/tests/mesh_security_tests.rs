//! Integration tests for `aud`/`exp`/`jti` replay protection, Ed25519 key rotation,
//! and signed offline revocation propagation (`Subphase 7.1.2`).

use umh_crypto::DeviceIdentityKeypair;
use umh_security::{KeyRotationRing, MeshTokenVerifier, SecurityTokenError, TokenClaims};

fn make_claims(jti: &str, sub: &str, aud: &str, exp_secs: u64) -> TokenClaims {
    TokenClaims {
        jti: jti.to_string(),
        sub: sub.to_string(),
        aud: aud.to_string(),
        scopes: vec!["media:stream".to_string(), "files:read".to_string()],
        iat_secs: 1_000,
        exp_secs,
        key_id: String::new(),
    }
}

#[test]
fn verifier_enforces_aud_exp_scope_and_jti_replay_protection() {
    let kp = DeviceIdentityKeypair::generate();
    let ring = KeyRotationRing::new("key-v1", kp);
    let mut verifier = MeshTokenVerifier::new(ring);

    let tok = verifier
        .ring
        .sign_token(make_claims("jti-1", "user-alice", "node-nas-1", 2_000))
        .expect("sign");

    // Wrong audience rejected
    assert!(matches!(
        verifier.verify_token(&tok, "node-other", "media:stream", 1_500, true),
        Err(SecurityTokenError::AudienceMismatch { .. })
    ));

    // Missing scope rejected
    assert!(matches!(
        verifier.verify_token(&tok, "node-nas-1", "admin:write", 1_500, true),
        Err(SecurityTokenError::MissingScope(_))
    ));

    // Expired rejected
    assert!(matches!(
        verifier.verify_token(&tok, "node-nas-1", "media:stream", 2_001, true),
        Err(SecurityTokenError::Expired { .. })
    ));

    // Valid first use succeeds
    verifier
        .verify_token(&tok, "node-nas-1", "media:stream", 1_500, true)
        .expect("valid first use");

    // Second use of same jti rejected as replay
    assert_eq!(
        verifier.verify_token(&tok, "node-nas-1", "media:stream", 1_501, true),
        Err(SecurityTokenError::ReplayDetected("jti-1".to_string()))
    );
}

#[test]
fn key_rotation_honors_grace_period_and_offline_revocation_propagates_safely() {
    let kp_v1 = DeviceIdentityKeypair::generate();
    let kp_v2 = DeviceIdentityKeypair::generate();
    let mut verifier = MeshTokenVerifier::new(KeyRotationRing::new("key-v1", kp_v1));

    let tok_v1 = verifier
        .ring
        .sign_token(make_claims("jti-v1", "device-phone-1", "node-nas-1", 5_000))
        .expect("sign v1");

    // Rotate to key-v2 at t=1500 with 300s grace period (valid until 1800)
    verifier.ring.rotate("key-v2", kp_v2, 1_500, 300);

    // Still valid during grace window
    verifier
        .verify_token(&tok_v1, "node-nas-1", "files:read", 1_700, false)
        .expect("accepted in grace period");

    // Rejected once grace period expires
    assert!(matches!(
        verifier.verify_token(&tok_v1, "node-nas-1", "files:read", 1_801, false),
        Err(SecurityTokenError::UnknownOrExpiredKey(_))
    ));

    // Issue token with new active key-v2
    let tok_v2 = verifier
        .ring
        .sign_token(make_claims("jti-v2", "device-phone-1", "node-nas-1", 5_000))
        .expect("sign v2");
    verifier
        .verify_token(&tok_v2, "node-nas-1", "files:read", 1_900, false)
        .expect("v2 valid");

    // Sign offline revocation entry & propagate to ledger
    let rev = verifier
        .ring
        .sign_revocation("device-phone-1", 1_950, "Device lost")
        .expect("sign revocation");
    let applied = verifier
        .revocations
        .merge_verified(std::slice::from_ref(&rev), &verifier.ring, 1_955)
        .expect("merge revocation");
    assert_eq!(applied, 1);

    // Token for revoked subject is now rejected immediately
    assert_eq!(
        verifier.verify_token(&tok_v2, "node-nas-1", "files:read", 1_960, false),
        Err(SecurityTokenError::SubjectRevoked(
            "device-phone-1".to_string()
        ))
    );

    // Forged revocation signature is rejected
    let mut forged = rev;
    forged.reason = "Tampered reason".to_string();
    assert_eq!(
        verifier
            .revocations
            .merge_verified(&[forged], &verifier.ring, 1_965),
        Err(SecurityTokenError::InvalidSignature)
    );
}
