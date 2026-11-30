//! Integration Test Suite for 4-Tier Connection Orchestrator & Happy Eyeballs Probing (`FR-NET-001`, `FR-NET-006`, `NFR-REL-003`).
//!
//! Validates:
//! - 4-tier prioritized connection hierarchy (Direct LAN -> Direct Remote -> Encrypted Overlay -> Blind Relay).
//! - Parallel Happy Eyeballs staggered dispatch (0 ms, 20 ms, 40 ms, 100 ms).
//! - Higher-tier preference winning and cancellation of slower/lower-tier probes.
//! - Clean fallback to Relay when direct and overlay tiers are unreachable.
//! - All tiers exhausted error handling.
//! - Sub-5s roaming failover preserving `SessionResumeToken` byte offsets (NFR-REL-003).
//! - Non-disruptive background tier promotion from Relay to LAN when user returns home.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use umh_networking::orchestrator::{
    CandidateProber, ConnectionOrchestrator, HappyEyeballsConfig, SessionResumeToken, TierCandidate,
};
use umh_networking::transport::{AsyncTransport, MemoryTransport};
use umh_networking::{ConnectionTier, NetworkError};

/// Mock behavior configured for a candidate endpoint.
#[derive(Clone)]
#[allow(dead_code)]
enum MockEndpointBehavior {
    /// Responds successfully after simulated RTT delay.
    Success { rtt: Duration },
    /// Fails after simulated delay with specified error.
    Fail { delay: Duration, error_msg: String },
    /// Hangs indefinitely until timeout.
    Hang,
}

/// Thread-safe mock candidate prober for deterministic orchestrator testing.
#[derive(Clone, Default)]
struct MockProber {
    endpoints: Arc<Mutex<HashMap<SocketAddr, MockEndpointBehavior>>>,
}

impl MockProber {
    fn new() -> Self {
        Self::default()
    }

    async fn set_behavior(&self, endpoint: SocketAddr, behavior: MockEndpointBehavior) {
        let mut map = self.endpoints.lock().await;
        map.insert(endpoint, behavior);
    }
}

#[async_trait::async_trait]
impl CandidateProber for MockProber {
    async fn probe_candidate(
        &self,
        candidate: &TierCandidate,
        timeout: Duration,
    ) -> Result<(Duration, Box<dyn AsyncTransport>), NetworkError> {
        let behavior = {
            let map = self.endpoints.lock().await;
            map.get(&candidate.endpoint).cloned()
        };

        match behavior {
            Some(MockEndpointBehavior::Success { rtt }) => {
                if rtt >= timeout {
                    tokio::time::sleep(timeout).await;
                    return Err(NetworkError::Timeout("Mock timeout".into()));
                }
                tokio::time::sleep(rtt).await;
                let (client, _) = MemoryTransport::pair(1024 * 1024);
                Ok((rtt, Box::new(client)))
            }
            Some(MockEndpointBehavior::Fail { delay, error_msg }) => {
                tokio::time::sleep(delay).await;
                Err(NetworkError::Transport(error_msg))
            }
            Some(MockEndpointBehavior::Hang) | None => {
                tokio::time::sleep(timeout).await;
                Err(NetworkError::Timeout("Endpoint unreachable".into()))
            }
        }
    }
}

#[tokio::test]
async fn test_happy_eyeballs_tier1_lan_wins_first() {
    let prober = Arc::new(MockProber::new());

    let lan_addr: SocketAddr = "192.168.1.50:4433".parse().unwrap();
    let remote_addr: SocketAddr = "203.0.113.10:4433".parse().unwrap();
    let overlay_addr: SocketAddr = "100.64.0.5:4433".parse().unwrap();
    let relay_addr: SocketAddr = "198.51.100.20:9090".parse().unwrap();

    // All endpoints respond, but LAN has lowest latency (1ms) and 0ms offset
    prober
        .set_behavior(
            lan_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(2),
            },
        )
        .await;
    prober
        .set_behavior(
            remote_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(25),
            },
        )
        .await;
    prober
        .set_behavior(
            overlay_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(40),
            },
        )
        .await;
    prober
        .set_behavior(
            relay_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(50),
            },
        )
        .await;

    let mut orchestrator = ConnectionOrchestrator::new(HappyEyeballsConfig::default());
    orchestrator.add_candidate(TierCandidate::lan(lan_addr));
    orchestrator.add_candidate(TierCandidate::remote(remote_addr));
    orchestrator.add_candidate(TierCandidate::overlay(overlay_addr));
    orchestrator.add_candidate(TierCandidate::relay(relay_addr));

    let winning_tier = orchestrator.connect(prober).await.unwrap();

    assert_eq!(winning_tier, ConnectionTier::DirectLan);
    assert_eq!(orchestrator.active_tier(), Some(ConnectionTier::DirectLan));
    assert!(orchestrator.is_connected());
    assert!(orchestrator.active_rtt().unwrap() <= Duration::from_millis(15));
}

#[tokio::test]
async fn test_happy_eyeballs_tier1_offline_tier2_wins() {
    let prober = Arc::new(MockProber::new());

    let lan_addr: SocketAddr = "192.168.1.50:4433".parse().unwrap();
    let remote_addr: SocketAddr = "203.0.113.10:4433".parse().unwrap();
    let relay_addr: SocketAddr = "198.51.100.20:9090".parse().unwrap();

    // LAN fails; Remote succeeds after 10ms
    prober
        .set_behavior(
            lan_addr,
            MockEndpointBehavior::Fail {
                delay: Duration::from_millis(5),
                error_msg: "Connection refused (host offline on LAN)".into(),
            },
        )
        .await;
    prober
        .set_behavior(
            remote_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(10),
            },
        )
        .await;
    prober
        .set_behavior(
            relay_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(50),
            },
        )
        .await;

    let mut orchestrator = ConnectionOrchestrator::new(HappyEyeballsConfig::default());
    orchestrator.add_candidate(TierCandidate::lan(lan_addr));
    orchestrator.add_candidate(TierCandidate::remote(remote_addr));
    orchestrator.add_candidate(TierCandidate::relay(relay_addr));

    let winning_tier = orchestrator.connect(prober).await.unwrap();

    assert_eq!(winning_tier, ConnectionTier::DirectRemote);
    assert_eq!(
        orchestrator.active_tier(),
        Some(ConnectionTier::DirectRemote)
    );
}

#[tokio::test]
async fn test_happy_eyeballs_all_direct_offline_tier4_relay_fallback() {
    let prober = Arc::new(MockProber::new());

    let lan_addr: SocketAddr = "192.168.1.50:4433".parse().unwrap();
    let remote_addr: SocketAddr = "203.0.113.10:4433".parse().unwrap();
    let overlay_addr: SocketAddr = "100.64.0.5:4433".parse().unwrap();
    let relay_addr: SocketAddr = "198.51.100.20:9090".parse().unwrap();

    // Tiers 1, 2, and 3 fail (e.g. strict CGNAT, no port forward, no Tailscale)
    prober
        .set_behavior(
            lan_addr,
            MockEndpointBehavior::Fail {
                delay: Duration::from_millis(2),
                error_msg: "Unreachable".into(),
            },
        )
        .await;
    prober
        .set_behavior(
            remote_addr,
            MockEndpointBehavior::Fail {
                delay: Duration::from_millis(5),
                error_msg: "NAT symmetric drop".into(),
            },
        )
        .await;
    prober
        .set_behavior(
            overlay_addr,
            MockEndpointBehavior::Fail {
                delay: Duration::from_millis(5),
                error_msg: "No interface".into(),
            },
        )
        .await;
    // Tier 4 Relay succeeds
    prober
        .set_behavior(
            relay_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(30),
            },
        )
        .await;

    let mut orchestrator = ConnectionOrchestrator::new(HappyEyeballsConfig::default());
    orchestrator.add_candidate(TierCandidate::lan(lan_addr));
    orchestrator.add_candidate(TierCandidate::remote(remote_addr));
    orchestrator.add_candidate(TierCandidate::overlay(overlay_addr));
    orchestrator.add_candidate(TierCandidate::relay(relay_addr));

    let winning_tier = orchestrator.connect(prober).await.unwrap();

    assert_eq!(winning_tier, ConnectionTier::BlindRelay);
    assert_eq!(orchestrator.active_tier(), Some(ConnectionTier::BlindRelay));
}

#[tokio::test]
async fn test_all_tiers_exhausted_returns_error() {
    let prober = Arc::new(MockProber::new());

    let lan_addr: SocketAddr = "192.168.1.50:4433".parse().unwrap();
    let remote_addr: SocketAddr = "203.0.113.10:4433".parse().unwrap();

    prober
        .set_behavior(
            lan_addr,
            MockEndpointBehavior::Fail {
                delay: Duration::from_millis(2),
                error_msg: "Down".into(),
            },
        )
        .await;
    prober
        .set_behavior(
            remote_addr,
            MockEndpointBehavior::Fail {
                delay: Duration::from_millis(2),
                error_msg: "Down".into(),
            },
        )
        .await;

    let mut orchestrator = ConnectionOrchestrator::new(HappyEyeballsConfig::default());
    orchestrator.add_candidate(TierCandidate::lan(lan_addr));
    orchestrator.add_candidate(TierCandidate::remote(remote_addr));

    let err = orchestrator.connect(prober).await.unwrap_err();
    assert!(matches!(err, NetworkError::AllTiersExhausted));
}

#[tokio::test]
async fn test_sub_5s_roaming_failover_preserves_resume_token() {
    let prober = Arc::new(MockProber::new());

    let lan_addr: SocketAddr = "192.168.1.50:4433".parse().unwrap();
    let remote_addr: SocketAddr = "203.0.113.10:4433".parse().unwrap();

    // Initial state: LAN is active
    prober
        .set_behavior(
            lan_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(2),
            },
        )
        .await;
    prober
        .set_behavior(
            remote_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(30),
            },
        )
        .await;

    let mut orchestrator = ConnectionOrchestrator::new(HappyEyeballsConfig::default());
    orchestrator.add_candidate(TierCandidate::lan(lan_addr));
    orchestrator.add_candidate(TierCandidate::remote(remote_addr));

    // Connect to LAN initially
    let initial_tier = orchestrator.connect(prober.clone()).await.unwrap();
    assert_eq!(initial_tier, ConnectionTier::DirectLan);

    // In-flight streaming session establishes resume token at byte 10,485,760 (10 MB)
    let resume_token = SessionResumeToken::new(
        "SES-MEDIA-STREAM-999".into(),
        "UMH-DEV-CLIENT-MOBILE".into(),
        10_485_760,
        1,
        vec![0xAA; 64],
    );
    orchestrator.set_resume_token(resume_token);

    // Client roams out of home Wi-Fi: LAN abruptly becomes unreachable
    prober
        .set_behavior(
            lan_addr,
            MockEndpointBehavior::Fail {
                delay: Duration::from_millis(2),
                error_msg: "Network unreachable (Wi-Fi dropped)".into(),
            },
        )
        .await;

    // Trigger failover (simulating socket EOF / heartbeat timeout)
    let start_failover = std::time::Instant::now();
    let failover_tier = orchestrator.failover(prober.clone()).await.unwrap();
    let elapsed = start_failover.elapsed();

    // Must strictly meet the <= 5.0s SLA of NFR-REL-003
    assert!(
        elapsed < Duration::from_secs(5),
        "Failover elapsed time {:?} exceeded 5.0s SLA",
        elapsed
    );
    assert_eq!(failover_tier, ConnectionTier::DirectRemote);
    assert_eq!(
        orchestrator.active_tier(),
        Some(ConnectionTier::DirectRemote)
    );

    // Verify session resume token was preserved across the roaming transition!
    let restored_token = orchestrator
        .resume_token()
        .expect("Resume token must be preserved");
    assert_eq!(restored_token.session_id, "SES-MEDIA-STREAM-999");
    assert_eq!(restored_token.last_byte_offset, 10_485_760);
    assert_eq!(restored_token.client_device_id, "UMH-DEV-CLIENT-MOBILE");
}

#[tokio::test]
async fn test_background_tier_promotion_from_relay_to_lan() {
    let prober = Arc::new(MockProber::new());

    let lan_addr: SocketAddr = "192.168.1.50:4433".parse().unwrap();
    let relay_addr: SocketAddr = "198.51.100.20:9090".parse().unwrap();

    // Initial state: LAN is offline, client connects via Relay
    prober
        .set_behavior(
            lan_addr,
            MockEndpointBehavior::Fail {
                delay: Duration::from_millis(2),
                error_msg: "Not home yet".into(),
            },
        )
        .await;
    prober
        .set_behavior(
            relay_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(35),
            },
        )
        .await;

    let mut orchestrator = ConnectionOrchestrator::new(HappyEyeballsConfig::default());
    orchestrator.add_candidate(TierCandidate::lan(lan_addr));
    orchestrator.add_candidate(TierCandidate::relay(relay_addr));

    let initial_tier = orchestrator.connect(prober.clone()).await.unwrap();
    assert_eq!(initial_tier, ConnectionTier::BlindRelay);
    assert_eq!(orchestrator.active_tier(), Some(ConnectionTier::BlindRelay));

    // Client attaches a resume token
    orchestrator.set_resume_token(SessionResumeToken::new(
        "SES-44".into(),
        "DEV-1".into(),
        5_000_000,
        1,
        vec![0x12; 64],
    ));

    // Promotion check 1: LAN still offline -> no promotion
    let promoted = orchestrator
        .check_and_promote(prober.clone())
        .await
        .unwrap();
    assert!(!promoted);
    assert_eq!(orchestrator.active_tier(), Some(ConnectionTier::BlindRelay));

    // User arrives home: LAN comes online!
    prober
        .set_behavior(
            lan_addr,
            MockEndpointBehavior::Success {
                rtt: Duration::from_millis(1),
            },
        )
        .await;

    // Promotion check 2: LAN responds -> seamless promotion to Direct LAN!
    let promoted_now = orchestrator
        .check_and_promote(prober.clone())
        .await
        .unwrap();
    assert!(
        promoted_now,
        "Orchestrator must promote to Direct LAN when available"
    );
    assert_eq!(orchestrator.active_tier(), Some(ConnectionTier::DirectLan));

    // Resume token preserved across promotion
    let token = orchestrator.resume_token().unwrap();
    assert_eq!(token.last_byte_offset, 5_000_000);

    // Promotion check 3: Already on Tier 1 -> returns false
    let already_optimal = orchestrator
        .check_and_promote(prober.clone())
        .await
        .unwrap();
    assert!(!already_optimal);
}

#[test]
fn test_happy_eyeballs_config_offsets_and_display() {
    let config = HappyEyeballsConfig::default();
    assert_eq!(
        config.offset_for_tier(ConnectionTier::DirectLan),
        Duration::ZERO
    );
    assert_eq!(
        config.offset_for_tier(ConnectionTier::DirectRemote),
        Duration::from_millis(20)
    );
    assert_eq!(
        config.offset_for_tier(ConnectionTier::EncryptedOverlay),
        Duration::from_millis(40)
    );
    assert_eq!(
        config.offset_for_tier(ConnectionTier::BlindRelay),
        Duration::from_millis(100)
    );
    assert_eq!(config.overall_timeout, Duration::from_secs(5));

    assert_eq!(ConnectionTier::DirectLan.to_string(), "Direct LAN");
    assert_eq!(ConnectionTier::DirectRemote.to_string(), "Direct Remote");
    assert_eq!(
        ConnectionTier::EncryptedOverlay.to_string(),
        "Encrypted Overlay"
    );
    assert_eq!(
        ConnectionTier::BlindRelay.to_string(),
        "Self-Hosted Blind Relay"
    );
}
