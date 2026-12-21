//! `umh-networking`: Hybrid 4-tier connection orchestration and discovery for Universal Media Hub.
//!
//! Provides the foundational networking transport, socket primitives, framing protocol,
//! keep-alive heartbeats, and connection state machine.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod casting;
pub mod cf_discovery;
pub mod discovery;
pub mod error;
pub mod framing;
pub mod heartbeat;
pub mod orchestrator;
pub mod relay;
pub mod state;
pub mod transport;
pub mod transport_manager;
pub mod webrtc;

pub use casting::{
    build_dlna_soap_action, build_dlna_soap_set_av_transport_uri, build_ssdp_msearch_packet,
    compute_cast_target_id, dispatch_dlna_soap_command, extract_xml_tag, format_dlna_duration_hms,
    parse_dlna_device_xml, parse_mdns_cast_response, parse_ssdp_response, CastDiscoveryService,
    CastProtocol, CastTarget, DiscoverCastResponse, RegisterCastTargetRequest,
    MDNS_AIRPLAY_SERVICE, MDNS_ANDROID_TV_SERVICE, MDNS_CHROMECAST_SERVICE, MDNS_UMH_SERVICE,
    SSDP_MULTICAST_IPV4, SSDP_PORT, SSDP_ST_ALL, SSDP_ST_DIAL, SSDP_ST_MEDIA_RENDERER,
};
pub use cf_discovery::{
    derive_default_hub_code, normalize_discovery_code, normalize_worker_base_url,
    register_hub_with_worker, DiscoveryEndpoints, SignedRegisterPayload, SignedRevokePayload,
    DEFAULT_DISCOVERY_HEARTBEAT_SECS,
};
pub use discovery::{
    build_dns_query_packet, build_dns_response_packet, compute_salted_host_id,
    extract_announcement_from_packet, hex_decode, hex_encode, matches_salted_host_id,
    parse_dns_packet, DiscoveredNode, DiscoveryAnnouncement, DiscoveryBrowser, DiscoveryResponder,
    EnrolledCandidate, NodeRole, SimulatedDiscoveryBus, SimulatedDiscoveryNode, DEFAULT_NODE_TTL,
    DISCOVERY_PROTOCOL_VERSION, MDNS_MULTICAST_IPV4, MDNS_PORT, SERVICE_NAME,
};
pub use error::{NetworkError, Result};
pub use framing::{
    Frame, FrameHeader, MessageType, CURRENT_VERSION, FLAG_COMPRESSED, FLAG_ENCRYPTED, FLAG_FIN,
    FLAG_NONE, FLAG_URGENT, HEADER_LEN, MAGIC, MAX_PAYLOAD_LEN,
};
pub use heartbeat::{HeartbeatConfig, HeartbeatSupervisor};
pub use orchestrator::{
    ActiveConnection, CandidateProber, ConnectionOrchestrator, HappyEyeballsConfig,
    SessionResumeToken, TcpCandidateProber, TierCandidate,
};
pub use relay::{
    RelayAdmissionTicket, RelayBridge, RelayClusterMember, RelayClusterPool, RelayConfig,
    RelayHealthStatus, RelayNonceCache, RelayRoutingStrategy, RelayServer, RelaySessionManager,
    RelayStreamMetrics, DEFAULT_MAX_TICKET_TTL_SECS, RELAY_BUFFER_SIZE_PER_DIRECTION,
    RELAY_MAX_BUFFER_PER_STREAM,
};
pub use state::{is_valid_transition, ConnectionState, ConnectionTracker};
pub use transport::{AsyncTransport, MemoryTransport, TcpTransport, DEFAULT_READ_BUF_CAPACITY};
pub use transport_manager::{
    classify_endpoint_kind, DefaultTcpMeshProber, MeshCandidateProber, MeshTransportKind,
    RoamingEvent, RoamingTransitionReport, TransportCandidate, TransportDiagnostics,
    TransportManager, TransportManagerConfig, TransportProbeOutcome, TransportSelection,
};
pub use webrtc::{
    build_stun_binding_request, build_stun_binding_response, parse_stun_binding_response,
    probe_stun_server, IceCandidate, IceCandidateType, IceServerConfig, SignalingEnvelope,
    SignalingPayload, StunProbeResult, WebRtcMeshProber, STUN_MAGIC_COOKIE,
};

/// The 4 connection tiers in order of preference.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum ConnectionTier {
    /// Direct Local Area Network socket.
    DirectLan = 1,
    /// Direct WAN connection via UPnP/PCP/NAT-PMP port forwarding.
    DirectRemote = 2,
    /// Encrypted mesh or overlay network (WireGuard / Tailscale).
    EncryptedOverlay = 3,
    /// Self-hosted zero-knowledge blind relay.
    BlindRelay = 4,
}

impl std::fmt::Display for ConnectionTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DirectLan => write!(f, "Direct LAN"),
            Self::DirectRemote => write!(f, "Direct Remote"),
            Self::EncryptedOverlay => write!(f, "Encrypted Overlay"),
            Self::BlindRelay => write!(f, "Self-Hosted Blind Relay"),
        }
    }
}
