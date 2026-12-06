//! LAN Cast & Smart TV Device Discovery Engine (`FR-NET-003`, `FR-CAST-001`).
//!
//! Pure-Rust (`#![forbid(unsafe_code)]`) implementation of multi-protocol local network discovery:
//! - **mDNS / DNS-SD (`224.0.0.251:5353`)**: Queries `_googlecast._tcp.local.`,
//!   `_androidtvremote2._tcp.local.`, `_airplay._tcp.local.`, and `_umh._tcp.local.`.
//! - **SSDP / UPnP / DLNA (`239.255.255.250:1900`)**: Sends `M-SEARCH` probes for
//!   `urn:schemas-upnp-org:device:MediaRenderer:1`, `urn:dial-multiscreen-org:service:dial:1`,
//!   and `ssdp:all`, with optional UPnP XML descriptor enrichment (`<friendlyName>`, `<modelName>`,
//!   `<manufacturer>`, `AVTransport` `<controlURL>`).
//! - **Manual Target Registry**: Allows registering LAN Smart TVs / Chromecast / DLNA / UMH TV
//!   receivers directly by IP/hostname when multicast is segmented across VLANs.

#![forbid(unsafe_code)]

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    sync::RwLock,
    time::{timeout, Duration},
};
use tracing::{debug, info};

use crate::{
    discovery::{build_dns_query_packet, parse_dns_packet, MDNS_MULTICAST_IPV4, MDNS_PORT},
    error::{NetworkError, Result},
};

/// Standard SSDP multicast IPv4 address (`239.255.255.250`).
pub const SSDP_MULTICAST_IPV4: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);

/// Standard SSDP UDP port (`1900`).
pub const SSDP_PORT: u16 = 1900;

/// Chromecast mDNS service type.
pub const MDNS_CHROMECAST_SERVICE: &str = "_googlecast._tcp.local.";

/// Android TV Remote v2 mDNS service type.
pub const MDNS_ANDROID_TV_SERVICE: &str = "_androidtvremote2._tcp.local.";

/// Apple AirPlay mDNS service type.
pub const MDNS_AIRPLAY_SERVICE: &str = "_airplay._tcp.local.";

/// Universal Media Hub native receiver mDNS service type.
pub const MDNS_UMH_SERVICE: &str = "_umh._tcp.local.";

/// SSDP UPnP MediaRenderer search target.
pub const SSDP_ST_MEDIA_RENDERER: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";

/// SSDP DIAL (Chromecast / Smart TV app launch) search target.
pub const SSDP_ST_DIAL: &str = "urn:dial-multiscreen-org:service:dial:1";

/// SSDP wildcard search target.
pub const SSDP_ST_ALL: &str = "ssdp:all";

/// Supported LAN Cast / Smart TV / Media Renderer protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CastProtocol {
    /// Google Chromecast (`_googlecast._tcp.local` or Cast DIAL).
    Chromecast,
    /// Android TV / Google TV (`_androidtvremote2._tcp.local` or Android Cast target).
    AndroidTv,
    /// DLNA / UPnP MediaRenderer (`urn:schemas-upnp-org:device:MediaRenderer:1`).
    Dlna,
    /// Apple AirPlay receiver (`_airplay._tcp.local`).
    AirPlay,
    /// Native Universal Media Hub TV / Desktop / Mobile receiver (`_umh._tcp.local`).
    UmhReceiver,
}

impl CastProtocol {
    /// Stable lowercase identifier for deterministic target IDs and UI icons.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Chromecast => "chromecast",
            Self::AndroidTv => "android_tv",
            Self::Dlna => "dlna",
            Self::AirPlay => "airplay",
            Self::UmhReceiver => "umh_receiver",
        }
    }

    /// Default TCP/control port used when registering manual targets without an explicit port.
    #[must_use]
    pub const fn default_port(&self) -> u16 {
        match self {
            Self::Chromecast => 8009,
            Self::AndroidTv => 6466,
            Self::Dlna => 1900,
            Self::AirPlay => 7000,
            Self::UmhReceiver => 8080,
        }
    }
}

/// A discovered or manually registered LAN Cast / Smart TV target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastTarget {
    /// Deterministic identifier (`<protocol>-<hash>` or `manual-<hash>`).
    pub id: String,
    /// Human-friendly display name (e.g., `"Living Room Google TV"`).
    pub name: String,
    /// Optional hardware model string (e.g., `"Chromecast Ultra"`, `"BRAVIA 4K"`).
    pub model: Option<String>,
    /// Optional manufacturer string (e.g., `"Google Inc."`, `"LG Electronics"`).
    pub manufacturer: Option<String>,
    /// Protocol family for target badge and future handover routing.
    pub protocol: CastProtocol,
    /// Resolved LAN IP address or hostname.
    pub host: String,
    /// Control / Cast service port.
    pub port: u16,
    /// Optional SSDP/UPnP device description URL (`LOCATION`).
    pub location_url: Option<String>,
    /// Optional DLNA `AVTransport` or DIAL control URL.
    pub control_url: Option<String>,
    /// Discovery origin (`"mdns"`, `"ssdp"`, or `"manual"`).
    pub discovery_source: String,
    /// Normalized capability tags (e.g., `["video", "audio", "4k"]`).
    pub capabilities: Vec<String>,
    /// Whether the target responded in the latest discovery sweep or was added manually.
    pub is_online: bool,
    /// Unix epoch timestamp (seconds) when the target was last seen or registered.
    pub last_seen_epoch_secs: u64,
}

/// Request payload to register or update a manual LAN TV / Cast target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterCastTargetRequest {
    /// Human-friendly target display name.
    pub name: String,
    /// LAN IP address or hostname.
    pub host: String,
    /// Optional service port (defaults per `protocol` when omitted).
    pub port: Option<u16>,
    /// Target casting protocol.
    pub protocol: CastProtocol,
    /// Optional hardware model name.
    pub model: Option<String>,
    /// Optional UPnP/DIAL description URL.
    pub location_url: Option<String>,
}

/// Response payload returned by `POST /api/v1/cast/discover`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoverCastResponse {
    /// Known Cast/TV targets after running the LAN sweep.
    pub targets: Vec<CastTarget>,
    /// Protocol probes executed during the sweep.
    pub scanned_protocols: Vec<String>,
    /// Elapsed wall-clock duration of the discovery sweep in milliseconds.
    pub scan_duration_ms: u64,
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Computes a deterministic compact identifier for a Cast target.
#[must_use]
pub fn compute_cast_target_id(protocol: CastProtocol, unique_key: &str) -> String {
    let input = format!(
        "{}:{}",
        protocol.as_str(),
        unique_key.trim().to_ascii_lowercase()
    );
    let digest = blake3::hash(input.as_bytes());
    let hex = digest.to_hex();
    format!("{}-{}", protocol.as_str(), &hex[..12])
}

/// Builds a standard SSDP `M-SEARCH` HTTP-over-UDP probe packet.
#[must_use]
pub fn build_ssdp_msearch_packet(search_target: &str, mx_secs: u8) -> Vec<u8> {
    let mx = mx_secs.clamp(1, 5);
    format!(
        "M-SEARCH * HTTP/1.1\r\n\
         HOST: {SSDP_MULTICAST_IPV4}:{SSDP_PORT}\r\n\
         MAN: \"ssdp:discover\"\r\n\
         MX: {mx}\r\n\
         ST: {search_target}\r\n\
         USER-AGENT: UniversalMediaHub/1.0 UPnP/1.1\r\n\r\n"
    )
    .into_bytes()
}

/// Parses an HTTP `LOCATION` URL into `(host, port, path)`.
#[must_use]
pub fn parse_http_url_parts(url: &str) -> Option<(String, u16, String)> {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("HTTP://"))?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    if authority.is_empty() {
        return None;
    }

    if let Some(bracket_end) = authority.strip_prefix('[').and_then(|s| s.find(']')) {
        let host = &authority[1..=bracket_end];
        let after = &authority[bracket_end + 2..];
        let port = after
            .strip_prefix(':')
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(80);
        return Some((host.to_string(), port, path.to_string()));
    }

    match authority.rsplit_once(':') {
        Some((host, port_str)) if !host.is_empty() => {
            if let Ok(port) = port_str.parse::<u16>() {
                Some((host.to_string(), port, path.to_string()))
            } else {
                Some((authority.to_string(), 80, path.to_string()))
            }
        }
        _ => Some((authority.to_string(), 80, path.to_string())),
    }
}

/// Parses an SSDP UDP response payload (`HTTP/1.1 200 OK` or `NOTIFY * HTTP/1.1`) into a `CastTarget`.
#[must_use]
pub fn parse_ssdp_response(
    raw: &str,
    source_ip: IpAddr,
    now_epoch_secs: u64,
) -> Option<CastTarget> {
    let mut lines = raw.lines();
    let first_line = lines.next()?.trim();
    if !first_line.starts_with("HTTP/1.") && !first_line.starts_with("NOTIFY") {
        return None;
    }

    let mut headers: HashMap<String, String> = HashMap::new();
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let location = headers.get("location").cloned();
    let st = headers
        .get("st")
        .or_else(|| headers.get("nt"))
        .cloned()
        .unwrap_or_default();
    let usn = headers.get("usn").cloned().unwrap_or_default();
    let server = headers.get("server").cloned().unwrap_or_default();

    if location.is_none() && st.is_empty() && usn.is_empty() {
        return None;
    }

    let st_lower = st.to_ascii_lowercase();
    let server_lower = server.to_ascii_lowercase();
    let usn_lower = usn.to_ascii_lowercase();

    // Filter out non-media infrastructure devices (routers/gateways/printers).
    if st_lower.contains("internetgatewaydevice")
        || st_lower.contains("wandevice")
        || st_lower.contains("wanconnectiondevice")
        || usn_lower.contains("internetgatewaydevice")
        || usn_lower.contains("wandevice")
    {
        return None;
    }

    let is_media_target = st_lower.contains("mediarenderer")
        || st_lower.contains("dial-multiscreen")
        || st_lower.contains("avtransport")
        || server_lower.contains("chromecast")
        || server_lower.contains("eureka")
        || server_lower.contains("android")
        || server_lower.contains("dlna");

    if !is_media_target {
        return None;
    }

    let (host, port) = location
        .as_deref()
        .and_then(parse_http_url_parts)
        .map_or_else(|| (source_ip.to_string(), SSDP_PORT), |(h, p, _)| (h, p));

    let protocol = if server_lower.contains("android") || usn_lower.contains("android") {
        CastProtocol::AndroidTv
    } else if st_lower.contains("dial-multiscreen")
        || server_lower.contains("chromecast")
        || server_lower.contains("eureka")
    {
        CastProtocol::Chromecast
    } else {
        CastProtocol::Dlna
    };

    let friendly_fallback = if server.is_empty() {
        format!("Smart TV ({host})")
    } else {
        let short_srv = server
            .split('/')
            .next()
            .unwrap_or(&server)
            .trim()
            .to_string();
        if short_srv.is_empty() {
            format!("Smart TV ({host})")
        } else {
            format!("{short_srv} ({host})")
        }
    };

    let unique_key = if !usn.is_empty() {
        usn.split("::").next().unwrap_or(&usn).to_string()
    } else {
        format!("{host}:{port}")
    };

    Some(CastTarget {
        id: compute_cast_target_id(protocol, &unique_key),
        name: friendly_fallback,
        model: None,
        manufacturer: None,
        protocol,
        host,
        port,
        location_url: location,
        control_url: None,
        discovery_source: "ssdp".to_string(),
        capabilities: vec!["video".to_string(), "audio".to_string()],
        is_online: true,
        last_seen_epoch_secs: now_epoch_secs,
    })
}

/// Extracts the trimmed inner text of an XML element case-insensitively without external crates.
#[must_use]
pub fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let lower = xml.to_ascii_lowercase();
    let open_pattern = format!("<{}", tag.to_ascii_lowercase());
    let close_pattern = format!("</{}>", tag.to_ascii_lowercase());

    let start_idx = lower.find(&open_pattern)?;
    let open_gt = lower[start_idx..].find('>')? + start_idx + 1;
    let end_idx = lower[open_gt..].find(&close_pattern)? + open_gt;

    let raw_val = xml[open_gt..end_idx].trim();
    if raw_val.is_empty() {
        None
    } else {
        Some(
            raw_val
                .replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'"),
        )
    }
}

/// Parses an SSDP UPnP / DLNA XML device description to enrich friendly name, model, manufacturer, and `AVTransport` control URL.
#[must_use]
pub fn parse_dlna_device_xml(
    xml: &str,
    location_url: &str,
    fallback_host: &str,
    fallback_port: u16,
    now_epoch_secs: u64,
) -> Option<CastTarget> {
    let friendly_name = extract_xml_tag(xml, "friendlyName")?;
    let manufacturer = extract_xml_tag(xml, "manufacturer");
    let model = extract_xml_tag(xml, "modelName");
    let udn = extract_xml_tag(xml, "UDN");

    let mut control_url = None;
    let lower_xml = xml.to_ascii_lowercase();
    if lower_xml.contains("internetgatewaydevice")
        && !lower_xml.contains("mediarenderer")
        && !lower_xml.contains("avtransport")
    {
        return None;
    }
    if let Some(avt_idx) = lower_xml.find("avtransport") {
        let slice = &xml[avt_idx..xml.len().min(avt_idx + 1024)];
        if let Some(path) = extract_xml_tag(slice, "controlURL") {
            let trimmed = path.trim();
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                control_url = Some(trimmed.to_string());
            } else {
                let rel = if trimmed.starts_with('/') {
                    trimmed.to_string()
                } else {
                    format!("/{trimmed}")
                };
                control_url = Some(format!("http://{fallback_host}:{fallback_port}{rel}"));
            }
        }
    }

    let combined = format!(
        "{friendly_name} {} {}",
        model.as_deref().unwrap_or(""),
        manufacturer.as_deref().unwrap_or("")
    )
    .to_ascii_lowercase();

    let protocol = if combined.contains("android")
        || combined.contains("google tv")
        || combined.contains("bravia")
    {
        CastProtocol::AndroidTv
    } else if combined.contains("chromecast") {
        CastProtocol::Chromecast
    } else {
        CastProtocol::Dlna
    };

    let (host, port) = parse_http_url_parts(location_url).map_or_else(
        || (fallback_host.to_string(), fallback_port),
        |(h, p, _)| (h, p),
    );

    let unique_key = udn.unwrap_or_else(|| format!("{host}:{port}"));

    Some(CastTarget {
        id: compute_cast_target_id(protocol, &unique_key),
        name: friendly_name,
        model,
        manufacturer,
        protocol,
        host,
        port,
        location_url: Some(location_url.to_string()),
        control_url,
        discovery_source: "ssdp".to_string(),
        capabilities: vec!["video".to_string(), "audio".to_string(), "dlna".to_string()],
        is_online: true,
        last_seen_epoch_secs: now_epoch_secs,
    })
}

fn parse_txt_pairs(rdata: &[u8]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut offset = 0;
    while offset < rdata.len() {
        let len = rdata[offset] as usize;
        offset += 1;
        if offset + len > rdata.len() {
            break;
        }
        if let Ok(entry) = std::str::from_utf8(&rdata[offset..offset + len]) {
            if let Some((k, v)) = entry.split_once('=') {
                map.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        }
        offset += len;
    }
    map
}

/// Parses an mDNS response packet for Chromecast, Android TV, AirPlay, or UMH Receiver advertisements.
#[must_use]
pub fn parse_mdns_cast_response(
    raw: &[u8],
    source_ip: IpAddr,
    now_epoch_secs: u64,
) -> Option<CastTarget> {
    let packet = parse_dns_packet(raw).ok()?;
    let mut matched_protocol: Option<CastProtocol> = None;
    let mut instance_label: Option<String> = None;
    let mut srv_port: Option<u16> = None;
    let mut txt_map: HashMap<String, String> = HashMap::new();
    let mut ipv4_addr: Option<IpAddr> = None;

    for record in packet.answers.iter().chain(packet.additionals.iter()) {
        let lower_name = record.name.to_ascii_lowercase();
        if lower_name.contains("_googlecast._tcp") {
            matched_protocol.get_or_insert(CastProtocol::Chromecast);
        } else if lower_name.contains("_androidtvremote2._tcp") {
            matched_protocol = Some(CastProtocol::AndroidTv);
        } else if lower_name.contains("_airplay._tcp") {
            matched_protocol.get_or_insert(CastProtocol::AirPlay);
        } else if lower_name.contains("_umh._tcp") {
            matched_protocol.get_or_insert(CastProtocol::UmhReceiver);
        }

        match record.rtype {
            16 => {
                // TXT
                txt_map.extend(parse_txt_pairs(&record.rdata));
                if instance_label.is_none() {
                    if let Some(first) = record.name.split('.').next() {
                        if !first.starts_with('_') && !first.is_empty() {
                            instance_label = Some(first.to_string());
                        }
                    }
                }
            }
            33 => {
                // SRV
                if record.rdata.len() >= 6 {
                    srv_port = Some(u16::from_be_bytes([record.rdata[4], record.rdata[5]]));
                }
                if instance_label.is_none() {
                    if let Some(first) = record.name.split('.').next() {
                        if !first.starts_with('_') && !first.is_empty() {
                            instance_label = Some(first.to_string());
                        }
                    }
                }
            }
            1 if record.rdata.len() == 4 => {
                // A record
                ipv4_addr = Some(IpAddr::V4(Ipv4Addr::new(
                    record.rdata[0],
                    record.rdata[1],
                    record.rdata[2],
                    record.rdata[3],
                )));
            }
            _ => {}
        }
    }

    let mut protocol = matched_protocol?;
    let model = txt_map.get("md").or_else(|| txt_map.get("model")).cloned();
    let friendly_name = txt_map
        .get("fn")
        .or_else(|| txt_map.get("name"))
        .cloned()
        .or(instance_label)
        .unwrap_or_else(|| format!("Cast Device ({source_ip})"));

    let model_lower = model.as_deref().unwrap_or("").to_ascii_lowercase();
    let name_lower = friendly_name.to_ascii_lowercase();
    if protocol == CastProtocol::Chromecast
        && (model_lower.contains("android")
            || model_lower.contains("google tv")
            || model_lower.contains("shield")
            || model_lower.contains("bravia")
            || name_lower.contains("android tv")
            || name_lower.contains("google tv"))
    {
        protocol = CastProtocol::AndroidTv;
    }

    let host = ipv4_addr.unwrap_or(source_ip).to_string();
    let port = srv_port.unwrap_or_else(|| protocol.default_port());
    let unique_key = txt_map
        .get("id")
        .or_else(|| txt_map.get("deviceid"))
        .or_else(|| txt_map.get("host_id"))
        .cloned()
        .unwrap_or_else(|| format!("{host}:{port}"));

    let mut capabilities = vec!["video".to_string(), "audio".to_string()];
    if model_lower.contains("4k") || model_lower.contains("ultra") || model_lower.contains("shield")
    {
        capabilities.push("4k".to_string());
    }

    Some(CastTarget {
        id: compute_cast_target_id(protocol, &unique_key),
        name: friendly_name,
        model,
        manufacturer: None,
        protocol,
        host,
        port,
        location_url: None,
        control_url: None,
        discovery_source: "mdns".to_string(),
        capabilities,
        is_online: true,
        last_seen_epoch_secs: now_epoch_secs,
    })
}

async fn fetch_upnp_description_xml(location_url: &str) -> Option<String> {
    let (host, port, path) = parse_http_url_parts(location_url)?;
    let addr = format!("{host}:{port}");
    let mut stream = timeout(Duration::from_millis(350), TcpStream::connect(&addr))
        .await
        .ok()?
        .ok()?;

    let req = format!(
        "GET {path} HTTP/1.0\r\nHost: {host}:{port}\r\nUser-Agent: UniversalMediaHub/1.0\r\nConnection: close\r\n\r\n"
    );
    timeout(Duration::from_millis(350), stream.write_all(req.as_bytes()))
        .await
        .ok()?
        .ok()?;

    let mut raw = Vec::with_capacity(8192);
    let mut chunk = [0u8; 2048];
    let read_fut = async {
        while raw.len() < 32 * 1024 {
            match stream.read(&mut chunk).await {
                Ok(0) => break,
                Ok(n) => raw.extend_from_slice(&chunk[..n]),
                Err(_) => break,
            }
        }
    };
    let _ = timeout(Duration::from_millis(450), read_fut).await;

    let text = String::from_utf8_lossy(&raw);
    let (_, body) = text
        .split_once("\r\n\r\n")
        .or_else(|| text.split_once("\n\n"))?;
    Some(body.to_string())
}

/// Manages discovered and manually registered LAN Cast / Smart TV devices.
#[derive(Debug, Default)]
pub struct CastDiscoveryService {
    targets: RwLock<HashMap<String, CastTarget>>,
}

impl CastDiscoveryService {
    /// Creates an empty Cast discovery service instance.
    #[must_use]
    pub fn new() -> Self {
        Self {
            targets: RwLock::new(HashMap::new()),
        }
    }

    /// Returns all known Cast/TV targets sorted deterministically by online status then name.
    pub async fn list_targets(&self) -> Vec<CastTarget> {
        let guard = self.targets.read().await;
        let mut list: Vec<CastTarget> = guard.values().cloned().collect();
        list.sort_by(|a, b| {
            b.is_online.cmp(&a.is_online).then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
        });
        list
    }

    /// Retrieves a single target by ID.
    pub async fn get_target(&self, id: &str) -> Option<CastTarget> {
        self.targets.read().await.get(id).cloned()
    }

    /// Inserts or merges a target while preserving richer friendly metadata when available.
    pub async fn upsert_target(&self, incoming: CastTarget) -> CastTarget {
        let mut guard = self.targets.write().await;
        let merged = if let Some(existing) = guard.get(&incoming.id) {
            CastTarget {
                id: incoming.id.clone(),
                name: if incoming.name.starts_with("Smart TV (")
                    && !existing.name.starts_with("Smart TV (")
                {
                    existing.name.clone()
                } else {
                    incoming.name.clone()
                },
                model: incoming.model.or_else(|| existing.model.clone()),
                manufacturer: incoming
                    .manufacturer
                    .or_else(|| existing.manufacturer.clone()),
                protocol: incoming.protocol,
                host: incoming.host,
                port: incoming.port,
                location_url: incoming
                    .location_url
                    .or_else(|| existing.location_url.clone()),
                control_url: incoming
                    .control_url
                    .or_else(|| existing.control_url.clone()),
                discovery_source: if existing.discovery_source == "manual" {
                    "manual".to_string()
                } else {
                    incoming.discovery_source
                },
                capabilities: if incoming.capabilities.is_empty() {
                    existing.capabilities.clone()
                } else {
                    incoming.capabilities
                },
                is_online: incoming.is_online,
                last_seen_epoch_secs: incoming.last_seen_epoch_secs,
            }
        } else {
            incoming
        };
        guard.insert(merged.id.clone(), merged.clone());
        merged
    }

    /// Registers or updates a manual LAN Cast / Smart TV / DLNA target.
    pub async fn register_manual_target(
        &self,
        req: RegisterCastTargetRequest,
    ) -> Result<CastTarget> {
        let name = req.name.trim().to_string();
        let host = req.host.trim().to_string();

        if name.is_empty() {
            return Err(NetworkError::Discovery(
                "Cast target name must not be empty".into(),
            ));
        }
        if host.is_empty() || host.contains(char::is_whitespace) {
            return Err(NetworkError::Discovery(
                "Cast target host must be a valid IP address or hostname".into(),
            ));
        }

        let port = req.port.unwrap_or_else(|| req.protocol.default_port());
        if port == 0 {
            return Err(NetworkError::Discovery(
                "Cast target port must be between 1 and 65535".into(),
            ));
        }

        let unique_key = format!("manual:{host}:{port}");
        let target = CastTarget {
            id: compute_cast_target_id(req.protocol, &unique_key),
            name,
            model: req
                .model
                .map(|m| m.trim().to_string())
                .filter(|m| !m.is_empty()),
            manufacturer: None,
            protocol: req.protocol,
            host,
            port,
            location_url: req
                .location_url
                .map(|u| u.trim().to_string())
                .filter(|u| !u.is_empty()),
            control_url: None,
            discovery_source: "manual".to_string(),
            capabilities: vec!["video".to_string(), "audio".to_string()],
            is_online: true,
            last_seen_epoch_secs: now_epoch_secs(),
        };

        Ok(self.upsert_target(target).await)
    }

    /// Removes a Cast target by ID, returning `true` if one existed.
    pub async fn remove_target(&self, id: &str) -> bool {
        self.targets.write().await.remove(id).is_some()
    }

    /// Runs a bounded concurrent SSDP (`239.255.255.250:1900`) and mDNS (`224.0.0.251:5353`) LAN discovery sweep.
    ///
    /// Gracefully returns previously registered targets even when host multicast sockets are
    /// restricted by OS firewall or sandbox policy.
    pub async fn discover_lan(&self, timeout_ms: u64) -> DiscoverCastResponse {
        let started = Instant::now();
        let sweep_ms = timeout_ms.clamp(150, 2500);
        let deadline = Duration::from_millis(sweep_ms);

        let (ssdp_results, mdns_results) =
            tokio::join!(Self::probe_ssdp(deadline), Self::probe_mdns(deadline),);

        let now = now_epoch_secs();
        let mut seen_ids: Vec<String> = Vec::new();

        for mut target in ssdp_results {
            let mut is_gateway_device = false;
            if let Some(ref location_url) = target.location_url {
                if let Some(xml) = fetch_upnp_description_xml(location_url).await {
                    if let Some(enriched) =
                        parse_dlna_device_xml(&xml, location_url, &target.host, target.port, now)
                    {
                        target = enriched;
                    } else if xml.to_ascii_lowercase().contains("internetgatewaydevice") {
                        is_gateway_device = true;
                    }
                }
            }
            if !is_gateway_device {
                let saved = self.upsert_target(target).await;
                seen_ids.push(saved.id);
            }
        }

        for target in mdns_results {
            let saved = self.upsert_target(target).await;
            seen_ids.push(saved.id);
        }

        let elapsed = started.elapsed().as_millis() as u64;
        let targets = self.list_targets().await;
        info!(
            discovered_this_sweep = seen_ids.len(),
            total_targets = targets.len(),
            duration_ms = elapsed,
            "Completed LAN SSDP + mDNS Cast discovery sweep"
        );

        DiscoverCastResponse {
            targets,
            scanned_protocols: vec![
                "ssdp_mediarenderer".to_string(),
                "ssdp_dial".to_string(),
                "mdns_chromecast".to_string(),
                "mdns_android_tv".to_string(),
                "mdns_airplay".to_string(),
                "mdns_umh".to_string(),
            ],
            scan_duration_ms: elapsed,
        }
    }

    async fn probe_ssdp(window: Duration) -> Vec<CastTarget> {
        let Ok(socket) = UdpSocket::bind("0.0.0.0:0").await else {
            return Vec::new();
        };
        let _ = socket.set_broadcast(true);
        let dest = SocketAddr::new(IpAddr::V4(SSDP_MULTICAST_IPV4), SSDP_PORT);

        for st in [
            SSDP_ST_MEDIA_RENDERER,
            SSDP_ST_DIAL,
            "urn:schemas-upnp-org:service:AVTransport:1",
        ] {
            let pkt = build_ssdp_msearch_packet(st, 1);
            if let Err(err) = socket.send_to(&pkt, dest).await {
                debug!(%err, search_target = st, "SSDP M-SEARCH send skipped");
            }
        }

        let mut results = Vec::new();
        let mut buf = [0u8; 4096];
        let now = now_epoch_secs();
        let _ = timeout(window, async {
            while let Ok((len, src)) = socket.recv_from(&mut buf).await {
                if let Ok(text) = std::str::from_utf8(&buf[..len]) {
                    if let Some(target) = parse_ssdp_response(text, src.ip(), now) {
                        results.push(target);
                    }
                }
            }
        })
        .await;

        results
    }

    async fn probe_mdns(window: Duration) -> Vec<CastTarget> {
        let Ok(socket) = UdpSocket::bind("0.0.0.0:0").await else {
            return Vec::new();
        };
        let dest = SocketAddr::new(IpAddr::V4(MDNS_MULTICAST_IPV4), MDNS_PORT);

        for svc in [
            MDNS_CHROMECAST_SERVICE,
            MDNS_ANDROID_TV_SERVICE,
            MDNS_AIRPLAY_SERVICE,
            MDNS_UMH_SERVICE,
        ] {
            let pkt = build_dns_query_packet(svc);
            if let Err(err) = socket.send_to(&pkt, dest).await {
                debug!(%err, service = svc, "mDNS Cast query send skipped");
            }
        }

        let mut results = Vec::new();
        let mut buf = [0u8; 4096];
        let now = now_epoch_secs();
        let _ = timeout(window, async {
            while let Ok((len, src)) = socket.recv_from(&mut buf).await {
                if let Some(target) = parse_mdns_cast_response(&buf[..len], src.ip(), now) {
                    results.push(target);
                }
            }
        })
        .await;

        results
    }
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Formats seconds into UPnP `HH:MM:SS` duration syntax for DLNA `AVTransport` `Seek`.
#[must_use]
pub fn format_dlna_duration_hms(position_secs: f64) -> String {
    let total = position_secs.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

/// Builds a DLNA UPnP `AVTransport:1` `SetAVTransportURI` SOAP XML envelope.
#[must_use]
pub fn build_dlna_soap_set_av_transport_uri(stream_url: &str, title: &str) -> String {
    let safe_uri = xml_escape(stream_url);
    let safe_title = xml_escape(title);
    let didl = xml_escape(&format!(
        "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
         xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\">\
         <item id=\"0\" parentID=\"-1\" restricted=\"1\">\
         <dc:title>{safe_title}</dc:title>\
         <upnp:class>object.item.videoItem</upnp:class>\
         <res protocolInfo=\"http-get:*:video/mp4:*\">{safe_uri}</res>\
         </item></DIDL-Lite>"
    ));
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
         <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
         <s:Body><u:SetAVTransportURI xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\">\
         <InstanceID>0</InstanceID>\
         <CurrentURI>{safe_uri}</CurrentURI>\
         <CurrentURIMetaData>{didl}</CurrentURIMetaData>\
         </u:SetAVTransportURI></s:Body></s:Envelope>"
    )
}

/// Builds a DLNA UPnP `AVTransport:1` transport control SOAP envelope (`Play`, `Pause`, `Stop`, `Seek`).
#[must_use]
pub fn build_dlna_soap_action(action: &str, seek_target_hms: Option<&str>) -> String {
    let inner = match action {
        "Play" => "<u:Play xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\"><InstanceID>0</InstanceID><Speed>1</Speed></u:Play>".to_string(),
        "Pause" => "<u:Pause xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\"><InstanceID>0</InstanceID></u:Pause>".to_string(),
        "Stop" => "<u:Stop xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\"><InstanceID>0</InstanceID></u:Stop>".to_string(),
        "Seek" => {
            let target = xml_escape(seek_target_hms.unwrap_or("00:00:00"));
            format!(
                "<u:Seek xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\">\
                 <InstanceID>0</InstanceID><Unit>REL_TIME</Unit><Target>{target}</Target></u:Seek>"
            )
        }
        other => {
            let safe = xml_escape(other);
            format!("<u:{safe} xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\"><InstanceID>0</InstanceID></u:{safe}>")
        }
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
         <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
         s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
         <s:Body>{inner}</s:Body></s:Envelope>"
    )
}

/// Dispatches an HTTP SOAP `AVTransport:1` control command over TCP with bounded latency.
pub async fn dispatch_dlna_soap_command(
    control_url: &str,
    soap_action: &str,
    soap_body: &str,
) -> bool {
    let Some((host, port, path)) = parse_http_url_parts(control_url) else {
        return false;
    };
    let addr = format!("{host}:{port}");
    let Ok(Ok(mut stream)) = timeout(Duration::from_millis(500), TcpStream::connect(&addr)).await
    else {
        return false;
    };

    let req = format!(
        "POST {path} HTTP/1.1\r\n\
         Host: {host}:{port}\r\n\
         Content-Type: text/xml; charset=\"utf-8\"\r\n\
         SOAPACTION: \"urn:schemas-upnp-org:service:AVTransport:1#{soap_action}\"\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n\
         {soap_body}",
        soap_body.len()
    );
    if timeout(Duration::from_millis(500), stream.write_all(req.as_bytes()))
        .await
        .is_err()
    {
        return false;
    }

    let mut resp_buf = [0u8; 512];
    match timeout(Duration::from_millis(500), stream.read(&mut resp_buf)).await {
        Ok(Ok(n)) if n > 0 => {
            let head = String::from_utf8_lossy(&resp_buf[..n]);
            head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_test_name(out: &mut Vec<u8>, name: &str) {
        for label in name.trim_end_matches('.').split('.') {
            if label.is_empty() {
                continue;
            }
            out.push(label.len() as u8);
            out.extend_from_slice(label.as_bytes());
        }
        out.push(0);
    }

    fn build_mock_chromecast_mdns(
        instance: &str,
        service: &str,
        model: &str,
        friendly: &str,
        ip: Ipv4Addr,
        port: u16,
    ) -> Vec<u8> {
        let mut buf = Vec::new();
        // Header: ID=0, Flags=0x8400 (Response), QD=0, AN=3, NS=0, AR=1
        buf.extend_from_slice(&0u16.to_be_bytes());
        buf.extend_from_slice(&0x8400u16.to_be_bytes());
        buf.extend_from_slice(&0u16.to_be_bytes());
        buf.extend_from_slice(&3u16.to_be_bytes());
        buf.extend_from_slice(&0u16.to_be_bytes());
        buf.extend_from_slice(&1u16.to_be_bytes());

        let fq_instance = format!("{instance}.{service}");
        let target_host = format!("{instance}.local.");

        // 1. PTR
        encode_test_name(&mut buf, service);
        buf.extend_from_slice(&12u16.to_be_bytes());
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(&120u32.to_be_bytes());
        let mut ptr_rdata = Vec::new();
        encode_test_name(&mut ptr_rdata, &fq_instance);
        buf.extend_from_slice(&(ptr_rdata.len() as u16).to_be_bytes());
        buf.extend_from_slice(&ptr_rdata);

        // 2. SRV
        encode_test_name(&mut buf, &fq_instance);
        buf.extend_from_slice(&33u16.to_be_bytes());
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(&120u32.to_be_bytes());
        let mut srv_rdata = Vec::new();
        srv_rdata.extend_from_slice(&0u16.to_be_bytes());
        srv_rdata.extend_from_slice(&0u16.to_be_bytes());
        srv_rdata.extend_from_slice(&port.to_be_bytes());
        encode_test_name(&mut srv_rdata, &target_host);
        buf.extend_from_slice(&(srv_rdata.len() as u16).to_be_bytes());
        buf.extend_from_slice(&srv_rdata);

        // 3. TXT
        encode_test_name(&mut buf, &fq_instance);
        buf.extend_from_slice(&16u16.to_be_bytes());
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(&120u32.to_be_bytes());
        let txt_items = [
            "id=cc-living-room-01".to_string(),
            format!("md={model}"),
            format!("fn={friendly}"),
        ];
        let mut txt_rdata = Vec::new();
        for item in &txt_items {
            txt_rdata.push(item.len() as u8);
            txt_rdata.extend_from_slice(item.as_bytes());
        }
        buf.extend_from_slice(&(txt_rdata.len() as u16).to_be_bytes());
        buf.extend_from_slice(&txt_rdata);

        // 4. A record
        encode_test_name(&mut buf, &target_host);
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(&120u32.to_be_bytes());
        buf.extend_from_slice(&4u16.to_be_bytes());
        buf.extend_from_slice(&ip.octets());

        buf
    }

    #[test]
    fn ssdp_msearch_and_response_parse_chromecast_dial() {
        let pkt = build_ssdp_msearch_packet(SSDP_ST_DIAL, 2);
        let text = String::from_utf8(pkt).unwrap();
        assert!(text.contains("M-SEARCH * HTTP/1.1"));
        assert!(text.contains("ST: urn:dial-multiscreen-org:service:dial:1"));

        let response = "HTTP/1.1 200 OK\r\n\
            CACHE-CONTROL: max-age=1800\r\n\
            LOCATION: http://192.168.1.44:8008/ssdp/device-desc.xml\r\n\
            SERVER: Linux/3.8.13+ UPnP/1.0 Portable SDK for UPnP devices/1.6.18\r\n\
            ST: urn:dial-multiscreen-org:service:dial:1\r\n\
            USN: uuid:1234abcd-5678-ef90-1234-567890abcdef::urn:dial-multiscreen-org:service:dial:1\r\n\r\n";

        let target = parse_ssdp_response(
            response,
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 44)),
            1_700_000_000,
        )
        .expect("should parse DIAL SSDP reply");

        assert_eq!(target.protocol, CastProtocol::Chromecast);
        assert_eq!(target.host, "192.168.1.44");
        assert_eq!(target.port, 8008);
        assert_eq!(target.discovery_source, "ssdp");
        assert_eq!(
            target.location_url.as_deref(),
            Some("http://192.168.1.44:8008/ssdp/device-desc.xml")
        );
    }

    #[test]
    fn dlna_xml_enrichment_extracts_friendly_name_and_avtransport_control_url() {
        let xml = r#"<?xml version="1.0"?>
        <root xmlns="urn:schemas-upnp-org:device-1-0">
          <device>
            <deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>
            <friendlyName>Living Room Sony BRAVIA &amp; TV</friendlyName>
            <manufacturer>Sony Corporation</manufacturer>
            <modelName>BRAVIA XR-65A80L Google TV</modelName>
            <UDN>uuid:sony-bravia-9911</UDN>
            <serviceList>
              <service>
                <serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType>
                <controlURL>/upnp/control/AVTransport1</controlURL>
              </service>
            </serviceList>
          </device>
        </root>"#;

        let target = parse_dlna_device_xml(
            xml,
            "http://192.168.1.55:38400/description.xml",
            "192.168.1.55",
            38400,
            1_700_000_010,
        )
        .expect("should enrich XML");

        assert_eq!(target.protocol, CastProtocol::AndroidTv);
        assert_eq!(target.name, "Living Room Sony BRAVIA & TV");
        assert_eq!(target.manufacturer.as_deref(), Some("Sony Corporation"));
        assert_eq!(target.model.as_deref(), Some("BRAVIA XR-65A80L Google TV"));
        assert_eq!(
            target.control_url.as_deref(),
            Some("http://192.168.1.55:38400/upnp/control/AVTransport1")
        );
    }

    #[test]
    fn mdns_cast_parser_extracts_chromecast_and_android_tv() {
        let raw = build_mock_chromecast_mdns(
            "Chromecast-Ultra-1234",
            "_googlecast._tcp.local.",
            "Chromecast Ultra 4K",
            "Bedroom TV",
            Ipv4Addr::new(192, 168, 1, 88),
            8009,
        );

        let target = parse_mdns_cast_response(
            &raw,
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 88)),
            1_700_000_050,
        )
        .expect("should parse Chromecast mDNS packet");

        assert_eq!(target.protocol, CastProtocol::Chromecast);
        assert_eq!(target.name, "Bedroom TV");
        assert_eq!(target.model.as_deref(), Some("Chromecast Ultra 4K"));
        assert_eq!(target.host, "192.168.1.88");
        assert_eq!(target.port, 8009);
        assert!(target.capabilities.contains(&"4k".to_string()));

        let atv_raw = build_mock_chromecast_mdns(
            "SHIELD-Android-TV",
            "_googlecast._tcp.local.",
            "SHIELD Android TV",
            "Theater Shield",
            Ipv4Addr::new(192, 168, 1, 89),
            8009,
        );
        let atv = parse_mdns_cast_response(
            &atv_raw,
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 89)),
            1_700_000_055,
        )
        .expect("should promote SHIELD model to AndroidTv");
        assert_eq!(atv.protocol, CastProtocol::AndroidTv);
        assert_eq!(atv.name, "Theater Shield");
    }

    #[tokio::test]
    async fn manual_cast_target_registration_list_and_remove() {
        let svc = CastDiscoveryService::new();
        let added = svc
            .register_manual_target(RegisterCastTargetRequest {
                name: "Living Room Shield".to_string(),
                host: "192.168.1.77".to_string(),
                port: None,
                protocol: CastProtocol::AndroidTv,
                model: Some("NVIDIA SHIELD TV Pro".to_string()),
                location_url: None,
            })
            .await
            .expect("manual registration succeeds");

        assert_eq!(added.port, 6466);
        assert_eq!(added.discovery_source, "manual");
        assert_eq!(svc.list_targets().await.len(), 1);
        assert!(svc.remove_target(&added.id).await);
        assert!(svc.list_targets().await.is_empty());
    }

    #[test]
    fn router_gateway_ssdp_and_xml_are_filtered_out() {
        let router_ssdp = "HTTP/1.1 200 OK\r\n\
            LOCATION: http://192.168.0.1:1900/rootDesc.xml\r\n\
            ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\
            USN: uuid:router-igd-1::urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n\r\n";
        assert!(parse_ssdp_response(
            router_ssdp,
            IpAddr::V4(Ipv4Addr::new(192, 168, 0, 1)),
            1_700_000_000
        )
        .is_none());

        let router_xml = r#"<root><device><deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:1</deviceType><friendlyName>Archer C6U</friendlyName></device></root>"#;
        assert!(parse_dlna_device_xml(
            router_xml,
            "http://192.168.0.1:1900/rootDesc.xml",
            "192.168.0.1",
            1900,
            1_700_000_000
        )
        .is_none());
    }

    #[test]
    fn dlna_soap_builders_format_valid_envelopes_and_timestamps() {
        assert_eq!(format_dlna_duration_hms(3665.4), "01:01:05");
        let set_uri = build_dlna_soap_set_av_transport_uri(
            "http://192.168.1.10:8080/api/v1/streaming/direct/m1/v1?token=abc&sig=1",
            "Ben 10 <S04E01>",
        );
        assert!(set_uri.contains("u:SetAVTransportURI"));
        assert!(set_uri.contains("<CurrentURI>http://192.168.1.10:8080/api/v1/streaming/direct/m1/v1?token=abc&amp;sig=1</CurrentURI>"));
        assert!(set_uri.contains("Ben 10 &amp;lt;S04E01&amp;gt;"));
        assert!(set_uri.contains("&amp;amp;sig=1"));

        let seek_env = build_dlna_soap_action("Seek", Some("00:12:34"));
        assert!(seek_env.contains("<Unit>REL_TIME</Unit><Target>00:12:34</Target>"));
    }
}
