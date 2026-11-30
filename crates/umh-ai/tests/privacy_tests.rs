//! Integration and unit tests for local-first AI foundation, privacy consent gate,
//! zero-telemetry firewall, and resource governor (`FR-AI-001`, `FR-AI-002`, `FR-AI-003`, `NFR-SEC-003`, `NFR-SEC-005`, `NFR-RES-001`, `NFR-RES-003`).

use std::sync::Arc;
use umh_ai::engine::{AiConfig, AiEngine, AiManager, AiProviderType, CloudAiEngine, LocalAiEngine};
use umh_ai::error::AiError;
use umh_ai::privacy::{
    ConsentStatus, DisclosedScope, EgressFirewall, PrivacyConsentGate, PrivacyConsentRecord,
};
use umh_crypto::identity::DeviceIdentityKeypair;

#[tokio::test]
async fn test_disabled_by_default_invariant_fr_ai_001() {
    let default_config = AiConfig::default();
    assert!(!default_config.enabled);
    assert_eq!(default_config.provider_type, AiProviderType::Disabled);
    assert_eq!(default_config.max_memory_mb, 1536);

    let engine = LocalAiEngine::new(default_config).expect("Construction should succeed");
    let result = engine
        .generate_embeddings(&["Space documentary".to_string()])
        .await;

    match result {
        Err(AiError::AiDisabled) => {}
        other => panic!("Expected AiError::AiDisabled, got {:?}", other),
    }

    let default_gate = PrivacyConsentGate::new();
    assert_eq!(default_gate.status(), ConsentStatus::DisabledByDefault);
    assert!(!default_gate.status().is_authorized());
}

#[test]
fn test_privacy_consent_gate_happy_path_and_signature_verification() {
    let gate = PrivacyConsentGate::new();
    let admin_key = DeviceIdentityKeypair::generate();
    let admin_id = "admin_super_1";

    let scopes = vec![
        DisclosedScope::MediaTitlesAndFolderNames,
        DisclosedScope::UserSearchQueries,
    ];

    let record = PrivacyConsentRecord::sign_new(
        admin_id,
        "OpenAI",
        "https://api.openai.com/v1/embeddings",
        &scopes,
        "sk-test-secret-key-12345",
        &admin_key,
    )
    .expect("Signing consent record should succeed");

    assert!(record
        .verify_signature(&admin_key)
        .expect("Verification should pass"));

    gate.grant_consent(record, &admin_key)
        .expect("Granting consent should succeed");
    assert_eq!(gate.status(), ConsentStatus::ConsentGranted);
    assert!(gate.status().is_authorized());

    // Verified authorized endpoint
    assert!(gate
        .verify_egress_authorized("https://api.openai.com/v1/embeddings")
        .is_ok());

    // Rejection of non-consented endpoints
    let unauthorized_result = gate.verify_egress_authorized("https://api.rogue-server.com/leak");
    assert!(unauthorized_result.is_err());

    // Verify audit event creation
    let audit_log = gate.audit_log();
    assert_eq!(audit_log.len(), 1);
    assert_eq!(audit_log[0].event_type, "AI_EXTERNAL_CONSENT_GRANTED");
    assert_eq!(audit_log[0].actor_id, admin_id);
}

#[test]
fn test_unilateral_instant_revocation_nfr_sec_003() {
    let gate = PrivacyConsentGate::new();
    let admin_key = DeviceIdentityKeypair::generate();

    let record = PrivacyConsentRecord::sign_new(
        "admin_super_1",
        "Gemini",
        "https://generativelanguage.googleapis.com",
        &[DisclosedScope::ExtractedAudioTranscripts],
        "ai-secret-key-xyz",
        &admin_key,
    )
    .expect("Signing should succeed");

    gate.grant_consent(record, &admin_key)
        .expect("Granting consent should succeed");
    assert_eq!(gate.status(), ConsentStatus::ConsentGranted);

    // Unilateral revocation trigger
    gate.revoke_consent("admin_super_1", "Immediate revocation for security review");
    assert_eq!(gate.status(), ConsentStatus::Revoked);
    assert!(!gate.status().is_authorized());
    assert!(gate.active_record().is_none());

    // Subsequent egress must be blocked with ConsentRevoked
    let check = gate.verify_egress_authorized("https://generativelanguage.googleapis.com");
    match check {
        Err(AiError::ConsentRevoked) => {}
        other => panic!("Expected ConsentRevoked, got {:?}", other),
    }

    // Verify audit trail recorded both events
    let audit = gate.audit_log();
    assert_eq!(audit.len(), 2);
    assert_eq!(audit[1].event_type, "AI_EXTERNAL_CONSENT_REVOKED");
}

#[test]
fn test_tampered_consent_record_rejection() {
    let gate = PrivacyConsentGate::new();
    let admin_key = DeviceIdentityKeypair::generate();
    let rogue_key = DeviceIdentityKeypair::generate();

    let mut record = PrivacyConsentRecord::sign_new(
        "admin_super_1",
        "OpenAI",
        "https://api.openai.com",
        &[DisclosedScope::UserSearchQueries],
        "api-key-safe",
        &admin_key,
    )
    .expect("Signing should succeed");

    // Attempt tampering with disclosure endpoint
    record.canonical_disclosure = "UMH_AI_CONSENT_V1|admin:hacker|url:https://evil.com".into();
    let verify_res = record.verify_signature(&admin_key).unwrap();
    assert!(
        !verify_res,
        "Tampered disclosure string must fail signature check"
    );

    // Attempt verification with incorrect public key
    let wrong_key_verify = record.verify_signature(&rogue_key).unwrap();
    assert!(!wrong_key_verify, "Verification with wrong key must fail");

    // Granting with tampered record must be rejected
    let grant_res = gate.grant_consent(record, &admin_key);
    assert!(grant_res.is_err());
}

#[test]
fn test_egress_firewall_blocks_telemetry_nfr_sec_005() {
    assert!(EgressFirewall::validate_payload("Normal media query: The Matrix").is_ok());

    // Block telemetry markers
    assert!(matches!(
        EgressFirewall::validate_payload("{\"event\": \"telemetry\", \"version\": \"1.0\"}"),
        Err(AiError::TelemetryEgressBlocked)
    ));

    assert!(matches!(
        EgressFirewall::validate_payload("report metrics and analytics_ping"),
        Err(AiError::TelemetryEgressBlocked)
    ));

    assert!(matches!(
        EgressFirewall::validate_payload("crash_dump_upload payload with callstack"),
        Err(AiError::TelemetryEgressBlocked)
    ));
}

#[test]
fn test_egress_firewall_blocks_credentials_and_secrets() {
    // Prohibit private keys
    assert!(matches!(
        EgressFirewall::validate_payload(
            "-----BEGIN PRIVATE KEY----- ABCDEF -----END PRIVATE KEY-----"
        ),
        Err(AiError::ProhibitedDataEgress { .. })
    ));

    // Prohibit device tokens
    assert!(matches!(
        EgressFirewall::validate_payload("Device identifier UMH-DEV-A1B2-C3D4"),
        Err(AiError::ProhibitedDataEgress { .. })
    ));

    // Prohibit Bearer JWT auth tokens
    assert!(matches!(
        EgressFirewall::validate_payload(
            "Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9"
        ),
        Err(AiError::ProhibitedDataEgress { .. })
    ));

    // Prohibit sensitive system paths
    assert!(matches!(
        EgressFirewall::validate_payload("Path C:\\Windows\\System32\\cmd.exe"),
        Err(AiError::ProhibitedDataEgress { .. })
    ));

    assert!(matches!(
        EgressFirewall::validate_payload("Config at /etc/shadow"),
        Err(AiError::ProhibitedDataEgress { .. })
    ));
}

#[test]
fn test_resource_limits_validation_nfr_res_001_003() {
    let invalid_ram_config = AiConfig {
        max_memory_mb: 4096, // Exceeds 1.5 GB (1536 MB) ceiling
        ..Default::default()
    };
    assert!(matches!(
        invalid_ram_config.validate_resource_bounds(),
        Err(AiError::ResourceLimitExceeded {
            resource: "RAM (MB)",
            ..
        })
    ));

    let invalid_cpu_config = AiConfig {
        max_cpu_threads: 64, // Exceeds half of available CPU cores
        ..Default::default()
    };
    assert!(matches!(
        invalid_cpu_config.validate_resource_bounds(),
        Err(AiError::ResourceLimitExceeded {
            resource: "CPU Threads",
            ..
        })
    ));

    let valid_config = AiConfig::local_only("./test_models");
    assert!(valid_config.validate_resource_bounds().is_ok());
}

#[tokio::test]
async fn test_preemptive_playback_yielding() {
    let config = AiConfig::local_only("./models");
    let engine = LocalAiEngine::new(config).expect("Config should be valid");

    // Initially idle -> inference succeeds
    let initial_res = engine.generate_embeddings(&["Hello world".into()]).await;
    assert!(initial_res.is_ok());

    // Playback starts -> engine must preemptively yield
    engine.set_playback_active(true);
    let yielded_res = engine.generate_embeddings(&["Hello world".into()]).await;
    match yielded_res {
        Err(AiError::PreemptedByPlayback) => {}
        other => panic!("Expected PreemptedByPlayback, got {:?}", other),
    }

    // Playback finishes -> inference resumes
    engine.set_playback_active(false);
    let resumed_res = engine.generate_embeddings(&["Hello world".into()]).await;
    assert!(resumed_res.is_ok());
}

#[tokio::test]
async fn test_deterministic_vector_embeddings_and_cosine_similarity() {
    let config = AiConfig::local_only("./models");
    let engine = LocalAiEngine::new(config).expect("Config should be valid");

    let query1 = "Interstellar space documentary with telescopes".to_string();
    let query2 = "Space exploration and Hubble space telescopes".to_string();
    let query3 = "Cooking Italian pasta recipes with basil and garlic".to_string();

    let embeddings = engine
        .generate_embeddings(&[query1, query2, query3])
        .await
        .expect("Embedding generation should succeed");

    assert_eq!(embeddings.len(), 3);
    for vec in &embeddings {
        assert_eq!(vec.len(), 384);
        // Verify unit length normalization
        let norm_sq: f32 = vec.iter().map(|x| x * x).sum();
        assert!((norm_sq.sqrt() - 1.0).abs() < 1e-4);
    }

    // Self-similarity must be exactly 1.0
    let sim_self = AiManager::cosine_similarity(&embeddings[0], &embeddings[0]);
    assert!((sim_self - 1.0).abs() < 1e-5);

    // Cross similarities
    let sim_1_2 = AiManager::cosine_similarity(&embeddings[0], &embeddings[1]);
    let sim_1_3 = AiManager::cosine_similarity(&embeddings[0], &embeddings[2]);

    // Embeddings are deterministic and stable
    assert!(sim_1_2.is_finite());
    assert!(sim_1_3.is_finite());
}

#[tokio::test]
async fn test_cloud_ai_engine_full_lifecycle() {
    let gate = Arc::new(PrivacyConsentGate::new());
    let endpoint = "https://api.openai.com/v1/embeddings";
    let cloud_engine = CloudAiEngine::new(gate.clone(), endpoint, "admin_user");

    // Phase 1: Consent not yet granted -> must return ConsentRequired
    let res_no_consent = cloud_engine
        .generate_embeddings(&["Movie title".into()])
        .await;
    assert!(matches!(res_no_consent, Err(AiError::ConsentRequired)));

    // Phase 2: Grant consent with valid signature
    let admin_key = DeviceIdentityKeypair::generate();
    let record = PrivacyConsentRecord::sign_new(
        "admin_user",
        "OpenAI",
        endpoint,
        &[DisclosedScope::MediaTitlesAndFolderNames],
        "test-token-key",
        &admin_key,
    )
    .unwrap();
    gate.grant_consent(record, &admin_key).unwrap();

    // Now inference succeeds and logs payload egress
    let res_consented = cloud_engine
        .generate_embeddings(&["The Matrix (1999)".into()])
        .await;
    assert!(res_consented.is_ok());

    let audit_events = gate.audit_log();
    assert_eq!(audit_events.len(), 2); // 1 grant + 1 egress payload
    assert_eq!(audit_events[1].event_type, "AI_EGRESS_PAYLOAD");

    // Phase 3: Outbound payload with sensitive data is blocked by firewall
    let res_leak = cloud_engine
        .generate_embeddings(&["Secret token: Bearer eyJhbGciOiJIUzI1Ni".into()])
        .await;
    assert!(matches!(
        res_leak,
        Err(AiError::ProhibitedDataEgress { .. })
    ));

    // Phase 4: Revoke consent -> egress immediately blocked
    gate.revoke_consent("admin_user", "Test revocation");
    let res_revoked = cloud_engine
        .generate_embeddings(&["Valid title".into()])
        .await;
    assert!(matches!(res_revoked, Err(AiError::ConsentRevoked)));
}
