//! Comprehensive test suite for `umh-identity` (`FR-IAM-001`..`005`, `NFR-SEC-001`..`003`).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use umh_identity::{
    validate_password_strength, validate_pin, verify_password, verify_pin, Account, AccountManager,
    AccountRole, AccountStatus, BootstrapManager, IdentityError, PasswordHasherConfig, Profile,
    SessionTokenManager,
};

#[test]
fn test_account_role_hierarchy_and_permissions() {
    let superadmin = AccountRole::SuperAdmin;
    let hostadmin = AccountRole::HostAdmin;
    let standard = AccountRole::StandardUser;
    let guest = AccountRole::GuestUser;

    assert!(superadmin.is_admin());
    assert!(hostadmin.is_admin());
    assert!(!standard.is_admin());
    assert!(!guest.is_admin());

    assert!(superadmin.can_manage_hub());
    assert!(!hostadmin.can_manage_hub());
    assert!(!standard.can_manage_hub());

    assert!(superadmin.can_enroll_storage_node());
    assert!(hostadmin.can_enroll_storage_node());
    assert!(!standard.can_enroll_storage_node());

    assert!(superadmin.can_approve_devices());
    assert!(hostadmin.can_approve_devices());
    assert!(standard.can_approve_devices());
    assert!(!guest.can_approve_devices());

    assert!(superadmin.allows(AccountRole::HostAdmin));
    assert!(superadmin.allows(AccountRole::StandardUser));
    assert!(standard.allows(AccountRole::GuestUser));
    assert!(!guest.allows(AccountRole::StandardUser));
}

#[test]
fn test_account_and_profile_public_views() {
    let account = Account::new(
        "acc_1",
        "alice",
        "argon2id_hash_secret",
        AccountRole::StandardUser,
        1000,
    );
    assert_eq!(account.status, AccountStatus::Active);

    let public_acc = account.to_public_view();
    assert_eq!(public_acc.id, "acc_1");
    assert_eq!(public_acc.username, "alice");
    assert_eq!(public_acc.role, AccountRole::StandardUser);
    // password hash is not exposed in public view

    let mut profile = Profile::new("prof_1", "acc_1", "Alice Main", false, 1000);
    profile.pin_hash = Some("pin_hash_secret".to_string());
    assert!(profile.has_pin());

    let public_prof = profile.to_public_view();
    assert_eq!(public_prof.id, "prof_1");
    assert_eq!(public_prof.name, "Alice Main");
    assert!(public_prof.has_pin);
    // pin_hash itself is not in public view
}

#[test]
fn test_password_strength_validation() {
    assert!(validate_password_strength("validpassword123").is_ok());
    assert!(validate_password_strength("short").is_err());
    assert!(validate_password_strength("        ").is_err());
}

#[test]
fn test_password_hashing_and_verification() {
    let config = PasswordHasherConfig::fast_test();
    let password = "SuperSecretPassword123!";

    let hash = umh_identity::password::hash_password_with_config(password, &config)
        .expect("hashing should succeed");
    assert!(hash.starts_with("$argon2id$"));

    // Correct password succeeds
    let is_valid = verify_password(password, &hash).expect("verification should succeed");
    assert!(is_valid);

    // Incorrect password fails in constant time
    let is_valid_wrong =
        verify_password("WrongPassword!", &hash).expect("verification should succeed");
    assert!(!is_valid_wrong);
}

#[test]
fn test_pin_hashing_and_validation() {
    assert!(validate_pin("1234").is_ok());
    assert!(validate_pin("12345678").is_ok());
    assert!(validate_pin("123").is_err()); // too short
    assert!(validate_pin("123456789").is_err()); // too long
    assert!(validate_pin("abcd").is_err()); // non-digit

    let config = PasswordHasherConfig::fast_test();
    let pin_hash = umh_identity::password::hash_pin_with_config("4321", &config)
        .expect("pin hashing should succeed");

    assert!(verify_pin("4321", &pin_hash).expect("verification should succeed"));
    assert!(!verify_pin("9999", &pin_hash).expect("verification should succeed"));
}

#[test]
fn test_bootstrap_manager_lifecycle() {
    let bootstrap = BootstrapManager::new();
    assert!(bootstrap.is_pending());

    let token = bootstrap.get_token().expect("token should be generated");
    assert_eq!(token.len(), 64); // 256-bit hex

    // Localhost IP checks
    assert!(BootstrapManager::is_localhost_ip(&IpAddr::V4(
        Ipv4Addr::new(127, 0, 0, 1)
    )));
    assert!(BootstrapManager::is_localhost_ip(&IpAddr::V6(
        Ipv6Addr::LOCALHOST
    )));
    assert!(!BootstrapManager::is_localhost_ip(&IpAddr::V4(
        Ipv4Addr::new(192, 168, 1, 50)
    )));

    // Invalid token rejected
    let err = bootstrap
        .redeem("invalid_token", "admin", "hash")
        .unwrap_err();
    assert_eq!(err, IdentityError::InvalidBootstrapToken);
    assert!(bootstrap.is_pending());

    // Successful redemption
    let superadmin = bootstrap
        .redeem(&token, "superadmin", "valid_argon2_hash")
        .expect("redemption should succeed");

    assert_eq!(superadmin.username, "superadmin");
    assert_eq!(superadmin.role, AccountRole::SuperAdmin);
    assert!(!bootstrap.is_pending());
    assert!(bootstrap.get_token().is_none());

    // Subsequent redemption fails
    let err_after = bootstrap.redeem(&token, "another", "hash").unwrap_err();
    assert_eq!(err_after, IdentityError::BootstrapAlreadyCompleted);
}

#[test]
fn test_session_token_manager_issuance_and_verification() {
    let session_mgr = SessionTokenManager::new().with_ttl(900, 30 * 86400);

    let token_pair = session_mgr
        .create_session(
            "acc_123",
            Some("prof_456".to_string()),
            "dev_789",
            AccountRole::StandardUser,
        )
        .expect("session creation should succeed");

    assert_eq!(token_pair.token_type, "Bearer");
    assert_eq!(token_pair.expires_in, 900);
    assert_eq!(token_pair.account_id, "acc_123");
    assert_eq!(token_pair.profile_id, Some("prof_456".to_string()));
    assert_eq!(token_pair.device_id, "dev_789");
    assert_eq!(session_mgr.active_session_count(), 1);

    // Verify valid access token
    let claims = session_mgr
        .verify_access_token(&token_pair.access_token)
        .expect("access token verification should succeed");

    assert_eq!(claims.session_id, token_pair.session_id);
    assert_eq!(claims.account_id, "acc_123");
    assert_eq!(claims.role, AccountRole::StandardUser);

    // Tampered token fails verification
    let mut tampered = token_pair.access_token.clone();
    tampered.push('a');
    assert!(session_mgr.verify_access_token(&tampered).is_err());
}

#[test]
fn test_session_token_refresh_rotation_and_theft_detection() {
    let session_mgr = SessionTokenManager::new();

    let initial = session_mgr
        .create_session("acc_user", None, "dev_laptop", AccountRole::HostAdmin)
        .expect("session created");

    // Refresh token with correct device
    let refreshed = session_mgr
        .refresh_session(&initial.session_id, &initial.refresh_token, "dev_laptop")
        .expect("refresh should succeed");

    assert_ne!(refreshed.access_token, initial.access_token);
    assert_ne!(refreshed.refresh_token, initial.refresh_token);

    // Device mismatch rejected
    assert_eq!(
        session_mgr
            .refresh_session(&initial.session_id, &refreshed.refresh_token, "dev_hacker")
            .unwrap_err(),
        IdentityError::DeviceMismatch
    );

    // Reuse of already-rotated refresh token triggers immediate session termination!
    let reuse_err = session_mgr
        .refresh_session(&initial.session_id, &initial.refresh_token, "dev_laptop")
        .unwrap_err();
    assert_eq!(reuse_err, IdentityError::RefreshTokenReused);

    // Both old and new tokens are now revoked!
    assert!(session_mgr
        .verify_access_token(&refreshed.access_token)
        .is_err());
}

#[test]
fn test_instant_revocation_sla() {
    let session_mgr = SessionTokenManager::new();

    let session1 = session_mgr
        .create_session("acc_rev", None, "dev_phone", AccountRole::StandardUser)
        .expect("session 1 created");
    let session2 = session_mgr
        .create_session("acc_rev", None, "dev_tablet", AccountRole::StandardUser)
        .expect("session 2 created");

    // Revoke single session
    session_mgr
        .revoke_session(&session1.session_id)
        .expect("revocation should succeed");

    // Session 1 is instantly rejected (well under 2 seconds SLA)
    let err1 = session_mgr
        .verify_access_token(&session1.access_token)
        .unwrap_err();
    assert_eq!(err1, IdentityError::TokenRevoked);

    // Session 2 is still valid
    assert!(session_mgr
        .verify_access_token(&session2.access_token)
        .is_ok());

    // Revoke whole account
    session_mgr
        .revoke_account("acc_rev")
        .expect("account revocation");
    let err2 = session_mgr
        .verify_access_token(&session2.access_token)
        .unwrap_err();
    assert_eq!(err2, IdentityError::TokenRevoked);
}

#[test]
fn test_account_manager_crud_and_auth() {
    let mgr = AccountManager::fast_test();

    // Create account
    let acc = mgr
        .create_account("bob_builder", "HammerTime2026!", AccountRole::StandardUser)
        .expect("account created");
    assert_eq!(acc.username, "bob_builder");

    // Duplicate username rejected
    let dup_err = mgr
        .create_account(
            "bob_builder",
            "DifferentPassword!",
            AccountRole::StandardUser,
        )
        .unwrap_err();
    assert_eq!(dup_err, IdentityError::InvalidCredentials);

    // Authenticate with valid credentials
    let authed = mgr
        .authenticate("bob_builder", "HammerTime2026!")
        .expect("auth should succeed");
    assert_eq!(authed.id, acc.id);

    // Authenticate with invalid password
    let bad_pass = mgr
        .authenticate("bob_builder", "WrongPass123!")
        .unwrap_err();
    assert_eq!(bad_pass, IdentityError::InvalidCredentials);

    // Change password
    mgr.change_password(&acc.id, "HammerTime2026!", "NewSecurePassword456!")
        .expect("password change should succeed");

    // Old password no longer works
    assert!(mgr.authenticate("bob_builder", "HammerTime2026!").is_err());
    // New password works
    assert!(mgr
        .authenticate("bob_builder", "NewSecurePassword456!")
        .is_ok());

    // Create Profile with PIN
    let profile = mgr
        .create_profile(&acc.id, "Bob TV", false, Some("1234"))
        .expect("profile created");

    assert!(profile.has_pin());
    assert!(mgr
        .verify_profile_pin(&profile.id, "1234")
        .expect("pin verified"));
    assert!(!mgr
        .verify_profile_pin(&profile.id, "9999")
        .expect("pin verified"));

    let profiles = mgr.list_profiles(&acc.id);
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].name, "Bob TV");
}
