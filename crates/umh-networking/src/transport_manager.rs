//! Unified Connectivity Fabric `TransportManager` (`FR-CONN-001`, `GAP-03`).
//!
//! Prioritizes transports deterministically across the Universal Device Mesh:
//! 1. **Tier 1 (`DirectLan`)**: Local subnet / mDNS / SSDP direct socket.
//! 2. **Tier 2 (`Overlay`)**: Tailscale (`*.ts.net` / `100.64.0.0/10`), WireGuard, or Headscale.
//! 3. **Tier 3 (`WebRtcP2p`)**: Direct P2P via WebRTC ICE/STUN/TURN (wired in Subphase `2.1.2`).
//! 4. **Tier 4 (`BlindRelay`)**: Self-hosted Noise/X25519 E2EE `umh-relay` fallback.

#![forbid(unsafe_code)]

use crate::error::{NetworkError, Result};
use crate::ConnectionTier;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::net::TcpStream;
use tokio::task::JoinSet;

/// Priority-ordered transport tiers for the Universal Device Mesh (`FR-CONN-001`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeshTransportKind {
    /// Tier 1: Direct LAN / local subnet / mDNS / SSDP.
    DirectLan = 1,
    /// Tier 2: Encrypted overlay network (Tailscale, WireGuard, Headscale).
    Overlay = 2,
    /// Tier 3: Direct P2P via WebRTC ICE/STUN/TURN (external/self-hosted STUN/TURN; never Workers).
    WebRtcP2p = 3,
    /// Tier 4: Self-hosted Noise/X25519 E2EE `umh-relay` blind tunnel fallback.
    BlindRelay = 4,
}

impl MeshTransportKind {
    /// Maps this mesh transport tier to the legacy [`ConnectionTier`] enum for compatibility.
    #[must_use]
    pub fn to_legacy_tier(self) -> ConnectionTier {
        match self {
            Self::DirectLan => ConnectionTier::DirectLan,
            Self::Overlay => ConnectionTier::EncryptedOverlay,
            Self::WebRtcP2p => ConnectionTier::DirectRemote,
            Self::BlindRelay => ConnectionTier::BlindRelay,
        }
    }

    /// Human-readable display label for diagnostics UI and logs.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::DirectLan => "Direct LAN",
            Self::Overlay => "Overlay (Tailscale/WireGuard)",
            Self::WebRtcP2p => "WebRTC P2P (ICE/STUN/TURN)",
            Self::BlindRelay => "Self-Hosted Blind Relay (E2EE)",
        }
    }
}

/// A transport endpoint candidate evaluated by [`TransportManager`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportCandidate {
    /// Transport tier classification.
    pub kind: MeshTransportKind,
    /// Target endpoint URI or `host:port`.
    pub endpoint: String,
    /// Optional resolved TCP [`SocketAddr`] for direct socket probing.
    #[serde(default)]
    pub socket_addr: Option<SocketAddr>,
    /// Human-readable description shown in diagnostics.
    pub label: String,
    /// Optional overlay network provider name (`"tailscale"`, `"wireguard"`, `"headscale"`).
    #[serde(default)]
    pub overlay_provider: Option<String>,
}

impl TransportCandidate {
    /// Creates a Tier 1 Direct LAN candidate.
    #[must_use]
    pub fn lan(addr: SocketAddr) -> Self {
        Self {
            kind: MeshTransportKind::DirectLan,
            endpoint: addr.to_string(),
            socket_addr: Some(addr),
            label: format!("LAN ({addr})"),
            overlay_provider: None,
        }
    }

    /// Creates a Tier 2 Overlay candidate (Tailscale / WireGuard / Headscale).
    #[must_use]
    pub fn overlay(
        endpoint: impl Into<String>,
        socket_addr: Option<SocketAddr>,
        provider: impl Into<String>,
    ) -> Self {
        let ep = endpoint.into();
        let prov = provider.into();
        Self {
            kind: MeshTransportKind::Overlay,
            label: format!("Overlay/{prov} ({ep})"),
            endpoint: ep,
            socket_addr,
            overlay_provider: Some(prov),
        }
    }

    /// Creates a Tier 3 WebRTC P2P candidate.
    #[must_use]
    pub fn webrtc_p2p(peer_uri: impl Into<String>) -> Self {
        let uri = peer_uri.into();
        Self {
            kind: MeshTransportKind::WebRtcP2p,
            label: format!("WebRTC P2P ({uri})"),
            endpoint: uri,
            socket_addr: None,
            overlay_provider: None,
        }
    }

    /// Creates a Tier 4 Self-Hosted `umh-relay` E2EE fallback candidate.
    #[must_use]
    pub fn blind_relay(endpoint: impl Into<String>, socket_addr: Option<SocketAddr>) -> Self {
        let ep = endpoint.into();
        Self {
            kind: MeshTransportKind::BlindRelay,
            label: format!("UMH Relay E2EE ({ep})"),
            endpoint: ep,
            socket_addr,
            overlay_provider: None,
        }
    }
}

/// Outcome of probing a single [`TransportCandidate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportProbeOutcome {
    /// Candidate that was probed.
    pub candidate: TransportCandidate,
    /// `true` if the candidate accepted a connection/probe within the timeout.
    pub reachable: bool,
    /// Measured round-trip latency in milliseconds (`None` if unreachable).
    pub rtt_ms: Option<u64>,
    /// Failure diagnostic when `reachable == false`.
    pub error: Option<String>,
}

/// Structured diagnostics snapshot emitted by [`TransportManager`] (`FR-CONN-004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportDiagnostics {
    /// Unix epoch seconds when the probe completed.
    pub probed_at_epoch_secs: u64,
    /// Selected winning transport tier (`None` if all candidates failed).
    pub active_tier: Option<MeshTransportKind>,
    /// Selected winning endpoint (`None` if all candidates failed).
    pub active_endpoint: Option<String>,
    /// Measured RTT of the active transport in milliseconds.
    pub active_rtt_ms: Option<u64>,
    /// `true` if direct/overlay paths failed and Tier 4 `BlindRelay` fallback was required.
    pub fallback_used: bool,
    /// Human-readable reason explaining why fallback was triggered (if any).
    pub fallback_reason: Option<String>,
    /// Per-candidate probe telemetry in priority order.
    pub probes: Vec<TransportProbeOutcome>,
}

/// Network roaming trigger passed to [`TransportManager::handle_roaming_event`] (`FR-CONN-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoamingEvent {
    /// Underlying OS network interface changed (IP/gateway change).
    InterfaceChanged,
    /// Client transitioned from Wi-Fi to cellular data.
    WifiToCellular,
    /// Client transitioned from cellular data to Wi-Fi.
    CellularToWifi,
    /// Overlay/VPN tunnel (Tailscale/WireGuard) enabled or disabled.
    VpnToggled,
    /// Explicit user or diagnostics-triggered re-probe.
    ManualReprobe,
}

/// Telemetry emitted after [`TransportManager::handle_roaming_event`] re-evaluates candidates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoamingTransitionReport {
    /// Event that triggered re-probing.
    pub event: RoamingEvent,
    /// Active tier before roaming (`None` if no previous selection existed).
    pub previous_tier: Option<MeshTransportKind>,
    /// Newly selected active tier.
    pub new_tier: MeshTransportKind,
    /// `true` if `new_tier` has strictly higher priority than `previous_tier` (e.g. Relay -> LAN).
    pub promoted: bool,
    /// `true` if `new_tier` has strictly lower priority than `previous_tier` (e.g. LAN -> Relay).
    pub degraded: bool,
    /// Full post-roaming diagnostics snapshot.
    pub diagnostics: TransportDiagnostics,
}

/// Result of a successful [`TransportManager::select_best_candidate`] probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportSelection {
    /// Winning candidate.
    pub selected: TransportCandidate,
    /// Measured RTT of the winning candidate in milliseconds.
    pub rtt_ms: u64,
    /// Full diagnostics snapshot across all evaluated candidates.
    pub diagnostics: TransportDiagnostics,
}

/// Timing configuration for [`TransportManager`].
#[derive(Debug, Clone, Copy)]
pub struct TransportManagerConfig {
    /// Per-candidate probe timeout (default: `2000ms`).
    pub candidate_timeout: Duration,
    /// Overall probe budget across all candidates (default: `5000ms`).
    pub overall_timeout: Duration,
}

impl Default for TransportManagerConfig {
    fn default() -> Self {
        Self {
            candidate_timeout: Duration::from_millis(2000),
            overall_timeout: Duration::from_millis(5000),
        }
    }
}

/// Pluggable prober interface for testing and production transport evaluation.
#[async_trait::async_trait]
pub trait MeshCandidateProber: Send + Sync {
    /// Probes `candidate` and returns measured RTT in milliseconds on success.
    async fn probe(&self, candidate: &TransportCandidate, timeout: Duration) -> Result<u64>;
}

/// Production TCP socket prober measuring real connect RTT for LAN, Overlay, and Relay endpoints.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultTcpMeshProber;

#[async_trait::async_trait]
impl MeshCandidateProber for DefaultTcpMeshProber {
    async fn probe(&self, candidate: &TransportCandidate, timeout: Duration) -> Result<u64> {
        let Some(addr) = candidate.socket_addr else {
            return Err(NetworkError::Transport(format!(
                "Candidate '{}' ({}) has no direct TCP socket address",
                candidate.endpoint,
                candidate.kind.label()
            )));
        };

        let started = Instant::now();
        let stream = tokio::time::timeout(timeout, TcpStream::connect(addr))
            .await
            .map_err(|_| {
                NetworkError::Timeout(format!("TCP probe exceeded {}ms", timeout.as_millis()))
            })?
            .map_err(NetworkError::Io)?;
        drop(stream);

        let rtt = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        Ok(rtt)
    }
}

/// Unified Mesh Connectivity Fabric orchestrator (`FR-CONN-001`).
pub struct TransportManager<P: MeshCandidateProber + 'static = DefaultTcpMeshProber> {
    config: TransportManagerConfig,
    prober: Arc<P>,
    last_diagnostics: RwLock<Option<TransportDiagnostics>>,
}

impl TransportManager<DefaultTcpMeshProber> {
    /// Creates a [`TransportManager`] using the production [`DefaultTcpMeshProber`].
    #[must_use]
    pub fn new(config: TransportManagerConfig) -> Self {
        Self::with_prober(config, DefaultTcpMeshProber)
    }
}

impl<P: MeshCandidateProber + 'static> TransportManager<P> {
    /// Creates a [`TransportManager`] with a custom [`MeshCandidateProber`].
    #[must_use]
    pub fn with_prober(config: TransportManagerConfig, prober: P) -> Self {
        Self {
            config,
            prober: Arc::new(prober),
            last_diagnostics: RwLock::new(None),
        }
    }

    /// Returns the most recent [`TransportDiagnostics`] snapshot, if any probe has run.
    #[must_use]
    pub fn last_diagnostics(&self) -> Option<TransportDiagnostics> {
        self.last_diagnostics
            .read()
            .ok()
            .and_then(|guard| guard.clone())
    }

    /// Probes all `candidates` concurrently within configured deadlines and selects the
    /// highest-priority reachable candidate (`DirectLan` -> `Overlay` -> `WebRtcP2p` -> `BlindRelay`),
    /// breaking ties within the same tier by lowest measured RTT.
    ///
    /// # Errors
    /// Returns [`NetworkError::InvalidState`] if `candidates` is empty, or [`NetworkError::Protocol`]
    /// if no candidate is reachable.
    pub async fn select_best_candidate(
        &self,
        candidates: &[TransportCandidate],
    ) -> Result<TransportSelection> {
        if candidates.is_empty() {
            return Err(NetworkError::Transport(
                "No transport candidates provided to TransportManager".to_string(),
            ));
        }

        let mut join_set = JoinSet::new();
        for cand in candidates {
            let cand_clone = cand.clone();
            let prober = Arc::clone(&self.prober);
            let timeout = self.config.candidate_timeout;
            join_set.spawn(async move {
                match prober.probe(&cand_clone, timeout).await {
                    Ok(rtt_ms) => TransportProbeOutcome {
                        candidate: cand_clone,
                        reachable: true,
                        rtt_ms: Some(rtt_ms),
                        error: None,
                    },
                    Err(err) => TransportProbeOutcome {
                        candidate: cand_clone,
                        reachable: false,
                        rtt_ms: None,
                        error: Some(err.to_string()),
                    },
                }
            });
        }

        let mut outcomes: Vec<TransportProbeOutcome> = Vec::with_capacity(candidates.len());
        let collect_res = tokio::time::timeout(self.config.overall_timeout, async {
            while let Some(joined) = join_set.join_next().await {
                if let Ok(outcome) = joined {
                    outcomes.push(outcome);
                }
            }
        })
        .await;
        if collect_res.is_err() {
            join_set.abort_all();
            return Err(NetworkError::Timeout(format!(
                "Overall probe deadline exceeded ({}ms)",
                self.config.overall_timeout.as_millis()
            )));
        }

        outcomes.sort_by_key(|o| (o.candidate.kind, o.rtt_ms.unwrap_or(u64::MAX)));

        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let winner = outcomes.iter().find(|o| o.reachable).cloned();

        let Some(best) = winner else {
            let diag = TransportDiagnostics {
                probed_at_epoch_secs: now_secs,
                active_tier: None,
                active_endpoint: None,
                active_rtt_ms: None,
                fallback_used: false,
                fallback_reason: Some("All transport candidates failed".to_string()),
                probes: outcomes,
            };
            if let Ok(mut guard) = self.last_diagnostics.write() {
                *guard = Some(diag);
            }
            return Err(NetworkError::AllTiersExhausted);
        };

        let fallback_used = best.candidate.kind == MeshTransportKind::BlindRelay;
        let fallback_reason = if fallback_used {
            let failed_higher: Vec<String> = outcomes
                .iter()
                .filter(|o| !o.reachable && o.candidate.kind < MeshTransportKind::BlindRelay)
                .map(|o| {
                    format!(
                        "{}: {}",
                        o.candidate.kind.label(),
                        o.error.as_deref().unwrap_or("unreachable")
                    )
                })
                .collect();
            if failed_higher.is_empty() {
                Some("Only BlindRelay candidate was supplied".to_string())
            } else {
                Some(failed_higher.join("; "))
            }
        } else {
            None
        };

        let rtt_ms = best.rtt_ms.unwrap_or(0);
        let diagnostics = TransportDiagnostics {
            probed_at_epoch_secs: now_secs,
            active_tier: Some(best.candidate.kind),
            active_endpoint: Some(best.candidate.endpoint.clone()),
            active_rtt_ms: Some(rtt_ms),
            fallback_used,
            fallback_reason,
            probes: outcomes,
        };

        if let Ok(mut guard) = self.last_diagnostics.write() {
            *guard = Some(diagnostics.clone());
        }

        Ok(TransportSelection {
            selected: best.candidate,
            rtt_ms,
            diagnostics,
        })
    }

    /// Re-evaluates `candidates` after a network roaming event (`FR-CONN-003`), reporting
    /// whether the connection promoted to a better tier or degraded to a fallback tier.
    ///
    /// # Errors
    /// Propagates [`NetworkError`] if probing fails or all candidates are unreachable.
    pub async fn handle_roaming_event(
        &self,
        event: RoamingEvent,
        candidates: &[TransportCandidate],
    ) -> Result<RoamingTransitionReport> {
        let previous_tier = self.last_diagnostics().and_then(|d| d.active_tier);
        let selection = self.select_best_candidate(candidates).await?;
        let new_tier = selection.selected.kind;
        let promoted = previous_tier.is_some_and(|prev| new_tier < prev);
        let degraded = previous_tier.is_some_and(|prev| new_tier > prev);

        Ok(RoamingTransitionReport {
            event,
            previous_tier,
            new_tier,
            promoted,
            degraded,
            diagnostics: selection.diagnostics,
        })
    }
}

/// Classifies an endpoint URL or `host:port` into its expected [`MeshTransportKind`].
#[must_use]
pub fn classify_endpoint_kind(endpoint: &str) -> MeshTransportKind {
    let lower = endpoint.trim().to_ascii_lowercase();
    if lower.starts_with("webrtc://") {
        return MeshTransportKind::WebRtcP2p;
    }
    if lower.starts_with("relay://") || lower.contains("umh-relay") {
        return MeshTransportKind::BlindRelay;
    }

    let stripped = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let host_port = stripped.split('/').next().unwrap_or(stripped);
    let host = if let Some(bracketed) = host_port.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or(host_port)
    } else {
        host_port.split(':').next().unwrap_or(host_port)
    };

    if host.ends_with(".ts.net") || host.ends_with(".tailscale.net") || host.ends_with(".wg.local")
    {
        return MeshTransportKind::Overlay;
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) if is_cgnat_overlay_v4(v4) => MeshTransportKind::Overlay,
            IpAddr::V4(v4) if v4.is_private() || v4.is_loopback() || v4.is_link_local() => {
                MeshTransportKind::DirectLan
            }
            IpAddr::V6(v6) if v6.is_loopback() || v6.is_unique_local() => {
                MeshTransportKind::DirectLan
            }
            _ => MeshTransportKind::BlindRelay,
        };
    }

    if host == "localhost" || host.ends_with(".local") || host.ends_with(".lan") {
        return MeshTransportKind::DirectLan;
    }

    MeshTransportKind::Overlay
}

/// Returns `true` if `ip` falls inside RFC 6598 `100.64.0.0/10` (used by Tailscale/Headscale overlays).
fn is_cgnat_overlay_v4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 100 && (64..=127).contains(&b)
}
