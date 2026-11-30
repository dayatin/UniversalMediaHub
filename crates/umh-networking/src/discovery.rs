//! Zero-PII Local Network Discovery Engine (`FR-NET-002`, `NFR-SEC-004`).
//!
//! Provides privacy-preserving local node advertisement and discovery using mDNS/DNS-SD
//! over `_umh._tcp.local.`.
//!
//! Core Security Invariant:
//! Cleartext usernames, device names, media library titles, and folder paths are NEVER
//! broadcast over local multicast. Instead, an opaque truncated BLAKE3 hash
//! (`hid = hex(BLAKE3("UMH-MDNS-SALT-V1" || Salt || PublicKey)[0..16])`) is advertised.
//! Only paired clients possessing the installation salt and public key can correlate the announcement.

use crate::error::{NetworkError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

/// Standard mDNS multicast IPv4 address: `224.0.0.251`.
pub const MDNS_MULTICAST_IPV4: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);

/// Standard mDNS UDP port: `5353`.
pub const MDNS_PORT: u16 = 5353;

/// Canonical DNS-SD service identifier for Universal Media Hub.
pub const SERVICE_NAME: &str = "_umh._tcp.local";

/// Cryptographic domain separation salt prefix for mDNS host ID calculation.
pub const SALT_DOMAIN_SEPARATOR: &[u8] = b"UMH-MDNS-SALT-V1";

/// Discovery protocol wire version.
pub const DISCOVERY_PROTOCOL_VERSION: u16 = 1;

/// Default discovered node retention TTL (120 seconds).
pub const DEFAULT_NODE_TTL: Duration = Duration::from_secs(120);

/// Computes a 16-byte truncated BLAKE3 salted host discovery identifier.
///
/// Formula: `BLAKE3("UMH-MDNS-SALT-V1" || Installation_Salt || Device_Public_Key)[0..16]`
pub fn compute_salted_host_id(installation_salt: &[u8], device_public_key: &[u8]) -> [u8; 16] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(SALT_DOMAIN_SEPARATOR);
    hasher.update(installation_salt);
    hasher.update(device_public_key);
    let hash = hasher.finalize();
    let mut hid = [0u8; 16];
    hid.copy_from_slice(&hash.as_bytes()[0..16]);
    hid
}

/// Encodes binary data into a lowercase hexadecimal ASCII string.
pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX_CHARS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX_CHARS[(b >> 4) as usize] as char);
        s.push(HEX_CHARS[(b & 0x0F) as usize] as char);
    }
    s
}

/// Decodes a hexadecimal ASCII string into binary bytes.
pub fn hex_decode(hex_str: &str) -> Option<Vec<u8>> {
    if !hex_str.len().is_multiple_of(2) {
        return None;
    }
    let mut bytes = Vec::with_capacity(hex_str.len() / 2);
    let chars = hex_str.as_bytes();
    for i in (0..chars.len()).step_by(2) {
        let hi = hex_nibble(chars[i])?;
        let lo = hex_nibble(chars[i + 1])?;
        bytes.push((hi << 4) | lo);
    }
    Some(bytes)
}

fn hex_nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// Checks whether an advertised hex host ID matches an enrolled device's credentials.
pub fn matches_salted_host_id(
    installation_salt: &[u8],
    device_public_key: &[u8],
    advertised_hex: &str,
) -> bool {
    let expected = compute_salted_host_id(installation_salt, device_public_key);
    let expected_hex = hex_encode(&expected);
    expected_hex.eq_ignore_ascii_case(advertised_hex)
}

/// Role of a node participating in Universal Media Hub network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeRole {
    /// Primary Hub managing accounts, catalog index, and access control.
    PrimaryHub,
    /// Enrolled Storage Host Node sharing localized storage roots.
    StorageNode,
}

impl NodeRole {
    /// String identifier for DNS-SD TXT record.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PrimaryHub => "hub",
            Self::StorageNode => "node",
        }
    }

    /// Parses role from TXT record string.
    pub fn parse_role(s: &str) -> Option<Self> {
        match s {
            "hub" => Some(Self::PrimaryHub),
            "node" => Some(Self::StorageNode),
            _ => None,
        }
    }
}

impl std::str::FromStr for NodeRole {
    type Err = NetworkError;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        Self::parse_role(s)
            .ok_or_else(|| NetworkError::Discovery(format!("Unknown node role '{}'", s)))
    }
}

/// Privacy-preserving service announcement record advertised over mDNS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryAnnouncement {
    /// Wire protocol version (always 1).
    pub version: u16,
    /// 32-character hexadecimal string of the 16-byte salted BLAKE3 host hash.
    pub host_id_hex: String,
    /// Direct TCP listener port.
    pub port: u16,
    /// Node role (Primary Hub or Storage Node).
    pub role: NodeRole,
    /// Monotonic sequence / epoch number.
    pub seq: u32,
    /// IP addresses advertised by this host.
    pub addresses: Vec<IpAddr>,
}

impl DiscoveryAnnouncement {
    /// Constructs a new validated announcement.
    pub fn new(
        host_id_hex: String,
        port: u16,
        role: NodeRole,
        seq: u32,
        addresses: Vec<IpAddr>,
    ) -> Result<Self> {
        if host_id_hex.len() != 32 || hex_decode(&host_id_hex).is_none() {
            return Err(NetworkError::Discovery(
                "Host ID must be a 32-character hexadecimal string (16 bytes)".into(),
            ));
        }
        if port == 0 {
            return Err(NetworkError::Discovery(
                "Listening port must be non-zero".into(),
            ));
        }

        Ok(Self {
            version: DISCOVERY_PROTOCOL_VERSION,
            host_id_hex,
            port,
            role,
            seq,
            addresses,
        })
    }

    /// Converts metadata into DNS-SD TXT record string attributes (`key=value`).
    pub fn to_txt_strings(&self) -> Vec<String> {
        vec![
            format!("v={}", self.version),
            format!("hid={}", self.host_id_hex),
            format!("port={}", self.port),
            format!("role={}", self.role.as_str()),
            format!("seq={}", self.seq),
        ]
    }

    /// Parses an announcement from raw TXT record strings.
    pub fn from_txt_strings(
        txt_entries: &[String],
        fallback_port: u16,
        addresses: Vec<IpAddr>,
    ) -> Result<Self> {
        let mut version = None;
        let mut host_id_hex = None;
        let mut port = None;
        let mut role = None;
        let mut seq = None;

        for entry in txt_entries {
            if let Some((k, v)) = entry.split_once('=') {
                match k.trim() {
                    "v" => version = v.trim().parse::<u16>().ok(),
                    "hid" => host_id_hex = Some(v.trim().to_lowercase()),
                    "port" => port = v.trim().parse::<u16>().ok(),
                    "role" => role = NodeRole::parse_role(v.trim()),
                    "seq" => seq = v.trim().parse::<u32>().ok(),
                    _ => {} // Ignore unknown keys for forward compatibility
                }
            }
        }

        let version = version.unwrap_or(DISCOVERY_PROTOCOL_VERSION);
        if version > DISCOVERY_PROTOCOL_VERSION {
            return Err(NetworkError::UnsupportedVersion(version));
        }

        let host_id_hex = host_id_hex
            .ok_or_else(|| NetworkError::Discovery("Missing 'hid' field in TXT record".into()))?;
        if host_id_hex.len() != 32 || hex_decode(&host_id_hex).is_none() {
            return Err(NetworkError::Discovery(
                "Invalid 'hid' format in TXT record: expected 32 hex chars".into(),
            ));
        }

        let port = port.unwrap_or(fallback_port);
        if port == 0 {
            return Err(NetworkError::Discovery(
                "Discovery announcement has zero or missing port".into(),
            ));
        }

        let role = role.unwrap_or(NodeRole::StorageNode);
        let seq = seq.unwrap_or(0);

        Ok(Self {
            version,
            host_id_hex,
            port,
            role,
            seq,
            addresses,
        })
    }
}

/// An enrolled peer device registered locally for presence correlation.
#[derive(Debug, Clone)]
pub struct EnrolledCandidate {
    /// Human-friendly local label or device visual fingerprint.
    pub device_id: String,
    /// 32-byte Ed25519/X25519 public key of the enrolled device.
    pub device_public_key: Vec<u8>,
    /// Cryptographic salt shared during pairing.
    pub installation_salt: Vec<u8>,
    /// Expected node role.
    pub expected_role: NodeRole,
}

/// A discovered peer node that was cryptographically correlated against enrolled candidates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredNode {
    /// Identified enrolled device ID.
    pub device_id: String,
    /// 32-char hex salted host ID.
    pub host_id_hex: String,
    /// Node role.
    pub role: NodeRole,
    /// TCP service port.
    pub port: u16,
    /// Verified IP addresses.
    pub addresses: Vec<IpAddr>,
    /// Sequence counter.
    pub seq: u32,
    /// Monotonic timestamp when node was last heard from.
    pub last_seen: Instant,
}

/// Local discovery browser that listens for mDNS announcements and correlates against enrolled peers.
#[derive(Debug, Default)]
pub struct DiscoveryBrowser {
    enrolled_candidates: Vec<EnrolledCandidate>,
    discovered_nodes: HashMap<String, DiscoveredNode>,
}

impl DiscoveryBrowser {
    /// Creates a new discovery browser.
    pub fn new() -> Self {
        Self {
            enrolled_candidates: Vec::new(),
            discovered_nodes: HashMap::new(),
        }
    }

    /// Registers an enrolled device candidate for discovery matching.
    pub fn add_candidate(&mut self, candidate: EnrolledCandidate) {
        self.enrolled_candidates.push(candidate);
    }

    /// Evaluates an inbound discovery announcement against enrolled candidates.
    ///
    /// If the announcement matches an enrolled candidate's salted hash:
    /// - Stores/updates the node in discovered cache.
    /// - Returns `Some(DiscoveredNode)`.
    ///
    /// If the announcement belongs to an unknown or untrusted device:
    /// - Silently discards it and returns `None` (zero PII disclosure).
    pub fn process_announcement(
        &mut self,
        announcement: &DiscoveryAnnouncement,
    ) -> Option<DiscoveredNode> {
        let matching_candidate = self.enrolled_candidates.iter().find(|cand| {
            matches_salted_host_id(
                &cand.installation_salt,
                &cand.device_public_key,
                &announcement.host_id_hex,
            )
        })?;

        let discovered = DiscoveredNode {
            device_id: matching_candidate.device_id.clone(),
            host_id_hex: announcement.host_id_hex.clone(),
            role: announcement.role,
            port: announcement.port,
            addresses: announcement.addresses.clone(),
            seq: announcement.seq,
            last_seen: Instant::now(),
        };

        self.discovered_nodes
            .insert(discovered.device_id.clone(), discovered.clone());

        Some(discovered)
    }

    /// Returns all currently active discovered nodes not older than `max_age`.
    pub fn active_nodes(&self, max_age: Duration) -> Vec<DiscoveredNode> {
        self.discovered_nodes
            .values()
            .filter(|node| node.last_seen.elapsed() <= max_age)
            .cloned()
            .collect()
    }

    /// Prunes stale nodes from the discovery cache.
    pub fn prune_stale(&mut self, max_age: Duration) {
        self.discovered_nodes
            .retain(|_, node| node.last_seen.elapsed() <= max_age);
    }

    /// Count of currently cached discovered nodes.
    pub fn discovered_count(&self) -> usize {
        self.discovered_nodes.len()
    }
}

/// Local discovery responder that broadcasts presence and answers discovery queries.
#[derive(Debug)]
pub struct DiscoveryResponder {
    announcement: DiscoveryAnnouncement,
}

impl DiscoveryResponder {
    /// Creates a new discovery responder.
    pub fn new(announcement: DiscoveryAnnouncement) -> Self {
        Self { announcement }
    }

    /// Reference to the underlying announcement.
    pub fn announcement(&self) -> &DiscoveryAnnouncement {
        &self.announcement
    }

    /// Creates an authoritative mDNS response packet ready for UDP multicast transmission.
    pub fn create_response_packet(&self) -> Vec<u8> {
        build_dns_response_packet(&self.announcement)
    }

    /// Handles an incoming DNS packet. If it queries `_umh._tcp.local`, returns an answer packet.
    pub fn handle_query_packet(&self, raw_query: &[u8]) -> Option<Vec<u8>> {
        let packet = parse_dns_packet(raw_query).ok()?;
        let is_query_for_us = packet.questions.iter().any(|q| {
            q.name.eq_ignore_ascii_case(SERVICE_NAME)
                || q.name.eq_ignore_ascii_case(&format!(
                    "{}.{}",
                    self.announcement.host_id_hex, SERVICE_NAME
                ))
        });

        if is_query_for_us {
            Some(self.create_response_packet())
        } else {
            None
        }
    }
}

// =============================================================================
// Pure-Rust DNS / mDNS Wire Protocol Serialization & Deserialization
// =============================================================================

const DNS_TYPE_A: u16 = 1;
const DNS_TYPE_PTR: u16 = 12;
const DNS_TYPE_TXT: u16 = 16;
const DNS_TYPE_AAAA: u16 = 28;
const DNS_TYPE_SRV: u16 = 33;
const DNS_CLASS_IN: u16 = 1;

/// Parsed DNS Question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsQuestion {
    /// QNAME (e.g. `_umh._tcp.local`).
    pub name: String,
    /// QTYPE.
    pub qtype: u16,
    /// QCLASS.
    pub qclass: u16,
}

/// Parsed DNS Resource Record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsRecord {
    /// Record domain name.
    pub name: String,
    /// Record type (PTR, SRV, TXT, A, AAAA).
    pub rtype: u16,
    /// Record class (IN).
    pub rclass: u16,
    /// Time-to-live in seconds.
    pub ttl: u32,
    /// Raw record payload.
    pub rdata: Vec<u8>,
}

/// Parsed DNS Packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsPacket {
    /// 16-bit transaction ID (0 for mDNS).
    pub id: u16,
    /// 16-bit flags.
    pub flags: u16,
    /// Questions list.
    pub questions: Vec<DnsQuestion>,
    /// Answer resource records.
    pub answers: Vec<DnsRecord>,
    /// Additional resource records.
    pub additionals: Vec<DnsRecord>,
}

/// Constructs a standard mDNS query packet for `_umh._tcp.local.`.
pub fn build_dns_query_packet(service_name: &str) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64);

    // Header: ID=0, Flags=0x0000 (Query), QDCOUNT=1, ANCOUNT=0, NSCOUNT=0, ARCOUNT=0
    buf.extend_from_slice(&0u16.to_be_bytes()); // ID
    buf.extend_from_slice(&0u16.to_be_bytes()); // Flags
    buf.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT
    buf.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT
    buf.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT
    buf.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT

    // Question
    encode_domain_name(&mut buf, service_name);
    buf.extend_from_slice(&DNS_TYPE_PTR.to_be_bytes()); // QTYPE = PTR
    buf.extend_from_slice(&DNS_CLASS_IN.to_be_bytes()); // QCLASS = IN

    buf
}

/// Constructs an authoritative mDNS response packet containing PTR, SRV, TXT, A, and AAAA records.
pub fn build_dns_response_packet(announcement: &DiscoveryAnnouncement) -> Vec<u8> {
    let mut buf = Vec::with_capacity(512);

    let instance_name = format!("{}.{}", announcement.host_id_hex, SERVICE_NAME);
    let target_host = format!("{}.local", announcement.host_id_hex);

    let mut ipv4_addrs = Vec::new();
    let mut ipv6_addrs = Vec::new();
    for addr in &announcement.addresses {
        match addr {
            IpAddr::V4(v4) => ipv4_addrs.push(*v4),
            IpAddr::V6(v6) => ipv6_addrs.push(*v6),
        }
    }

    let ancount = 3u16; // PTR, SRV, TXT
    let arcount = (ipv4_addrs.len() + ipv6_addrs.len()) as u16;

    // Header: ID=0, Flags=0x8400 (Response, Authoritative), QDCOUNT=0
    buf.extend_from_slice(&0u16.to_be_bytes());
    buf.extend_from_slice(&0x8400u16.to_be_bytes());
    buf.extend_from_slice(&0u16.to_be_bytes()); // QDCOUNT
    buf.extend_from_slice(&ancount.to_be_bytes()); // ANCOUNT
    buf.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT
    buf.extend_from_slice(&arcount.to_be_bytes()); // ARCOUNT

    let ttl = 120u32;

    // 1. PTR record: _umh._tcp.local -> <instance_name>
    encode_domain_name(&mut buf, SERVICE_NAME);
    buf.extend_from_slice(&DNS_TYPE_PTR.to_be_bytes());
    buf.extend_from_slice(&DNS_CLASS_IN.to_be_bytes());
    buf.extend_from_slice(&ttl.to_be_bytes());
    let mut ptr_rdata = Vec::new();
    encode_domain_name(&mut ptr_rdata, &instance_name);
    buf.extend_from_slice(&(ptr_rdata.len() as u16).to_be_bytes());
    buf.extend_from_slice(&ptr_rdata);

    // 2. SRV record: <instance_name> -> port, target
    encode_domain_name(&mut buf, &instance_name);
    buf.extend_from_slice(&DNS_TYPE_SRV.to_be_bytes());
    buf.extend_from_slice(&(DNS_CLASS_IN | 0x8000).to_be_bytes()); // Cache-flush bit
    buf.extend_from_slice(&ttl.to_be_bytes());
    let mut srv_rdata = Vec::new();
    srv_rdata.extend_from_slice(&0u16.to_be_bytes()); // Priority
    srv_rdata.extend_from_slice(&0u16.to_be_bytes()); // Weight
    srv_rdata.extend_from_slice(&announcement.port.to_be_bytes()); // Port
    encode_domain_name(&mut srv_rdata, &target_host);
    buf.extend_from_slice(&(srv_rdata.len() as u16).to_be_bytes());
    buf.extend_from_slice(&srv_rdata);

    // 3. TXT record: <instance_name> -> key=value pairs
    encode_domain_name(&mut buf, &instance_name);
    buf.extend_from_slice(&DNS_TYPE_TXT.to_be_bytes());
    buf.extend_from_slice(&(DNS_CLASS_IN | 0x8000).to_be_bytes());
    buf.extend_from_slice(&ttl.to_be_bytes());
    let txt_strings = announcement.to_txt_strings();
    let mut txt_rdata = Vec::new();
    for s in txt_strings {
        let bytes = s.as_bytes();
        let len = bytes.len().min(255) as u8;
        txt_rdata.push(len);
        txt_rdata.extend_from_slice(&bytes[..len as usize]);
    }
    buf.extend_from_slice(&(txt_rdata.len() as u16).to_be_bytes());
    buf.extend_from_slice(&txt_rdata);

    // 4. A records in Additionals section
    for v4 in ipv4_addrs {
        encode_domain_name(&mut buf, &target_host);
        buf.extend_from_slice(&DNS_TYPE_A.to_be_bytes());
        buf.extend_from_slice(&(DNS_CLASS_IN | 0x8000).to_be_bytes());
        buf.extend_from_slice(&ttl.to_be_bytes());
        buf.extend_from_slice(&4u16.to_be_bytes());
        buf.extend_from_slice(&v4.octets());
    }

    // 5. AAAA records in Additionals section
    for v6 in ipv6_addrs {
        encode_domain_name(&mut buf, &target_host);
        buf.extend_from_slice(&DNS_TYPE_AAAA.to_be_bytes());
        buf.extend_from_slice(&(DNS_CLASS_IN | 0x8000).to_be_bytes());
        buf.extend_from_slice(&ttl.to_be_bytes());
        buf.extend_from_slice(&16u16.to_be_bytes());
        buf.extend_from_slice(&v6.octets());
    }

    buf
}

/// Parses a raw DNS packet.
pub fn parse_dns_packet(raw: &[u8]) -> Result<DnsPacket> {
    if raw.len() < 12 {
        return Err(NetworkError::Discovery(
            "DNS packet too short for 12-byte header".into(),
        ));
    }

    let id = u16::from_be_bytes([raw[0], raw[1]]);
    let flags = u16::from_be_bytes([raw[2], raw[3]]);
    let qdcount = u16::from_be_bytes([raw[4], raw[5]]) as usize;
    let ancount = u16::from_be_bytes([raw[6], raw[7]]) as usize;
    let _nscount = u16::from_be_bytes([raw[8], raw[9]]) as usize;
    let arcount = u16::from_be_bytes([raw[10], raw[11]]) as usize;

    let mut offset = 12;

    // Parse questions
    let mut questions = Vec::with_capacity(qdcount);
    for _ in 0..qdcount {
        let (name, next_offset) = decode_domain_name(raw, offset)?;
        offset = next_offset;
        if offset + 4 > raw.len() {
            return Err(NetworkError::Discovery(
                "Truncated question in DNS packet".into(),
            ));
        }
        let qtype = u16::from_be_bytes([raw[offset], raw[offset + 1]]);
        let qclass = u16::from_be_bytes([raw[offset + 2], raw[offset + 3]]) & 0x7FFF;
        offset += 4;
        questions.push(DnsQuestion {
            name,
            qtype,
            qclass,
        });
    }

    // Parse answers
    let mut answers = Vec::with_capacity(ancount);
    for _ in 0..ancount {
        let (record, next_offset) = parse_dns_record(raw, offset)?;
        offset = next_offset;
        answers.push(record);
    }

    // Parse additionals
    let mut additionals = Vec::with_capacity(arcount);
    for _ in 0..arcount {
        if offset >= raw.len() {
            break;
        }
        let (record, next_offset) = parse_dns_record(raw, offset)?;
        offset = next_offset;
        additionals.push(record);
    }

    Ok(DnsPacket {
        id,
        flags,
        questions,
        answers,
        additionals,
    })
}

/// Extracts any `DiscoveryAnnouncement` present in a parsed DNS packet.
pub fn extract_announcement_from_packet(
    packet: &DnsPacket,
) -> Result<Option<DiscoveryAnnouncement>> {
    let mut txt_entries = Vec::new();
    let mut srv_port = None;
    let mut addresses = Vec::new();

    for record in packet.answers.iter().chain(packet.additionals.iter()) {
        match record.rtype {
            DNS_TYPE_TXT => {
                let mut offset = 0;
                while offset < record.rdata.len() {
                    let len = record.rdata[offset] as usize;
                    offset += 1;
                    if offset + len <= record.rdata.len() {
                        if let Ok(s) = std::str::from_utf8(&record.rdata[offset..offset + len]) {
                            txt_entries.push(s.to_string());
                        }
                        offset += len;
                    } else {
                        break;
                    }
                }
            }
            DNS_TYPE_SRV => {
                if record.rdata.len() >= 6 {
                    srv_port = Some(u16::from_be_bytes([record.rdata[4], record.rdata[5]]));
                }
            }
            DNS_TYPE_A if record.rdata.len() == 4 => {
                addresses.push(IpAddr::V4(Ipv4Addr::new(
                    record.rdata[0],
                    record.rdata[1],
                    record.rdata[2],
                    record.rdata[3],
                )));
            }
            DNS_TYPE_AAAA if record.rdata.len() == 16 => {
                let mut octets = [0u8; 16];
                octets.copy_from_slice(&record.rdata[0..16]);
                addresses.push(IpAddr::V6(octets.into()));
            }
            _ => {}
        }
    }

    if txt_entries.is_empty() {
        return Ok(None);
    }

    let fallback_port = srv_port.unwrap_or(0);
    let announcement =
        DiscoveryAnnouncement::from_txt_strings(&txt_entries, fallback_port, addresses)?;
    Ok(Some(announcement))
}

fn parse_dns_record(raw: &[u8], offset: usize) -> Result<(DnsRecord, usize)> {
    let (name, mut cur) = decode_domain_name(raw, offset)?;
    if cur + 10 > raw.len() {
        return Err(NetworkError::Discovery(
            "Truncated DNS record header".into(),
        ));
    }

    let rtype = u16::from_be_bytes([raw[cur], raw[cur + 1]]);
    let rclass = u16::from_be_bytes([raw[cur + 2], raw[cur + 3]]) & 0x7FFF;
    let ttl = u32::from_be_bytes([raw[cur + 4], raw[cur + 5], raw[cur + 6], raw[cur + 7]]);
    let rdlength = u16::from_be_bytes([raw[cur + 8], raw[cur + 9]]) as usize;
    cur += 10;

    if cur + rdlength > raw.len() {
        return Err(NetworkError::Discovery("Truncated DNS record RDATA".into()));
    }

    let rdata = raw[cur..cur + rdlength].to_vec();
    cur += rdlength;

    Ok((
        DnsRecord {
            name,
            rtype,
            rclass,
            ttl,
            rdata,
        },
        cur,
    ))
}

fn encode_domain_name(buf: &mut Vec<u8>, domain: &str) {
    let clean = domain.trim_matches('.');
    for label in clean.split('.') {
        let bytes = label.as_bytes();
        let len = bytes.len().min(63) as u8;
        buf.push(len);
        buf.extend_from_slice(&bytes[..len as usize]);
    }
    buf.push(0); // Root label
}

fn decode_domain_name(raw: &[u8], mut offset: usize) -> Result<(String, usize)> {
    let mut labels = Vec::new();
    let mut jumped = false;
    let mut next_offset = offset;
    let mut hops = 0;

    loop {
        if hops > 16 {
            return Err(NetworkError::Discovery(
                "Excessive pointer indirection in domain name".into(),
            ));
        }
        if offset >= raw.len() {
            return Err(NetworkError::Discovery(
                "Unexpected EOF decoding domain name".into(),
            ));
        }

        let len = raw[offset];
        if len == 0 {
            if !jumped {
                next_offset = offset + 1;
            }
            break;
        }

        // Pointer compression: 0b11000000 = 0xC0
        if (len & 0xC0) == 0xC0 {
            if offset + 1 >= raw.len() {
                return Err(NetworkError::Discovery(
                    "Truncated pointer in domain name".into(),
                ));
            }
            let ptr_offset = (((len & 0x3F) as usize) << 8) | (raw[offset + 1] as usize);
            if !jumped {
                next_offset = offset + 2;
                jumped = true;
            }
            offset = ptr_offset;
            hops += 1;
            continue;
        }

        let label_len = len as usize;
        offset += 1;
        if offset + label_len > raw.len() {
            return Err(NetworkError::Discovery(
                "Label extends past packet boundary".into(),
            ));
        }

        let label = std::str::from_utf8(&raw[offset..offset + label_len])
            .map_err(|_| NetworkError::Discovery("Invalid UTF-8 in domain label".into()))?;
        labels.push(label.to_string());
        offset += label_len;
    }

    Ok((labels.join("."), next_offset))
}

// =============================================================================
// Simulated / In-Memory Discovery Bus for Deterministic Zero-Network Testing
// =============================================================================

/// An in-memory multi-node broadcast bus for deterministic discovery testing.
#[derive(Debug, Clone)]
pub struct SimulatedDiscoveryBus {
    tx: broadcast::Sender<(SocketAddr, Vec<u8>)>,
}

impl Default for SimulatedDiscoveryBus {
    fn default() -> Self {
        Self::new(128)
    }
}

impl SimulatedDiscoveryBus {
    /// Creates a new simulated discovery bus with given queue capacity.
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity);
        Self { tx }
    }

    /// Connects a new virtual node to the bus.
    pub fn create_node(&self, addr: SocketAddr) -> SimulatedDiscoveryNode {
        SimulatedDiscoveryNode {
            addr,
            tx: self.tx.clone(),
            rx: self.tx.subscribe(),
        }
    }
}

/// A virtual node communicating over `SimulatedDiscoveryBus`.
pub struct SimulatedDiscoveryNode {
    addr: SocketAddr,
    tx: broadcast::Sender<(SocketAddr, Vec<u8>)>,
    rx: broadcast::Receiver<(SocketAddr, Vec<u8>)>,
}

impl SimulatedDiscoveryNode {
    /// Returns the virtual socket address.
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    /// Broadcasts a packet to all peers on the simulated bus.
    pub fn broadcast(&self, packet: &[u8]) -> Result<()> {
        let _ = self.tx.send((self.addr, packet.to_vec()));
        Ok(())
    }

    /// Receives the next packet broadcast by any peer on the simulated bus.
    pub async fn recv(&mut self) -> Result<(SocketAddr, Vec<u8>)> {
        loop {
            match self.rx.recv().await {
                Ok((sender, packet)) => {
                    // Ignore self-broadcasts
                    if sender != self.addr {
                        return Ok((sender, packet));
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => {
                    return Err(NetworkError::ConnectionClosed);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_salted_host_id_deterministic_and_unique() {
        let salt_a = b"installation-salt-cluster-alpha";
        let salt_b = b"installation-salt-cluster-beta";
        let pubkey_1 = vec![0x11; 32];
        let pubkey_2 = vec![0x22; 32];

        let hid_a1 = compute_salted_host_id(salt_a, &pubkey_1);
        let hid_a2 = compute_salted_host_id(salt_a, &pubkey_2);
        let hid_b1 = compute_salted_host_id(salt_b, &pubkey_1);

        // Same inputs produce exact same hash
        assert_eq!(hid_a1, compute_salted_host_id(salt_a, &pubkey_1));

        // Different public key produces different hash
        assert_ne!(hid_a1, hid_a2);

        // Different salt produces different hash (cluster isolation)
        assert_ne!(hid_a1, hid_b1);

        // Formatted hex must be 32 characters
        let hex_str = hex_encode(&hid_a1);
        assert_eq!(hex_str.len(), 32);
        assert!(matches_salted_host_id(salt_a, &pubkey_1, &hex_str));
        assert!(!matches_salted_host_id(salt_b, &pubkey_1, &hex_str));
    }

    #[test]
    fn test_dns_query_packet_encoding_and_parsing() {
        let query_bytes = build_dns_query_packet(SERVICE_NAME);
        let parsed = parse_dns_packet(&query_bytes).expect("Query packet should parse");

        assert_eq!(parsed.questions.len(), 1);
        assert_eq!(parsed.questions[0].name, SERVICE_NAME);
        assert_eq!(parsed.questions[0].qtype, DNS_TYPE_PTR);
        assert_eq!(parsed.questions[0].qclass, DNS_CLASS_IN);
    }

    #[test]
    fn test_announcement_response_packet_roundtrip() {
        let salt = b"my-installation-salt-123456789";
        let pubkey = vec![0xAA; 32];
        let hid = compute_salted_host_id(salt, &pubkey);
        let hid_hex = hex_encode(&hid);

        let announcement = DiscoveryAnnouncement::new(
            hid_hex.clone(),
            4433,
            NodeRole::PrimaryHub,
            42,
            vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 100))],
        )
        .unwrap();

        let response_packet = build_dns_response_packet(&announcement);
        let parsed = parse_dns_packet(&response_packet).expect("Response packet should parse");

        assert_eq!(parsed.answers.len(), 3); // PTR, SRV, TXT
        assert_eq!(parsed.additionals.len(), 1); // A record

        let extracted = extract_announcement_from_packet(&parsed)
            .unwrap()
            .expect("Announcement must be extractable");

        assert_eq!(extracted.host_id_hex, hid_hex);
        assert_eq!(extracted.port, 4433);
        assert_eq!(extracted.role, NodeRole::PrimaryHub);
        assert_eq!(extracted.seq, 42);
        assert_eq!(
            extracted.addresses,
            vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 100))]
        );
    }

    #[test]
    fn test_discovery_browser_correlates_enrolled_peers_and_ignores_strangers() {
        let mut browser = DiscoveryBrowser::new();

        let salt_home = b"home-cluster-salt";
        let authorized_pubkey = vec![0x99; 32];

        // Register authorized candidate
        browser.add_candidate(EnrolledCandidate {
            device_id: "UMH-DEV-HOME-001".into(),
            device_public_key: authorized_pubkey.clone(),
            installation_salt: salt_home.to_vec(),
            expected_role: NodeRole::PrimaryHub,
        });

        // 1. Authorized announcement arrives
        let authorized_hid = hex_encode(&compute_salted_host_id(salt_home, &authorized_pubkey));
        let valid_announcement = DiscoveryAnnouncement::new(
            authorized_hid,
            4433,
            NodeRole::PrimaryHub,
            1,
            vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50))],
        )
        .unwrap();

        let discovered = browser.process_announcement(&valid_announcement);
        assert!(discovered.is_some());
        let node = discovered.unwrap();
        assert_eq!(node.device_id, "UMH-DEV-HOME-001");
        assert_eq!(node.port, 4433);
        assert_eq!(browser.discovered_count(), 1);

        // 2. Stranger announcement arrives (different public key)
        let stranger_pubkey = vec![0x66; 32];
        let stranger_hid = hex_encode(&compute_salted_host_id(salt_home, &stranger_pubkey));
        let stranger_announcement = DiscoveryAnnouncement::new(
            stranger_hid,
            8080,
            NodeRole::StorageNode,
            1,
            vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 88))],
        )
        .unwrap();

        let ignored = browser.process_announcement(&stranger_announcement);
        assert!(
            ignored.is_none(),
            "Stranger announcement must be ignored without disclosing any identity"
        );
        assert_eq!(browser.discovered_count(), 1);
    }

    #[tokio::test]
    async fn test_simulated_discovery_bus_exchange() {
        let bus = SimulatedDiscoveryBus::new(32);

        let hub_addr: SocketAddr = "192.168.1.10:5353".parse().unwrap();
        let client_addr: SocketAddr = "192.168.1.20:5353".parse().unwrap();

        let mut hub_sim = bus.create_node(hub_addr);
        let mut client_sim = bus.create_node(client_addr);

        let salt = b"test-sim-salt";
        let hub_pubkey = vec![0x33; 32];
        let hid = compute_salted_host_id(salt, &hub_pubkey);
        let hid_hex = hex_encode(&hid);

        let announcement = DiscoveryAnnouncement::new(
            hid_hex.clone(),
            4433,
            NodeRole::PrimaryHub,
            10,
            vec![hub_addr.ip()],
        )
        .unwrap();

        let responder = DiscoveryResponder::new(announcement);

        // Client broadcasts mDNS query
        let query_packet = build_dns_query_packet(SERVICE_NAME);
        client_sim.broadcast(&query_packet).unwrap();

        // Hub receives query and responds
        let (sender, recv_query) = hub_sim.recv().await.unwrap();
        assert_eq!(sender, client_addr);

        let reply = responder
            .handle_query_packet(&recv_query)
            .expect("Hub should answer query for _umh._tcp.local");
        hub_sim.broadcast(&reply).unwrap();

        // Client receives response
        let (reply_sender, recv_reply) = client_sim.recv().await.unwrap();
        assert_eq!(reply_sender, hub_addr);

        let parsed_reply = parse_dns_packet(&recv_reply).unwrap();
        let extracted = extract_announcement_from_packet(&parsed_reply)
            .unwrap()
            .unwrap();
        assert_eq!(extracted.host_id_hex, hid_hex);
        assert_eq!(extracted.port, 4433);
        assert_eq!(extracted.role, NodeRole::PrimaryHub);
    }
}
