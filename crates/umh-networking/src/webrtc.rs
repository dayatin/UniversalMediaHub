//! WebRTC ICE / STUN (RFC 5389) / TURN configuration, signed SDP/ICE signaling envelopes,
//! and Tier-3 P2P probing for the Universal Device Mesh (`FR-CONN-002`, `GAP-03`).
//!
//! **Architectural Boundary:** Cloudflare Workers are HTTP/WebSocket edge scripts and are
//! **NOT** generic UDP/TCP TURN or media relays. [`IceServerConfig::validate`] enforces valid
//! `stun:`/`stuns:`/`turn:`/`turns:` URIs and explicitly rejects Cloudflare Workers/Pages hostnames.

#![forbid(unsafe_code)]

use crate::discovery::{hex_decode, hex_encode};
use crate::error::{NetworkError, Result};
use crate::transport_manager::{
    DefaultTcpMeshProber, MeshCandidateProber, MeshTransportKind, TransportCandidate,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use umh_crypto::identity::DeviceIdentityKeypair;

/// RFC 5389 STUN Magic Cookie (`0x2112A442`).
pub const STUN_MAGIC_COOKIE: u32 = 0x2112_A442;
/// RFC 5389 STUN Binding Request message type (`0x0001`).
pub const STUN_BINDING_REQUEST: u16 = 0x0001;
/// RFC 5389 STUN Binding Success Response message type (`0x0101`).
pub const STUN_BINDING_SUCCESS_RESPONSE: u16 = 0x0101;
/// RFC 5389 `MAPPED-ADDRESS` attribute type (`0x0001`).
pub const STUN_ATTR_MAPPED_ADDRESS: u16 = 0x0001;
/// RFC 5389 `XOR-MAPPED-ADDRESS` attribute type (`0x0020`).
pub const STUN_ATTR_XOR_MAPPED_ADDRESS: u16 = 0x0020;

/// Declarative ICE server entry (external or self-hosted STUN/TURN, e.g. `coturn`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IceServerConfig {
    /// STUN/TURN server URIs (`stun:host:3478`, `turn:host:3478`, `turns:host:5349`).
    pub urls: Vec<String>,
    /// Optional TURN username.
    #[serde(default)]
    pub username: Option<String>,
    /// Optional TURN credential (redacted in logs when serialized safely).
    #[serde(default)]
    pub credential: Option<String>,
}

impl IceServerConfig {
    /// Creates a STUN-only ICE server configuration.
    #[must_use]
    pub fn stun(url: impl Into<String>) -> Self {
        Self {
            urls: vec![url.into()],
            username: None,
            credential: None,
        }
    }

    /// Creates a TURN/TURNS ICE server configuration with credentials.
    #[must_use]
    pub fn turn(
        url: impl Into<String>,
        username: impl Into<String>,
        credential: impl Into<String>,
    ) -> Self {
        Self {
            urls: vec![url.into()],
            username: Some(username.into()),
            credential: Some(credential.into()),
        }
    }

    /// Validates all configured ICE URIs, enforcing `stun:`/`stuns:`/`turn:`/`turns:` schemes
    /// and explicitly rejecting Cloudflare Workers/Pages hostnames (which cannot act as TURN relays).
    ///
    /// # Errors
    /// Returns [`NetworkError::Transport`] if any URI is empty, uses an invalid scheme, lacks
    /// TURN credentials, or points to a Cloudflare Workers/Pages hostname.
    pub fn validate(&self) -> Result<()> {
        if self.urls.is_empty() {
            return Err(NetworkError::Transport(
                "IceServerConfig must specify at least one STUN/TURN URI".to_string(),
            ));
        }
        for raw in &self.urls {
            let trimmed = raw.trim();
            let lower = trimmed.to_ascii_lowercase();
            let (scheme, rest) = lower.split_once(':').ok_or_else(|| {
                NetworkError::Transport(format!("Invalid ICE server URI '{trimmed}'"))
            })?;
            if !matches!(scheme, "stun" | "stuns" | "turn" | "turns") {
                return Err(NetworkError::Transport(format!(
                    "Unsupported ICE URI scheme '{scheme}' in '{trimmed}' (expected stun/stuns/turn/turns)"
                )));
            }
            let host_part = rest
                .trim_start_matches("//")
                .split(['/', '?'])
                .next()
                .unwrap_or("");
            let host = if let Some(bracketed) = host_part.strip_prefix('[') {
                bracketed.split(']').next().unwrap_or("")
            } else {
                host_part.split(':').next().unwrap_or("")
            };
            if host.is_empty() {
                return Err(NetworkError::Transport(format!(
                    "ICE server URI '{trimmed}' is missing a host"
                )));
            }
            if host.ends_with(".workers.dev") || host.ends_with(".pages.dev") {
                return Err(NetworkError::Transport(format!(
                    "Cloudflare Workers/Pages host '{host}' cannot be used as a STUN/TURN media relay; configure a real STUN/TURN server (e.g. coturn) or umh-relay"
                )));
            }
            if matches!(scheme, "turn" | "turns")
                && (self.username.as_deref().unwrap_or("").trim().is_empty()
                    || self.credential.as_deref().unwrap_or("").trim().is_empty())
            {
                return Err(NetworkError::Transport(format!(
                    "TURN URI '{trimmed}' requires non-empty username and credential"
                )));
            }
        }
        Ok(())
    }
}

/// Result of a live RFC 5389 STUN Binding probe over UDP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StunProbeResult {
    /// STUN server socket address that responded.
    pub server_addr: SocketAddr,
    /// Server-reflexive public address observed by the STUN server.
    pub reflexive_addr: SocketAddr,
    /// Measured UDP round-trip latency in milliseconds.
    pub rtt_ms: u64,
}

/// Builds a 20-byte RFC 5389 STUN Binding Request with the given 96-bit transaction ID.
#[must_use]
pub fn build_stun_binding_request(tx_id: [u8; 12]) -> [u8; 20] {
    let mut pkt = [0u8; 20];
    pkt[0..2].copy_from_slice(&STUN_BINDING_REQUEST.to_be_bytes());
    pkt[2..4].copy_from_slice(&0u16.to_be_bytes());
    pkt[4..8].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
    pkt[8..20].copy_from_slice(&tx_id);
    pkt
}

/// Builds an RFC 5389 STUN Binding Success Response carrying an `XOR-MAPPED-ADDRESS` attribute.
/// Used for deterministic testing and embedded STUN diagnostics.
#[must_use]
pub fn build_stun_binding_response(tx_id: [u8; 12], mapped: SocketAddr) -> Vec<u8> {
    let mut attr_val = Vec::new();
    attr_val.push(0u8); // reserved
    let xport = mapped.port() ^ ((STUN_MAGIC_COOKIE >> 16) as u16);
    match mapped.ip() {
        IpAddr::V4(v4) => {
            attr_val.push(0x01); // IPv4
            attr_val.extend_from_slice(&xport.to_be_bytes());
            let xip = u32::from_be_bytes(v4.octets()) ^ STUN_MAGIC_COOKIE;
            attr_val.extend_from_slice(&xip.to_be_bytes());
        }
        IpAddr::V6(v6) => {
            attr_val.push(0x02); // IPv6
            attr_val.extend_from_slice(&xport.to_be_bytes());
            let mut mask = [0u8; 16];
            mask[0..4].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
            mask[4..16].copy_from_slice(&tx_id);
            let octets = v6.octets();
            for i in 0..16 {
                attr_val.push(octets[i] ^ mask[i]);
            }
        }
    }

    let attr_len = u16::try_from(attr_val.len()).unwrap_or(0);
    let msg_len = 4u16.saturating_add(attr_len);
    let mut pkt = Vec::with_capacity(20 + msg_len as usize);
    pkt.extend_from_slice(&STUN_BINDING_SUCCESS_RESPONSE.to_be_bytes());
    pkt.extend_from_slice(&msg_len.to_be_bytes());
    pkt.extend_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
    pkt.extend_from_slice(&tx_id);
    pkt.extend_from_slice(&STUN_ATTR_XOR_MAPPED_ADDRESS.to_be_bytes());
    pkt.extend_from_slice(&attr_len.to_be_bytes());
    pkt.extend_from_slice(&attr_val);
    pkt
}

/// Parses an RFC 5389 STUN Binding Success Response, verifying the magic cookie and transaction ID
/// and extracting the server-reflexive [`SocketAddr`] from `XOR-MAPPED-ADDRESS` or `MAPPED-ADDRESS`.
///
/// # Errors
/// Returns [`NetworkError::Transport`] if the packet is truncated, mismatched, or lacks a mapped address.
pub fn parse_stun_binding_response(packet: &[u8], expected_tx_id: [u8; 12]) -> Result<SocketAddr> {
    if packet.len() < 20 {
        return Err(NetworkError::Transport(
            "STUN response shorter than 20-byte header".to_string(),
        ));
    }
    let msg_type = u16::from_be_bytes([packet[0], packet[1]]);
    if msg_type != STUN_BINDING_SUCCESS_RESPONSE {
        return Err(NetworkError::Transport(format!(
            "Unexpected STUN message type 0x{msg_type:04x}"
        )));
    }
    let msg_len = usize::from(u16::from_be_bytes([packet[2], packet[3]]));
    let cookie = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);
    if cookie != STUN_MAGIC_COOKIE {
        return Err(NetworkError::Transport(
            "Invalid STUN magic cookie".to_string(),
        ));
    }
    if packet[8..20] != expected_tx_id {
        return Err(NetworkError::Transport(
            "STUN response transaction ID mismatch".to_string(),
        ));
    }
    if packet.len() < 20 + msg_len {
        return Err(NetworkError::Transport(
            "STUN response truncated before declared length".to_string(),
        ));
    }

    let attrs = &packet[20..20 + msg_len];
    let mut offset = 0usize;
    let mut fallback_mapped: Option<SocketAddr> = None;

    while offset + 4 <= attrs.len() {
        let attr_type = u16::from_be_bytes([attrs[offset], attrs[offset + 1]]);
        let attr_len = usize::from(u16::from_be_bytes([attrs[offset + 2], attrs[offset + 3]]));
        offset += 4;
        if offset + attr_len > attrs.len() {
            break;
        }
        let val = &attrs[offset..offset + attr_len];
        if attr_type == STUN_ATTR_XOR_MAPPED_ADDRESS {
            if let Some(addr) = decode_mapped_address(val, true, expected_tx_id) {
                return Ok(addr);
            }
        } else if attr_type == STUN_ATTR_MAPPED_ADDRESS && fallback_mapped.is_none() {
            fallback_mapped = decode_mapped_address(val, false, expected_tx_id);
        }
        // RFC 5389 attributes are padded to 4-byte boundaries.
        let padded = (attr_len + 3) & !3;
        offset = offset.saturating_add(padded);
    }

    fallback_mapped.ok_or_else(|| {
        NetworkError::Transport(
            "STUN response contained neither XOR-MAPPED-ADDRESS nor MAPPED-ADDRESS".to_string(),
        )
    })
}

fn decode_mapped_address(val: &[u8], xor: bool, tx_id: [u8; 12]) -> Option<SocketAddr> {
    if val.len() < 8 {
        return None;
    }
    let family = val[1];
    let raw_port = u16::from_be_bytes([val[2], val[3]]);
    let port = if xor {
        raw_port ^ ((STUN_MAGIC_COOKIE >> 16) as u16)
    } else {
        raw_port
    };
    match family {
        0x01 if val.len() >= 8 => {
            let raw_ip = u32::from_be_bytes([val[4], val[5], val[6], val[7]]);
            let ip = if xor {
                raw_ip ^ STUN_MAGIC_COOKIE
            } else {
                raw_ip
            };
            Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::from(ip)), port))
        }
        0x02 if val.len() >= 20 => {
            let mut octets = [0u8; 16];
            octets.copy_from_slice(&val[4..20]);
            if xor {
                let mut mask = [0u8; 16];
                mask[0..4].copy_from_slice(&STUN_MAGIC_COOKIE.to_be_bytes());
                mask[4..16].copy_from_slice(&tx_id);
                for i in 0..16 {
                    octets[i] ^= mask[i];
                }
            }
            Some(SocketAddr::new(IpAddr::V6(Ipv6Addr::from(octets)), port))
        }
        _ => None,
    }
}

/// Sends a real RFC 5389 STUN Binding Request over UDP to `server_addr` and returns the
/// discovered server-reflexive address and measured RTT.
///
/// # Errors
/// Returns [`NetworkError::Io`], [`NetworkError::Timeout`], or [`NetworkError::Transport`] on failure.
pub async fn probe_stun_server(
    server_addr: SocketAddr,
    timeout: Duration,
) -> Result<StunProbeResult> {
    let bind_addr: SocketAddr = match server_addr {
        SocketAddr::V4(_) => SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0),
        SocketAddr::V6(_) => SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0),
    };
    let socket = UdpSocket::bind(bind_addr).await.map_err(NetworkError::Io)?;
    socket
        .connect(server_addr)
        .await
        .map_err(NetworkError::Io)?;

    let mut tx_id = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut tx_id);
    let req = build_stun_binding_request(tx_id);

    let started = Instant::now();
    socket.send(&req).await.map_err(NetworkError::Io)?;

    let mut buf = [0u8; 512];
    let n = tokio::time::timeout(timeout, socket.recv(&mut buf))
        .await
        .map_err(|_| NetworkError::Timeout(format!("STUN probe to {server_addr} timed out")))?
        .map_err(NetworkError::Io)?;

    let reflexive_addr = parse_stun_binding_response(&buf[..n], tx_id)?;
    let rtt_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(StunProbeResult {
        server_addr,
        reflexive_addr,
        rtt_ms,
    })
}

/// ICE candidate type per RFC 5245.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IceCandidateType {
    /// Local interface address.
    Host,
    /// Server-reflexive NAT address discovered via STUN.
    Srflx,
    /// Relayed address allocated on an external/self-hosted TURN server.
    Relay,
}

/// Structured ICE candidate exchanged during WebRTC signaling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IceCandidate {
    /// Candidate foundation identifier.
    pub foundation: String,
    /// Candidate priority (RFC 5245).
    pub priority: u32,
    /// Candidate IP address.
    pub address: IpAddr,
    /// Candidate UDP/TCP port.
    pub port: u16,
    /// Candidate type (`host`, `srflx`, `relay`).
    pub candidate_type: IceCandidateType,
}

/// Payload carried inside an Ed25519-signed WebRTC [`SignalingEnvelope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SignalingPayload {
    /// WebRTC SDP Offer with optional initial ICE candidates.
    SdpOffer {
        /// SDP session description text.
        sdp: String,
        /// Initial gathered ICE candidates.
        candidates: Vec<IceCandidate>,
    },
    /// WebRTC SDP Answer with optional initial ICE candidates.
    SdpAnswer {
        /// SDP session description text.
        sdp: String,
        /// Initial gathered ICE candidates.
        candidates: Vec<IceCandidate>,
    },
    /// Trickle ICE candidate batch.
    IceCandidates {
        /// Gathered ICE candidates.
        candidates: Vec<IceCandidate>,
    },
}

/// Ed25519-signed signaling message exchanged over LAN, Hub, or Cloudflare signaling rooms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalingEnvelope {
    /// Sender canonical `DeviceId`.
    pub from_device_id: String,
    /// Sender Ed25519 verifying key in lowercase hex.
    pub from_public_key_hex: String,
    /// Target peer `DeviceId`.
    pub to_device_id: String,
    /// Unique signaling session ID.
    pub session_id: String,
    /// Unix epoch timestamp in seconds.
    pub timestamp_secs: u64,
    /// Signaling payload (SDP Offer/Answer or Trickle ICE).
    pub payload: SignalingPayload,
    /// Hex-encoded Ed25519 signature over canonical JSON bytes.
    pub signature_hex: String,
}

impl SignalingEnvelope {
    fn canonical_bytes(
        from_device_id: &str,
        to_device_id: &str,
        session_id: &str,
        timestamp_secs: u64,
        payload: &SignalingPayload,
    ) -> Result<Vec<u8>> {
        serde_json::to_vec(&(
            "UMH_WEBRTC_SIGNAL_V1",
            from_device_id,
            to_device_id,
            session_id,
            timestamp_secs,
            payload,
        ))
        .map_err(|e| {
            NetworkError::Transport(format!("Failed encoding signaling canonical bytes: {e}"))
        })
    }

    /// Builds and signs a [`SignalingEnvelope`] using the sender's Ed25519 keypair.
    ///
    /// # Errors
    /// Returns [`NetworkError::Transport`] if serialization fails.
    pub fn build_signed(
        sender: &DeviceIdentityKeypair,
        to_device_id: impl Into<String>,
        session_id: impl Into<String>,
        timestamp_secs: u64,
        payload: SignalingPayload,
    ) -> Result<Self> {
        let from_device_id = sender.device_id();
        let from_public_key_hex = hex_encode(&sender.signing_public());
        let to_id = to_device_id.into();
        let sess_id = session_id.into();
        let bytes =
            Self::canonical_bytes(&from_device_id, &to_id, &sess_id, timestamp_secs, &payload)?;
        let sig = sender.sign(&bytes);
        Ok(Self {
            from_device_id,
            from_public_key_hex,
            to_device_id: to_id,
            session_id: sess_id,
            timestamp_secs,
            payload,
            signature_hex: hex_encode(&sig),
        })
    }

    /// Verifies that the sender's Ed25519 public key matches `from_device_id` and that
    /// `signature_hex` is a valid signature over the envelope contents.
    ///
    /// # Errors
    /// Returns [`NetworkError::Transport`] if the key, device ID, or signature is invalid.
    pub fn verify(&self) -> Result<()> {
        let pk_vec = hex_decode(self.from_public_key_hex.trim())
            .ok_or_else(|| NetworkError::Transport("Invalid sender public key hex".to_string()))?;
        let pk: [u8; 32] = pk_vec.try_into().map_err(|_| {
            NetworkError::Transport("Sender public key must be 32 bytes".to_string())
        })?;

        let expected_id = umh_crypto::fingerprint::compute_device_id(&pk);
        if expected_id != self.from_device_id {
            return Err(NetworkError::Transport(
                "Signaling envelope from_device_id does not match Ed25519 public key".to_string(),
            ));
        }

        let sig_vec = hex_decode(self.signature_hex.trim())
            .ok_or_else(|| NetworkError::Transport("Invalid signature hex".to_string()))?;
        let sig: [u8; 64] = sig_vec.try_into().map_err(|_| {
            NetworkError::Transport("Ed25519 signature must be 64 bytes".to_string())
        })?;

        let bytes = Self::canonical_bytes(
            &self.from_device_id,
            &self.to_device_id,
            &self.session_id,
            self.timestamp_secs,
            &self.payload,
        )?;
        DeviceIdentityKeypair::verify(&pk, &bytes, &sig).map_err(|e| {
            NetworkError::Transport(format!("Signaling signature verification failed: {e}"))
        })
    }
}

/// Composite [`MeshCandidateProber`] combining [`DefaultTcpMeshProber`] for LAN/Overlay/Relay
/// with live RFC 5389 UDP STUN probing for Tier-3 [`MeshTransportKind::WebRtcP2p`] candidates.
#[derive(Debug, Clone)]
pub struct WebRtcMeshProber {
    tcp: DefaultTcpMeshProber,
    stun_servers: Vec<SocketAddr>,
}

impl WebRtcMeshProber {
    /// Creates a [`WebRtcMeshProber`] configured with one or more STUN server UDP socket addresses.
    #[must_use]
    pub fn new(stun_servers: Vec<SocketAddr>) -> Self {
        Self {
            tcp: DefaultTcpMeshProber,
            stun_servers,
        }
    }
}

#[async_trait::async_trait]
impl MeshCandidateProber for WebRtcMeshProber {
    async fn probe(&self, candidate: &TransportCandidate, timeout: Duration) -> Result<u64> {
        if candidate.kind != MeshTransportKind::WebRtcP2p {
            return self.tcp.probe(candidate, timeout).await;
        }
        if self.stun_servers.is_empty() {
            return Err(NetworkError::Transport(
                "No STUN servers configured for WebRTC P2P probing".to_string(),
            ));
        }
        let mut last_err = None;
        for &stun_addr in &self.stun_servers {
            match probe_stun_server(stun_addr, timeout).await {
                Ok(res) => return Ok(res.rtt_ms),
                Err(err) => last_err = Some(err),
            }
        }
        Err(last_err.unwrap_or_else(|| {
            NetworkError::Transport("All configured STUN servers failed".to_string())
        }))
    }
}
