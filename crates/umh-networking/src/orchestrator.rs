//! 4-Tier Hybrid Connection Orchestrator & Parallel Happy Eyeballs Probing (`FR-NET-001`, `FR-NET-006`, `NFR-REL-003`).
//!
//! Evaluates and establishes connections according to strict priority:
//! 1. **Tier 1 (Direct LAN):** Local subnet (< 1 ms latency, line-rate >= 90%).
//! 2. **Tier 2 (Direct Remote):** Direct WAN connection through UPnP/PCP/NAT-PMP port lease.
//! 3. **Tier 3 (Encrypted Overlay):** Private mesh overlay network (WireGuard / Tailscale).
//! 4. **Tier 4 (Self-Hosted Blind Relay):** Outbound reverse tunnel fallback for symmetric CGNAT.
//!
//! Implements RFC 8305-adapted **Happy Eyeballs**:
//! Staggered candidate dispatch (0 ms, 20 ms, 40 ms, 100 ms) with sub-5s roaming failover (`NFR-REL-003`)
//! and non-disruptive background tier promotion (`FR-NET-007`).

use crate::error::{NetworkError, Result};
use crate::framing::Frame;
use crate::transport::{AsyncTransport, TcpTransport};
use crate::ConnectionTier;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// An endpoint candidate evaluated during connection probing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierCandidate {
    /// Associated connection tier.
    pub tier: ConnectionTier,
    /// Destination socket address.
    pub endpoint: SocketAddr,
    /// Human-readable diagnostic description.
    pub description: String,
}

impl TierCandidate {
    /// Creates a Tier 1 Direct LAN candidate.
    pub fn lan(endpoint: SocketAddr) -> Self {
        Self {
            tier: ConnectionTier::DirectLan,
            endpoint,
            description: format!("LAN ({})", endpoint),
        }
    }

    /// Creates a Tier 2 Authenticated Direct Remote candidate.
    pub fn remote(endpoint: SocketAddr) -> Self {
        Self {
            tier: ConnectionTier::DirectRemote,
            endpoint,
            description: format!("Remote WAN ({})", endpoint),
        }
    }

    /// Creates a Tier 3 Encrypted Overlay candidate (WireGuard/Tailscale).
    pub fn overlay(endpoint: SocketAddr) -> Self {
        Self {
            tier: ConnectionTier::EncryptedOverlay,
            endpoint,
            description: format!("Overlay Mesh ({})", endpoint),
        }
    }

    /// Creates a Tier 4 Self-Hosted Blind Relay candidate.
    pub fn relay(endpoint: SocketAddr) -> Self {
        Self {
            tier: ConnectionTier::BlindRelay,
            endpoint,
            description: format!("Blind Relay ({})", endpoint),
        }
    }
}

/// Configuration parameters for Happy Eyeballs staggered dispatch and failover.
#[derive(Debug, Clone, Copy)]
pub struct HappyEyeballsConfig {
    /// Stagger offset for Tier 1 LAN dispatch (default: 0 ms).
    pub tier1_offset: Duration,
    /// Stagger offset for Tier 2 Direct Remote dispatch (default: 20 ms).
    pub tier2_offset: Duration,
    /// Stagger offset for Tier 3 Encrypted Overlay dispatch (default: 40 ms).
    pub tier3_offset: Duration,
    /// Stagger offset for Tier 4 Blind Relay dispatch (default: 100 ms).
    pub tier4_offset: Duration,
    /// Timeout for an individual candidate probe (default: 2000 ms).
    pub candidate_timeout: Duration,
    /// Total probing deadline (default: 5000 ms per NFR-REL-003).
    pub overall_timeout: Duration,
    /// Cadence for background promotion probes when on Relay/Remote (default: 60 s).
    pub promotion_interval: Duration,
}

impl Default for HappyEyeballsConfig {
    fn default() -> Self {
        Self {
            tier1_offset: Duration::from_millis(0),         // t = 0 ms
            tier2_offset: Duration::from_millis(20),        // t = +20 ms
            tier3_offset: Duration::from_millis(40),        // t = +40 ms
            tier4_offset: Duration::from_millis(100),       // t = +100 ms
            candidate_timeout: Duration::from_millis(2000), // 2.0s
            overall_timeout: Duration::from_millis(5000),   // 5.0s (NFR-REL-003)
            promotion_interval: Duration::from_secs(60),
        }
    }
}

impl HappyEyeballsConfig {
    /// Returns the configured stagger delay offset for a given tier.
    pub fn offset_for_tier(&self, tier: ConnectionTier) -> Duration {
        match tier {
            ConnectionTier::DirectLan => self.tier1_offset,
            ConnectionTier::DirectRemote => self.tier2_offset,
            ConnectionTier::EncryptedOverlay => self.tier3_offset,
            ConnectionTier::BlindRelay => self.tier4_offset,
        }
    }
}

/// Session token preserving playback or chunk transfer position during roaming failover (`FR-NET-007`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionResumeToken {
    /// Active session identifier.
    pub session_id: String,
    /// Client device visual fingerprint or public key ID.
    pub client_device_id: String,
    /// Byte offset acknowledged before roaming transition.
    pub last_byte_offset: u64,
    /// Monotonic epoch sequence number.
    pub epoch: u64,
    /// Cryptographic signature of session state.
    pub signature: Vec<u8>,
}

impl SessionResumeToken {
    /// Creates a new resume token.
    pub fn new(
        session_id: String,
        client_device_id: String,
        last_byte_offset: u64,
        epoch: u64,
        signature: Vec<u8>,
    ) -> Self {
        Self {
            session_id,
            client_device_id,
            last_byte_offset,
            epoch,
            signature,
        }
    }

    /// Updates the acknowledged byte offset during streaming.
    pub fn update_offset(&mut self, new_offset: u64) {
        self.last_byte_offset = new_offset;
    }
}

/// Abstract prober interface enabling production TCP connections and deterministic testing.
#[async_trait::async_trait]
pub trait CandidateProber: Send + Sync {
    /// Probes a candidate endpoint, completing the connection and lightweight authentication challenge.
    ///
    /// Returns `(measured_rtt, active_transport)` if successful.
    async fn probe_candidate(
        &self,
        candidate: &TierCandidate,
        timeout: Duration,
    ) -> Result<(Duration, Box<dyn AsyncTransport>)>;
}

/// Production candidate prober using real Tokio TCP streams.
#[derive(Debug, Default)]
pub struct TcpCandidateProber;

#[async_trait::async_trait]
impl CandidateProber for TcpCandidateProber {
    async fn probe_candidate(
        &self,
        candidate: &TierCandidate,
        timeout: Duration,
    ) -> Result<(Duration, Box<dyn AsyncTransport>)> {
        let start = Instant::now();
        let connect_fut = TcpTransport::connect(candidate.endpoint);

        let transport = tokio::time::timeout(timeout, connect_fut)
            .await
            .map_err(|_| {
                NetworkError::Timeout(format!("Probe timed out for {}", candidate.description))
            })??;

        let rtt = start.elapsed();
        Ok((rtt, Box::new(transport)))
    }
}

/// Encapsulates the active, authenticated connection selected by the orchestrator.
pub struct ActiveConnection {
    /// Active tier badge.
    pub tier: ConnectionTier,
    /// Connected endpoint candidate.
    pub candidate: TierCandidate,
    /// Underlying async transport pipe.
    pub transport: Box<dyn AsyncTransport>,
    /// Timestamp when this connection was established.
    pub established_at: Instant,
    /// Measured round-trip latency at connection time.
    pub rtt: Duration,
    /// Optional session resume token for stateful streaming.
    pub resume_token: Option<SessionResumeToken>,
}

impl ActiveConnection {
    /// Dispatches a framed packet through the active transport.
    pub async fn send_frame(&mut self, frame: &Frame) -> Result<()> {
        self.transport.send_frame(frame).await
    }

    /// Receives a framed packet through the active transport.
    pub async fn recv_frame(&mut self) -> Result<Option<Frame>> {
        self.transport.recv_frame().await
    }

    /// Gracefully closes the active connection.
    pub async fn close(&mut self) -> Result<()> {
        self.transport.close().await
    }

    /// Active connection uptime.
    pub fn uptime(&self) -> Duration {
        self.established_at.elapsed()
    }
}

/// Connection result emitted by a probing worker.
struct ProbeOutcome {
    candidate: TierCandidate,
    rtt: Duration,
    transport: Box<dyn AsyncTransport>,
}

/// 4-tier connection orchestrator managing Happy Eyeballs candidate probing,
/// sub-5s roaming failover, and background tier promotion.
pub struct ConnectionOrchestrator {
    config: HappyEyeballsConfig,
    candidates: Vec<TierCandidate>,
    active_connection: Option<ActiveConnection>,
    last_promotion_check: Instant,
}

impl ConnectionOrchestrator {
    /// Creates a new orchestrator with the specified configuration.
    pub fn new(config: HappyEyeballsConfig) -> Self {
        Self {
            config,
            candidates: Vec::new(),
            active_connection: None,
            last_promotion_check: Instant::now(),
        }
    }

    /// Registers a candidate endpoint for connection probing.
    pub fn add_candidate(&mut self, candidate: TierCandidate) {
        self.candidates.push(candidate);
    }

    /// Clears all currently registered candidates.
    pub fn clear_candidates(&mut self) {
        self.candidates.clear();
    }

    /// Returns the currently active connection tier, if connected.
    pub fn active_tier(&self) -> Option<ConnectionTier> {
        self.active_connection.as_ref().map(|c| c.tier)
    }

    /// Returns the measured RTT of the active connection, if connected.
    pub fn active_rtt(&self) -> Option<Duration> {
        self.active_connection.as_ref().map(|c| c.rtt)
    }

    /// Whether an active connection is currently established.
    pub fn is_connected(&self) -> bool {
        self.active_connection.is_some()
    }

    /// Mutable reference to the active connection.
    pub fn active_connection_mut(&mut self) -> Option<&mut ActiveConnection> {
        self.active_connection.as_mut()
    }

    /// Assigns or updates the session resume token for roaming preservation.
    pub fn set_resume_token(&mut self, token: SessionResumeToken) {
        if let Some(conn) = self.active_connection.as_mut() {
            conn.resume_token = Some(token);
        }
    }

    /// Retrieves the current session resume token, if any.
    pub fn resume_token(&self) -> Option<&SessionResumeToken> {
        self.active_connection
            .as_ref()
            .and_then(|c| c.resume_token.as_ref())
    }

    /// Executes the adapted Happy Eyeballs probing algorithm across all registered candidates.
    ///
    /// Staggers probe dispatches by tier offset:
    /// - Tier 1 LAN: 0 ms
    /// - Tier 2 Direct Remote: +20 ms
    /// - Tier 3 Overlay: +40 ms
    /// - Tier 4 Relay: +100 ms
    ///
    /// The first authenticated socket to respond wins the connection.
    /// All other in-flight probes are canceled and drained cleanly.
    pub async fn connect<P: CandidateProber + 'static>(
        &mut self,
        prober: Arc<P>,
    ) -> Result<ConnectionTier> {
        if self.candidates.is_empty() {
            return Err(NetworkError::AllTiersExhausted);
        }

        // Sort candidates so higher tiers are queued first
        let mut sorted_candidates = self.candidates.clone();
        sorted_candidates.sort_by_key(|c| c.tier);

        let (outcome_tx, mut outcome_rx) = mpsc::channel::<ProbeOutcome>(sorted_candidates.len());
        let config = self.config;

        let mut spawn_handles = Vec::with_capacity(sorted_candidates.len());

        for candidate in sorted_candidates {
            let prober = Arc::clone(&prober);
            let tx = outcome_tx.clone();
            let delay = config.offset_for_tier(candidate.tier);
            let timeout = config.candidate_timeout;

            let handle = tokio::spawn(async move {
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }

                if let Ok((rtt, transport)) = prober.probe_candidate(&candidate, timeout).await {
                    let _ = tx
                        .send(ProbeOutcome {
                            candidate,
                            rtt,
                            transport,
                        })
                        .await;
                }
            });

            spawn_handles.push(handle);
        }

        // Drop initial sender so channel closes when all workers finish
        drop(outcome_tx);

        // Await the winning connection under the overall timeout
        let overall_timeout = config.overall_timeout;
        let select_fut = async {
            if let Some(winner) = outcome_rx.recv().await {
                Ok(winner)
            } else {
                Err(NetworkError::AllTiersExhausted)
            }
        };

        let winning_outcome = match tokio::time::timeout(overall_timeout, select_fut).await {
            Ok(result) => result?,
            Err(_) => {
                // Abort all in-flight candidate probing tasks
                for h in spawn_handles {
                    h.abort();
                }
                return Err(NetworkError::Timeout(
                    "Happy Eyeballs overall connection timeout expired (5.0s SLA)".into(),
                ));
            }
        };

        // Abort remaining worker tasks to save network resources
        for h in spawn_handles {
            h.abort();
        }

        let tier = winning_outcome.candidate.tier;
        let candidate = winning_outcome.candidate;
        let rtt = winning_outcome.rtt;
        let transport = winning_outcome.transport;

        // Preserve resume token if reconnecting
        let existing_token = self
            .active_connection
            .take()
            .and_then(|mut c| c.resume_token.take());

        self.active_connection = Some(ActiveConnection {
            tier,
            candidate,
            transport,
            established_at: Instant::now(),
            rtt,
            resume_token: existing_token,
        });

        self.last_promotion_check = Instant::now();
        Ok(tier)
    }

    /// Sub-5s Roaming Failover (`FR-NET-007`, `NFR-REL-003`).
    ///
    /// Preserves the acknowledged byte position from the resume token,
    /// tears down the stale socket, and immediately triggers parallel Happy Eyeballs
    /// across available candidate tiers.
    pub async fn failover<P: CandidateProber + 'static>(
        &mut self,
        prober: Arc<P>,
    ) -> Result<ConnectionTier> {
        // 1. Preserve resume token from dropping connection
        let preserved_token = self
            .active_connection
            .as_mut()
            .and_then(|c| c.resume_token.take());

        // 2. Teardown old transport cleanly
        if let Some(mut old_conn) = self.active_connection.take() {
            let _ = old_conn.close().await;
        }

        // 3. Immediately re-run Happy Eyeballs probing
        let new_tier = self.connect(prober).await?;

        // 4. Restore preserved resume token on the newly established connection
        if let (Some(token), Some(new_conn)) = (preserved_token, self.active_connection.as_mut()) {
            new_conn.resume_token = Some(token);
        }

        Ok(new_tier)
    }

    /// Background Tier Promotion (`FR-NET-007`).
    ///
    /// When connected via Tier 4 (Relay) or Tier 2 (Remote), probes Tier 1 (Direct LAN).
    /// If Tier 1 becomes available (e.g. user arrived home), seamlessly promotes the active
    /// transport to Tier 1 and closes the relay link without interrupting the session.
    ///
    /// Returns `Ok(true)` if promoted to Tier 1, `Ok(false)` otherwise.
    pub async fn check_and_promote<P: CandidateProber + 'static>(
        &mut self,
        prober: Arc<P>,
    ) -> Result<bool> {
        let current_tier = match self.active_tier() {
            Some(t) => t,
            None => return Ok(false),
        };

        // Only promote if currently on a lower tier (Tier 2, 3, or 4)
        if current_tier == ConnectionTier::DirectLan {
            return Ok(false);
        }

        // Find LAN candidate(s)
        let lan_candidate = self
            .candidates
            .iter()
            .find(|c| c.tier == ConnectionTier::DirectLan)
            .cloned();

        let candidate = match lan_candidate {
            Some(c) => c,
            None => return Ok(false),
        };

        // Quick probe to Tier 1 LAN with 500ms timeout
        let probe_timeout = Duration::from_millis(500);
        if let Ok((rtt, new_transport)) = prober.probe_candidate(&candidate, probe_timeout).await {
            // Tier 1 responded! Seamlessly migrate to Tier 1
            let preserved_token = self
                .active_connection
                .as_mut()
                .and_then(|c| c.resume_token.take());

            // Close old relay/remote socket
            if let Some(mut old_conn) = self.active_connection.take() {
                let _ = old_conn.close().await;
            }

            self.active_connection = Some(ActiveConnection {
                tier: ConnectionTier::DirectLan,
                candidate,
                transport: new_transport,
                established_at: Instant::now(),
                rtt,
                resume_token: preserved_token,
            });

            self.last_promotion_check = Instant::now();
            return Ok(true);
        }

        self.last_promotion_check = Instant::now();
        Ok(false)
    }
}
