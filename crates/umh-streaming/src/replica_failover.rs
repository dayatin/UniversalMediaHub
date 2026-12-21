//! Distributed media replica ranking and mid-session multi-source streaming failover (`Subphase 5.1.2`).
//!
//! Ranks all `Online` replicas of a logical media file by transport locality, Direct Play capability,
//! and measured latency, and fails over mid-session while preserving seek position, audio track,
//! subtitle track, and ABR tier.

use crate::error::{Result, StreamingError};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Transport tier of a media replica ordered from lowest-latency/local to highest-latency/remote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ReplicaTransportTier {
    /// Already cached / pinned locally for offline playback.
    OfflineLocalCache = 0,
    /// Direct LAN / same-subnet peer or local storage.
    DirectLan = 1,
    /// Overlay mesh (Tailscale / WireGuard / Headscale).
    OverlayMesh = 2,
    /// Direct WebRTC P2P data channel / peer endpoint.
    DirectP2p = 3,
    /// Self-hosted E2EE `umh-relay` blind tunnel fallback.
    BlindRelay = 4,
    /// Native cloud bucket / OpenDAL remote source.
    CloudObject = 5,
}

/// Current health/availability of a physical replica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplicaAvailability {
    /// Source node is reachable and mounted.
    Online,
    /// Source node is reachable with elevated latency/packet loss.
    Degraded,
    /// Source node or removable volume is offline.
    Offline,
}

/// Candidate physical replica capable of serving a logical media file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaReplicaCandidate {
    /// Unique physical replica identifier.
    pub replica_id: String,
    /// Owning node identifier.
    pub node_id: String,
    /// Owning storage source identifier.
    pub source_id: String,
    /// Direct or proxied playback URL for this replica.
    pub stream_url: String,
    /// Transport tier to reach this replica.
    pub transport_tier: ReplicaTransportTier,
    /// Current availability state.
    pub availability: ReplicaAvailability,
    /// Measured round-trip latency in milliseconds.
    pub rtt_ms: u32,
    /// Whether this replica can serve the stream without transcoding.
    pub supports_direct_play: bool,
    /// Optional BLAKE3 content hash verifying identical logical media bytes.
    pub blake3_hash: Option<String>,
}

/// Client playback state preserved across a mid-session source failover.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybackFailoverContext {
    /// Current playback timestamp in seconds.
    pub resume_position_secs: u64,
    /// Active audio track identifier (if selected).
    pub selected_audio_track: Option<String>,
    /// Active subtitle track identifier (if selected).
    pub selected_subtitle_track: Option<String>,
    /// Active ABR quality tier index.
    pub active_abr_tier_index: usize,
}

/// Result of selecting or failing over to a healthy replica.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplicaFailoverDecision {
    /// Selected healthy replica to resume playback from.
    pub selected_replica: MediaReplicaCandidate,
    /// Total failovers performed in this session.
    pub failover_count: u32,
    /// Preserved playback context (position, audio, subtitles, ABR tier).
    pub preserved_context: PlaybackFailoverContext,
    /// Replica IDs previously marked failed in this session.
    pub skipped_replicas: Vec<String>,
}

/// Ranks healthy media replicas deterministically by availability, transport tier,
/// Direct Play support, and latency (RTT).
#[must_use]
pub fn rank_media_replicas(candidates: &[MediaReplicaCandidate]) -> Vec<MediaReplicaCandidate> {
    let mut eligible: Vec<MediaReplicaCandidate> = candidates
        .iter()
        .filter(|c| c.availability != ReplicaAvailability::Offline)
        .cloned()
        .collect();

    eligible.sort_by(|a, b| {
        let a_degraded = u8::from(a.availability != ReplicaAvailability::Online);
        let b_degraded = u8::from(b.availability != ReplicaAvailability::Online);
        a_degraded
            .cmp(&b_degraded)
            .then_with(|| a.transport_tier.cmp(&b.transport_tier))
            .then_with(|| (!a.supports_direct_play).cmp(&(!b.supports_direct_play)))
            .then_with(|| a.rtt_ms.cmp(&b.rtt_ms))
            .then_with(|| a.replica_id.cmp(&b.replica_id))
    });
    eligible
}

/// Stateful per-session coordinator managing initial replica selection and automatic
/// mid-session failover when a node disconnects or stalls.
#[derive(Debug, Clone)]
pub struct MultiSourceFailoverCoordinator {
    ranked: Vec<MediaReplicaCandidate>,
    failed_ids: HashSet<String>,
    failover_count: u32,
}

impl MultiSourceFailoverCoordinator {
    /// Creates a new failover coordinator from discovered physical replicas.
    #[must_use]
    pub fn new(candidates: &[MediaReplicaCandidate]) -> Self {
        Self {
            ranked: rank_media_replicas(candidates),
            failed_ids: HashSet::new(),
            failover_count: 0,
        }
    }

    /// Selects the highest-ranked currently healthy replica.
    ///
    /// # Errors
    /// Returns [`StreamingError::Io`] if no healthy replicas remain.
    pub fn select_initial(&self) -> Result<MediaReplicaCandidate> {
        self.ranked
            .iter()
            .find(|c| !self.failed_ids.contains(&c.replica_id))
            .cloned()
            .ok_or_else(|| {
                StreamingError::Io(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "no online media replicas available",
                ))
            })
    }

    /// Records `failed_replica_id` as failed and seamlessly selects the next highest-ranked
    /// healthy replica while preserving seek position, audio/subtitle tracks, and ABR tier.
    ///
    /// # Errors
    /// Returns [`StreamingError::Io`] if all replicas have been exhausted.
    pub fn failover_on_source_drop(
        &mut self,
        failed_replica_id: &str,
        context: PlaybackFailoverContext,
    ) -> Result<ReplicaFailoverDecision> {
        self.failed_ids.insert(failed_replica_id.to_string());
        let next = self.select_initial()?;
        self.failover_count += 1;
        let mut skipped: Vec<String> = self.failed_ids.iter().cloned().collect();
        skipped.sort();
        Ok(ReplicaFailoverDecision {
            selected_replica: next,
            failover_count: self.failover_count,
            preserved_context: context,
            skipped_replicas: skipped,
        })
    }

    /// Returns the number of failovers executed in this session.
    #[must_use]
    pub const fn failover_count(&self) -> u32 {
        self.failover_count
    }
}
