//! Multi-Node Storage Federation routes, Ed25519 pairing, catalog sync, and stream proxy (`Subphase 5.2.1`).

#![forbid(unsafe_code)]

use std::{
    collections::HashMap,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    body::Body,
    extract::{OriginalUri, Path, Query, State},
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use subtle::ConstantTimeEq;
use tracing::{info, warn};
use umh_core::diagnostics::{ClusterLink, ClusterNodeDescriptor, ConnectionTier, NodeHealthState};
use umh_crypto::audit::{AuditEventType, AuditOutcome};
use umh_federation::{
    catalog::{FederatedCatalogSnapshot, FederatedLibraryMetadata, FederatedMediaItem},
    pairing::{FederatedPeerRecord, FederationInvitation, FederationLinkProposal},
    parse_http_byte_range,
    proxy::RemotePlaybackRequest,
    rbac::{FederatedCapabilityScope, FederatedCapabilityToken},
    AgentHeartbeatMessage, AgentHubIndexMirror, AgentIndexDiffBatch, FederationPeerStatus,
    PeerStreamCapabilityToken, DEFAULT_PEER_CAPABILITY_TTL_SECS, MAX_PEER_CAPABILITY_TTL_SECS,
};
use umh_identity::{AgentEnrollmentRequest, AgentPairingTicket};
use umh_media::models::{Movie, Photo, Series, Track};
use umh_networking::relay::{RelayAdmissionTicket, DEFAULT_MAX_TICKET_TTL_SECS};
use umh_storage::{
    PersistedFederatedNode, PersistedTrustedHub, StorageAccessMode, StorageClass,
    StorageRootStatus, StorageRootView, VfsPath,
};
use umh_streaming::session::StreamingSession;

use crate::{
    middleware::{
        auth::{AuthenticatedSession, RequireAdmin},
        error::ApiErrorResponse,
    },
    routes::{
        admin::record_admin_audit_persisted,
        federation_proxy::{
            proxy_signed_stream, send_json_rpc, verify_federated_hub_request, VerifiedFederatedHub,
        },
        files::{BrowseDirectoryResponse, FileMetadataResponse},
        streaming::{HeartbeatRequest, StartSessionRequest, StartSessionResponse},
    },
    state::AppState,
    ws::{StorageStatusPayload, WsEvent},
};

/// Descriptor of an individual root exported by a remote `StorageNode`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FederatedRootDescriptor {
    /// Original root ID on the remote `StorageNode`.
    pub root_id: String,
    /// Human-readable display name.
    pub name: String,
    /// Physical storage tier classification.
    pub storage_class: StorageClass,
    /// Root lifecycle status reported by the node.
    pub status: StorageRootStatus,
    /// Configured quota in bytes (if any).
    pub quota_bytes: Option<u64>,
    /// Used bytes reported by node.
    pub used_bytes: u64,
    /// Available bytes reported by node.
    pub available_bytes: u64,
    /// Total capacity in bytes reported by node.
    pub total_bytes: u64,
    /// Usage percentage (0..100).
    pub usage_percentage: f64,
    /// Physical volume mount key on the remote node.
    pub physical_volume_key: Option<String>,
    /// Physical disk total bytes on remote node.
    pub physical_total_bytes: u64,
    /// Physical disk used bytes on remote node.
    pub physical_used_bytes: u64,
    /// Physical disk available bytes on remote node.
    pub physical_available_bytes: u64,
    /// Creation timestamp.
    pub created_at: u64,
    /// Update timestamp.
    pub updated_at: u64,
}

/// Complete catalog & metadata payload exported by a `StorageNode` on sync.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederatedNodeCatalogPayload {
    /// Signed cryptographic snapshot consumed by `umh_federation::FederationManager`.
    pub snapshot: FederatedCatalogSnapshot,
    /// Remote node display name.
    pub node_name: String,
    /// Remote node operating role (`StorageNode` | `Hybrid` | `PrimaryHub`).
    pub node_role: String,
    /// Roots exposed by this node.
    pub roots: Vec<FederatedRootDescriptor>,
    /// Movies stored on those roots.
    pub movies: Vec<Movie>,
    /// Series stored on those roots.
    pub series: Vec<Series>,
    /// Audio tracks stored on those roots.
    pub tracks: Vec<Track>,
    /// Photos stored on those roots.
    pub photos: Vec<Photo>,
}

/// Runtime & SQLite-backed state for a paired remote node on a Primary Hub.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederatedNodeRecord {
    /// Canonical peer node device ID.
    pub node_id: String,
    /// Friendly node display name.
    pub node_name: String,
    /// Operating role (`StorageNode`, `Hybrid`, `PrimaryHub`).
    pub node_role: String,
    /// Ed25519 verifying public key in lowercase hex.
    pub public_key_hex: String,
    /// Remote HTTP base endpoint URL.
    pub endpoint_url: String,
    /// Federation trust state (`connected_read_only`, `revoked`).
    pub status: FederationPeerStatus,
    /// Live reachability indicator from most recent sync.
    pub is_online: bool,
    /// Measured RTT latency on last successful sync in milliseconds.
    pub latency_ms: Option<u64>,
    /// Establishment timestamp (Unix secs).
    pub established_at_sec: u64,
    /// Last successful contact timestamp (Unix secs).
    pub last_seen_sec: u64,
    /// Last sync diagnostic error message, if offline or degraded.
    pub last_sync_error: Option<String>,
    /// Exported roots from last sync.
    pub shared_roots: Vec<FederatedRootDescriptor>,
    /// Latest verified catalog payload (retained non-destructively when node goes offline).
    #[serde(skip)]
    pub last_catalog: Option<FederatedNodeCatalogPayload>,
}

/// Trusted Primary Hub stored on a `StorageNode`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustedHubRecord {
    /// Primary Hub canonical device ID.
    pub hub_id: String,
    /// Friendly Hub name.
    pub hub_name: String,
    /// Primary Hub Ed25519 verifying key in lowercase hex.
    pub hub_public_key_hex: String,
    /// Primary Hub endpoint URL.
    pub hub_endpoint_url: String,
    /// Current trust status (`connected_read_only`, `revoked`).
    pub status: FederationPeerStatus,
    /// Local storage roots accessible to this Hub (`["*"]` = all active roots read-only).
    pub allowed_root_ids: Vec<String>,
    /// Establishment timestamp (Unix secs).
    pub established_at_sec: u64,
    /// Last authenticated sync timestamp (Unix secs).
    pub last_sync_sec: u64,
}

/// Fast routing metadata mapping a projected `fed__...` media entity back to its owning node.
#[derive(Debug, Clone)]
pub struct FederatedMediaRoute {
    /// Owning peer node ID.
    pub node_id: String,
    /// Owning peer display name.
    pub node_name: String,
    /// Original media/photo/track/episode ID on the remote node.
    pub orig_id: String,
    /// Virtual federated root ID (`fed__...`) hosting this entity for ACL enforcement.
    pub virtual_root_id: String,
    /// Optional explicit origin file path for quick version matching.
    pub orig_file_path: String,
    /// Backing media version if applicable.
    pub orig_version_id: Option<String>,
    /// Live reachability snapshot of owning node.
    pub is_online: bool,
}

/// Active remote HLS/transcode proxy route created during `POST /streaming/sessions`.
#[derive(Debug, Clone)]
pub struct FederatedHlsRoute {
    /// Owning peer node ID.
    pub node_id: String,
    /// Original media ID on remote node.
    pub remote_media_id: String,
    /// Streaming session ID allocated by the remote node.
    pub remote_session_id: String,
    /// Direct stream URL relative path on remote node.
    pub remote_direct_path: String,
    /// Primary Hub media ID (`fed__...`).
    pub fed_media_id: String,
    /// Federated version ID.
    pub fed_version_id: String,
    /// Virtual root ID for ACL enforcement.
    pub virtual_root_id: String,
    /// Scoped read-only capability token authorizing playback on the node.
    pub capability_token_id: String,
    /// Playback stream duration reported by node.
    pub duration_secs: u32,
}

/// In-memory unified projection of all paired remote nodes' roots & media items.
#[derive(Debug, Clone, Default)]
pub struct FederatedCatalogProjection {
    /// Projected read-only `StorageRootView` entries surfaced under `/api/v1/storage/roots`.
    pub virtual_roots: Vec<StorageRootView>,
    /// Maps `virtual_root_id -> (node_id, remote_root_id)`.
    pub root_lookup: HashMap<String, (String, String)>,
    /// Tracks whether a remote node is currently reachable (`node_id -> is_online`).
    pub node_online: HashMap<String, bool>,
    /// Projected remote movies keyed per node (`node_id -> Vec<Movie>`).
    pub movies_by_node: HashMap<String, Vec<Movie>>,
    /// Projected remote series keyed per node (`node_id -> Vec<Series>`).
    pub series_by_node: HashMap<String, Vec<Series>>,
    /// Projected remote tracks keyed per node (`node_id -> Vec<Track>`).
    pub tracks_by_node: HashMap<String, Vec<Track>>,
    /// Projected remote photos keyed per node (`node_id -> Vec<Photo>`).
    pub photos_by_node: HashMap<String, Vec<Photo>>,
    /// Fast `fed_media_id -> FederatedMediaRoute` resolution map.
    pub media_routes: HashMap<String, FederatedMediaRoute>,
    /// Fast `local_session_id -> FederatedHlsRoute` resolution map.
    pub hls_routes: HashMap<String, FederatedHlsRoute>,
}

/// Public API view of an enrolled remote node returned to Web/Desktop/Mobile clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederatedNodeView {
    /// Peer node device ID.
    pub node_id: String,
    /// Peer node display name.
    pub node_name: String,
    /// Node role (`StorageNode`, `Hybrid`, `PrimaryHub`).
    pub node_role: String,
    /// Connection lifecycle status (`connected_read_only`, `revoked`).
    pub status: FederationPeerStatus,
    /// Live online/offline health flag.
    pub is_online: bool,
    /// Last measured RTT latency in milliseconds.
    pub latency_ms: Option<u64>,
    /// Endpoint URL (included for admins).
    pub endpoint_url: String,
    /// Ed25519 visual fingerprint (`UMH-NODE-...`).
    pub visual_fingerprint: String,
    /// Number of exported read-only roots.
    pub shared_roots_count: usize,
    /// Exported virtual root IDs (`fed__...`).
    pub virtual_root_ids: Vec<String>,
    /// Total synced media items count.
    pub media_items_count: usize,
    /// Establishment timestamp (Unix secs).
    pub established_at_sec: u64,
    /// Last successful contact timestamp (Unix secs).
    pub last_seen_sec: u64,
    /// Last sync diagnostic error message if offline/degraded.
    pub last_sync_error: Option<String>,
}

#[inline]
fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Computes deterministic `<= 32`-char virtual root ID compliant with `StorageRootId`.
#[must_use]
pub fn compute_virtual_root_id(node_id: &str, remote_root_id: &str) -> String {
    let prefix: String = node_id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(12)
        .collect();
    let root_hash = hex::encode(blake3::hash(remote_root_id.as_bytes()).as_bytes());
    format!("fed__{prefix}__{}", &root_hash[..12])
}

/// Computes deterministic federated media/photo/track ID.
#[must_use]
pub fn compute_fed_media_id(node_id: &str, orig_id: &str) -> String {
    let prefix: String = node_id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(16)
        .collect();
    format!("fed__{prefix}__{orig_id}")
}

/// Returns true if `root_id` identifies a remote federated storage root.
#[must_use]
pub fn is_federated_root_id(root_id: &str) -> bool {
    root_id.starts_with("fed__")
}

/// Returns true if `media_id` identifies a remote federated media entity.
#[must_use]
pub fn is_federated_media_id(media_id: &str) -> bool {
    media_id.starts_with("fed__")
}

/// Encodes a single query component safely using RFC 3986 percent-encoding.
#[must_use]
pub fn percent_encode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Builds a compact visual fingerprint from hex public key.
fn fingerprint_from_pubkey_hex(pubkey_hex: &str) -> String {
    if let Ok(bytes) = hex::decode(pubkey_hex) {
        if bytes.len() == 32 {
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&bytes);
            return umh_crypto::fingerprint::compute_visual_fingerprint(&arr);
        }
    }
    "UMH-DEV-UNKNOWN".to_string()
}

fn signing_key_from_state(state: &AppState) -> ed25519_dalek::SigningKey {
    let (sig_raw, _) = state.device_keypair.export_private_keys();
    ed25519_dalek::SigningKey::from_bytes(&sig_raw)
}

/// Extracts `virtual_root_id` from a projected `fedroot://{virtual_root_id}/...` file path.
#[must_use]
pub fn parse_fedroot_path(file_path: &str) -> Option<(&str, &str)> {
    let rest = file_path.strip_prefix("fedroot://")?;
    match rest.split_once('/') {
        Some((root_id, rel)) if !root_id.is_empty() => Some((root_id, rel)),
        None if !rest.is_empty() => Some((rest, "")),
        _ => None,
    }
}

fn map_remote_file_path(
    remote_path: &str,
    node_roots: &[FederatedRootDescriptor],
    canonical_paths: &HashMap<String, String>,
    default_virtual_root: &str,
) -> String {
    for r in node_roots {
        if let Some(canon) = canonical_paths.get(&r.root_id) {
            let norm_canon = canon.trim_end_matches(['/', '\\']);
            if remote_path.starts_with(norm_canon) {
                let vroot = compute_virtual_root_id("", &r.root_id); // overridden below
                let _ = vroot;
            }
        }
    }
    let trimmed = remote_path.trim_start_matches(['/', '\\']);
    format!("fedroot://{default_virtual_root}/{trimmed}")
}

/// Rebuilds the entire `FederatedCatalogProjection` from all currently enrolled `federated_nodes`.
pub fn rebuild_federated_projection(state: &AppState) {
    let nodes: Vec<FederatedNodeRecord> = state
        .federated_nodes
        .read()
        .map(|g| g.values().cloned().collect())
        .unwrap_or_default();

    let mut proj = FederatedCatalogProjection::default();

    for node in nodes {
        if node.status == FederationPeerStatus::Revoked {
            continue;
        }
        proj.node_online
            .insert(node.node_id.clone(), node.is_online);

        let mut default_vroot = String::new();
        for root in &node.shared_roots {
            let vroot_id = compute_virtual_root_id(&node.node_id, &root.root_id);
            if default_vroot.is_empty() {
                default_vroot.clone_from(&vroot_id);
            }
            proj.root_lookup.insert(
                vroot_id.clone(),
                (node.node_id.clone(), root.root_id.clone()),
            );

            let effective_status = if node.is_online {
                root.status
            } else {
                StorageRootStatus::Offline
            };

            proj.virtual_roots.push(StorageRootView {
                root_id: vroot_id,
                name: format!("{} · {}", node.node_name, root.name),
                host_device_id: node.node_id.clone(),
                canonical_host_path: format!("{} ({})", node.endpoint_url, root.name),
                storage_class: root.storage_class,
                // Federation peers are strictly ReadOnly per protocol invariant
                access_mode: StorageAccessMode::ReadOnly,
                status: effective_status,
                quota_bytes: root.quota_bytes,
                used_bytes: root.used_bytes,
                available_bytes: root.available_bytes,
                total_bytes: root.total_bytes,
                usage_percentage: root.usage_percentage,
                physical_volume_key: root.physical_volume_key.clone(),
                physical_total_bytes: root.physical_total_bytes,
                physical_used_bytes: root.physical_used_bytes,
                physical_available_bytes: root.physical_available_bytes,
                versioning_enabled: false,
                node_id: Some(node.node_id.clone()),
                node_name: Some(node.node_name.clone()),
                is_remote: true,
                created_at: root.created_at,
                updated_at: root.updated_at,
            });
        }

        if let Some(ref cat) = node.last_catalog {
            let mut movies = Vec::with_capacity(cat.movies.len());
            for mut m in cat.movies.clone() {
                let orig_id = m.id.clone();
                let fed_id = compute_fed_media_id(&node.node_id, &orig_id);
                let vroot = if default_vroot.is_empty() {
                    compute_virtual_root_id(&node.node_id, "remote")
                } else {
                    default_vroot.clone()
                };
                let orig_version = m.versions.first().map(|v| v.version_id.clone());
                let orig_file = m.file_id.clone();
                m.id.clone_from(&fed_id);
                m.file_id = format!("fedroot://{vroot}/movie/{orig_id}");
                if m.poster_path.is_some() {
                    m.poster_path = Some(format!("/api/v1/media/items/{fed_id}/artwork/poster"));
                }
                if m.backdrop_path.is_some() {
                    m.backdrop_path =
                        Some(format!("/api/v1/media/items/{fed_id}/artwork/backdrop"));
                }
                for v in &mut m.versions {
                    v.file_id = format!("fedroot://{vroot}/version/{}", v.version_id);
                    v.host_id = node.node_name.clone();
                }
                proj.media_routes.insert(
                    fed_id.clone(),
                    FederatedMediaRoute {
                        node_id: node.node_id.clone(),
                        node_name: node.node_name.clone(),
                        orig_id,
                        virtual_root_id: vroot,
                        orig_file_path: orig_file,
                        orig_version_id: orig_version,
                        is_online: node.is_online,
                    },
                );
                movies.push(m);
            }
            proj.movies_by_node.insert(node.node_id.clone(), movies);

            let mut series_vec = Vec::with_capacity(cat.series.len());
            for mut s in cat.series.clone() {
                let orig_sid = s.id.clone();
                let fed_sid = compute_fed_media_id(&node.node_id, &orig_sid);
                let vroot = if default_vroot.is_empty() {
                    compute_virtual_root_id(&node.node_id, "remote")
                } else {
                    default_vroot.clone()
                };
                s.id.clone_from(&fed_sid);
                if s.poster_path.is_some() {
                    s.poster_path = Some(format!("/api/v1/media/items/{fed_sid}/artwork/poster"));
                }
                if s.backdrop_path.is_some() {
                    s.backdrop_path =
                        Some(format!("/api/v1/media/items/{fed_sid}/artwork/backdrop"));
                }
                for season in &mut s.seasons {
                    season.series_id.clone_from(&fed_sid);
                    season.id = compute_fed_media_id(&node.node_id, &season.id);
                    for ep in &mut season.episodes {
                        let orig_ep_id = ep.id.clone();
                        let fed_ep_id = compute_fed_media_id(&node.node_id, &orig_ep_id);
                        let orig_ver = ep.versions.first().map(|v| v.version_id.clone());
                        let orig_ep_file = ep
                            .versions
                            .first()
                            .map(|v| v.file_id.clone())
                            .unwrap_or_default();
                        ep.id.clone_from(&fed_ep_id);
                        ep.series_id.clone_from(&fed_sid);
                        for v in &mut ep.versions {
                            v.file_id = format!("fedroot://{vroot}/version/{}", v.version_id);
                            v.host_id = node.node_name.clone();
                        }
                        proj.media_routes.insert(
                            fed_ep_id,
                            FederatedMediaRoute {
                                node_id: node.node_id.clone(),
                                node_name: node.node_name.clone(),
                                orig_id: orig_ep_id,
                                virtual_root_id: vroot.clone(),
                                orig_file_path: orig_ep_file,
                                orig_version_id: orig_ver,
                                is_online: node.is_online,
                            },
                        );
                    }
                }
                proj.media_routes.insert(
                    fed_sid,
                    FederatedMediaRoute {
                        node_id: node.node_id.clone(),
                        node_name: node.node_name.clone(),
                        orig_id: orig_sid,
                        virtual_root_id: vroot,
                        orig_file_path: String::new(),
                        orig_version_id: None,
                        is_online: node.is_online,
                    },
                );
                series_vec.push(s);
            }
            proj.series_by_node.insert(node.node_id.clone(), series_vec);

            let mut tracks = Vec::with_capacity(cat.tracks.len());
            for mut t in cat.tracks.clone() {
                let orig_id = t.id.clone();
                let fed_id = compute_fed_media_id(&node.node_id, &orig_id);
                let vroot = if default_vroot.is_empty() {
                    compute_virtual_root_id(&node.node_id, "remote")
                } else {
                    default_vroot.clone()
                };
                let orig_file = t.file_id.clone();
                t.id.clone_from(&fed_id);
                t.file_id = format!("fedroot://{vroot}/track/{orig_id}");
                proj.media_routes.insert(
                    fed_id,
                    FederatedMediaRoute {
                        node_id: node.node_id.clone(),
                        node_name: node.node_name.clone(),
                        orig_id,
                        virtual_root_id: vroot,
                        orig_file_path: orig_file,
                        orig_version_id: None,
                        is_online: node.is_online,
                    },
                );
                tracks.push(t);
            }
            proj.tracks_by_node.insert(node.node_id.clone(), tracks);

            let mut photos = Vec::with_capacity(cat.photos.len());
            for mut p in cat.photos.clone() {
                let orig_id = p.id.clone();
                let fed_id = compute_fed_media_id(&node.node_id, &orig_id);
                let vroot = if default_vroot.is_empty() {
                    compute_virtual_root_id(&node.node_id, "remote")
                } else {
                    default_vroot.clone()
                };
                let orig_file = p.file_id.clone();
                p.id.clone_from(&fed_id);
                p.file_id = format!("fedroot://{vroot}/photo/{orig_id}");
                proj.media_routes.insert(
                    fed_id,
                    FederatedMediaRoute {
                        node_id: node.node_id.clone(),
                        node_name: node.node_name.clone(),
                        orig_id,
                        virtual_root_id: vroot,
                        orig_file_path: orig_file,
                        orig_version_id: None,
                        is_online: node.is_online,
                    },
                );
                photos.push(p);
            }
            proj.photos_by_node.insert(node.node_id.clone(), photos);
        }
    }

    // Preserve active HLS session routes across catalog sync updates
    let existing_hls = state
        .federated_catalog
        .read()
        .map(|g| g.hls_routes.clone())
        .unwrap_or_default();
    proj.hls_routes = existing_hls;

    if let Ok(mut guard) = state.federated_catalog.write() {
        *guard = proj;
    }

    let _ = map_remote_file_path;
}

/// Syncs cluster node health into `DiagnosticsCoordinator` so `/admin/diagnostics/cluster/topology` & `/metrics` reflect live federation state.
fn update_diagnostics_for_node(state: &AppState, node: &FederatedNodeRecord) {
    let now_ms = now_secs().saturating_mul(1000);
    let role = match node.node_role.to_ascii_lowercase().as_str() {
        "primaryhub" | "primary" | "hub" => umh_core::diagnostics::NodeRole::PrimaryHub,
        "hybrid" | "satellitehub" => umh_core::diagnostics::NodeRole::SatelliteHub,
        _ => umh_core::diagnostics::NodeRole::StorageNode,
    };
    let health_state = if node.status == FederationPeerStatus::Revoked {
        NodeHealthState::Offline
    } else if node.is_online {
        NodeHealthState::Online
    } else {
        NodeHealthState::Offline
    };
    let storage_used_bytes: u64 = node.shared_roots.iter().map(|r| r.used_bytes).sum();
    let storage_total_bytes: u64 = node.shared_roots.iter().map(|r| r.total_bytes).sum();
    state
        .diagnostics
        .register_cluster_node(ClusterNodeDescriptor {
            node_id: node.node_id.clone(),
            display_name: node.node_name.clone(),
            role,
            public_key_hex: node.public_key_hex.clone(),
            ip_addresses: vec![node.endpoint_url.clone()],
            version: env!("CARGO_PKG_VERSION").to_string(),
            last_seen_epoch_ms: node.last_seen_sec.saturating_mul(1000),
            heartbeat_interval_ms: 30_000,
            state: health_state,
            active_transfers: 0,
            storage_used_bytes,
            storage_total_bytes,
        });
    if node.is_online && node.status == FederationPeerStatus::ConnectedReadOnly {
        state.diagnostics.record_cluster_link(ClusterLink {
            from_node_id: state.device_id(),
            to_node_id: node.node_id.clone(),
            tier: ConnectionTier::LanDirect,
            latency_ms: node.latency_ms.unwrap_or(1) as f32,
            jitter_ms: 0.5,
            packet_loss_pct: 0.0,
            bandwidth_estimate_mbps: 1000.0,
            is_encrypted: true,
        });
    }
    let _ = now_ms;
}

/// Persists a `FederatedNodeRecord` to SQLite if DB is initialized.
async fn persist_node_record(state: &AppState, node: &FederatedNodeRecord) {
    if let Some(ref db) = state.db {
        let repo = umh_storage::FederationRepository::new(db.as_ref().clone());
        let status_str = match node.status {
            FederationPeerStatus::PendingVerification => "pending_verification",
            FederationPeerStatus::ConnectedReadOnly => "connected_read_only",
            FederationPeerStatus::Revoked => "revoked",
        };
        let row = PersistedFederatedNode {
            node_id: node.node_id.clone(),
            node_name: node.node_name.clone(),
            node_role: node.node_role.clone(),
            public_key_hex: node.public_key_hex.clone(),
            endpoint_url: node.endpoint_url.clone(),
            status: status_str.to_string(),
            shared_roots_json: serde_json::to_string(&node.shared_roots)
                .unwrap_or_else(|_| "[]".to_string()),
            last_catalog_json: node
                .last_catalog
                .as_ref()
                .and_then(|c| serde_json::to_string(c).ok()),
            established_at_sec: node.established_at_sec as i64,
            last_seen_sec: node.last_seen_sec as i64,
            last_sync_error: node.last_sync_error.clone(),
            is_online: node.is_online,
        };
        if let Err(e) = repo.upsert_node(&row).await {
            warn!(node_id = %node.node_id, "Failed persisting federated node: {e}");
        }
    }
}

async fn persist_trusted_hub(state: &AppState, hub: &TrustedHubRecord) {
    if let Some(ref db) = state.db {
        let repo = umh_storage::FederationRepository::new(db.as_ref().clone());
        let status_str = match hub.status {
            FederationPeerStatus::PendingVerification => "pending_verification",
            FederationPeerStatus::ConnectedReadOnly => "connected_read_only",
            FederationPeerStatus::Revoked => "revoked",
        };
        let row = PersistedTrustedHub {
            hub_id: hub.hub_id.clone(),
            hub_name: hub.hub_name.clone(),
            hub_public_key_hex: hub.hub_public_key_hex.clone(),
            hub_endpoint_url: hub.hub_endpoint_url.clone(),
            status: status_str.to_string(),
            allowed_root_ids_json: serde_json::to_string(&hub.allowed_root_ids)
                .unwrap_or_else(|_| "[\"*\"]".to_string()),
            established_at_sec: hub.established_at_sec as i64,
            last_sync_sec: hub.last_sync_sec as i64,
        };
        if let Err(e) = repo.upsert_trusted_hub(&row).await {
            warn!(hub_id = %hub.hub_id, "Failed persisting trusted hub: {e}");
        }
    }
}

/// Synchronizes a single enrolled peer node's catalog, roots, and live online/offline status.
pub async fn sync_federated_node(
    state: &AppState,
    node_id: &str,
) -> Result<FederatedNodeRecord, ApiErrorResponse> {
    let existing = state
        .federated_nodes
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(format!("Federation lock poisoned: {e}")))?
        .get(node_id)
        .cloned()
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Federated node '{node_id}' not found"))
        })?;

    if existing.status == FederationPeerStatus::Revoked {
        return Err(ApiErrorResponse::forbidden(
            "FEDERATION_PEER_REVOKED",
            format!("Federated node '{}' is revoked", existing.node_name),
        ));
    }

    let started = Instant::now();
    let rpc_res = send_json_rpc::<(), FederatedNodeCatalogPayload>(
        &existing.endpoint_url,
        Method::GET,
        "/api/v1/federation/export/catalog",
        None,
        Some(&state.device_keypair),
        12,
    )
    .await;

    let now = now_secs();
    let updated = match rpc_res {
        Ok((_, payload)) => {
            // Cryptographically verify catalog snapshot signature via FederationManager
            if let Err(e) = state
                .federation_manager
                .ingest_catalog_snapshot(payload.snapshot.clone(), now)
            {
                let mut degraded = existing.clone();
                degraded.is_online = false;
                degraded.last_sync_error = Some(format!("Catalog signature rejected: {e}"));
                state.federation_manager.mark_peer_offline(node_id);
                if let Ok(mut guard) = state.federated_nodes.write() {
                    guard.insert(node_id.to_string(), degraded.clone());
                }
                update_diagnostics_for_node(state, &degraded);
                persist_node_record(state, &degraded).await;
                rebuild_federated_projection(state);
                return Ok(degraded);
            }

            let mut healthy = existing.clone();
            healthy.node_name = payload.node_name.clone();
            healthy.node_role = payload.node_role.clone();
            healthy.shared_roots = payload.roots.clone();
            healthy.last_catalog = Some(payload);
            healthy.is_online = true;
            healthy.latency_ms = Some(started.elapsed().as_millis() as u64);
            healthy.last_seen_sec = now;
            healthy.last_sync_error = None;
            healthy
        }
        Err(err) => {
            // Non-destructive offline transition: preserve cached roots/items while marking offline
            state.federation_manager.mark_peer_offline(node_id);
            let mut offline = existing.clone();
            offline.is_online = false;
            offline.latency_ms = None;
            offline.last_sync_error = Some(err.error.message);
            offline
        }
    };

    if let Ok(mut guard) = state.federated_nodes.write() {
        guard.insert(node_id.to_string(), updated.clone());
    }
    update_diagnostics_for_node(state, &updated);
    persist_node_record(state, &updated).await;
    rebuild_federated_projection(state);
    state.storage_analytics_cache.invalidate_all();

    state
        .ws_hub
        .publish(WsEvent::storage_status(StorageStatusPayload {
            root_id: format!(
                "fed__{}",
                updated.node_id.chars().take(12).collect::<String>()
            ),
            root_name: updated.node_name.clone(),
            status: if updated.is_online {
                "Active".to_string()
            } else {
                "Offline".to_string()
            },
            used_bytes: updated.shared_roots.iter().map(|r| r.used_bytes).sum(),
            available_bytes: updated.shared_roots.iter().map(|r| r.available_bytes).sum(),
            usage_percentage: 0.0,
        }));

    Ok(updated)
}

/// Synchronizes all active paired peer nodes on this Hub (`umh-host` background loop).
pub async fn sync_all_federated_nodes(state: &AppState) -> usize {
    let node_ids: Vec<String> = state
        .federated_nodes
        .read()
        .map(|g| {
            g.values()
                .filter(|n| n.status == FederationPeerStatus::ConnectedReadOnly)
                .map(|n| n.node_id.clone())
                .collect()
        })
        .unwrap_or_default();

    let mut online_count = 0;
    for node_id in node_ids {
        if let Ok(rec) = sync_federated_node(state, &node_id).await {
            if rec.is_online {
                online_count += 1;
            }
        }
    }
    online_count
}

/// Resolves an active, online remote node & its original root ID from a virtual `fed__...` root ID.
pub fn resolve_federated_root(
    state: &AppState,
    virtual_root_id: &str,
) -> Result<(FederatedNodeRecord, String), ApiErrorResponse> {
    let (node_id, remote_root_id) = state
        .federated_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?
        .root_lookup
        .get(virtual_root_id)
        .cloned()
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!(
                "Federated storage root '{virtual_root_id}' not found"
            ))
        })?;

    let node = state
        .federated_nodes
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(format!("Federation lock poisoned: {e}")))?
        .get(&node_id)
        .cloned()
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Federated node '{node_id}' not found"))
        })?;

    if node.status == FederationPeerStatus::Revoked {
        return Err(ApiErrorResponse::forbidden(
            "FEDERATION_PEER_REVOKED",
            format!("Federated node '{}' has been revoked", node.node_name),
        ));
    }
    if !node.is_online {
        return Err(ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "FEDERATION_NODE_OFFLINE",
            format!(
                "Federated storage node '{}' is currently offline",
                node.node_name
            ),
        ));
    }

    Ok((node, remote_root_id))
}

/// Resolves an active, online remote node and authorizes playback/access via `FederationManager`.
pub fn authorize_federated_media_access(
    state: &AppState,
    fed_media_id: &str,
    scope_kind: &str,
) -> Result<(FederatedNodeRecord, FederatedMediaRoute, String), ApiErrorResponse> {
    let route = state
        .federated_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?
        .media_routes
        .get(fed_media_id)
        .cloned()
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Federated media '{fed_media_id}' not found"))
        })?;

    let node = state
        .federated_nodes
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(format!("Federation lock poisoned: {e}")))?
        .get(&route.node_id)
        .cloned()
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Federated node '{}' not found", route.node_id))
        })?;

    if node.status == FederationPeerStatus::Revoked {
        return Err(ApiErrorResponse::forbidden(
            "FEDERATION_PEER_REVOKED",
            format!("Federated node '{}' has been revoked", node.node_name),
        ));
    }
    if !node.is_online {
        return Err(ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "FEDERATION_NODE_OFFLINE",
            format!("Federated node '{}' is offline", node.node_name),
        ));
    }

    let now = now_secs();
    let sk = signing_key_from_state(state);
    let scope = match scope_kind {
        "download" => FederatedCapabilityScope::DownloadFile(route.orig_id.clone()),
        _ => FederatedCapabilityScope::StreamMedia(route.orig_id.clone()),
    };
    let cap_token = FederatedCapabilityToken::issue(
        &sk,
        state.device_id(),
        node.node_id.clone(),
        vec![scope],
        14_400,
        now,
    )
    .map_err(|e| ApiErrorResponse::forbidden("FEDERATION_CAPABILITY_ERROR", e.to_string()))?;

    let descriptor = state
        .federation_manager
        .authorize_playback(
            &RemotePlaybackRequest {
                media_id: route.orig_id.clone(),
                capability_token: cap_token,
                supported_codecs: vec!["h264".to_string(), "hevc".to_string()],
                max_bandwidth_kbps: None,
            },
            now,
        )
        .map_err(|e| ApiErrorResponse::forbidden("FEDERATION_AUTH_DENIED", e.to_string()))?;

    Ok((node, route, descriptor.session_id))
}

fn node_to_view(node: &FederatedNodeRecord, include_endpoint: bool) -> FederatedNodeView {
    let media_items_count = node
        .last_catalog
        .as_ref()
        .map(|c| c.movies.len() + c.series.len() + c.tracks.len() + c.photos.len())
        .unwrap_or(0);
    FederatedNodeView {
        node_id: node.node_id.clone(),
        node_name: node.node_name.clone(),
        node_role: node.node_role.clone(),
        status: node.status,
        is_online: node.is_online,
        latency_ms: node.latency_ms,
        endpoint_url: if include_endpoint {
            node.endpoint_url.clone()
        } else {
            String::new()
        },
        visual_fingerprint: fingerprint_from_pubkey_hex(&node.public_key_hex),
        shared_roots_count: node.shared_roots.len(),
        virtual_root_ids: node
            .shared_roots
            .iter()
            .map(|r| compute_virtual_root_id(&node.node_id, &r.root_id))
            .collect(),
        media_items_count,
        established_at_sec: node.established_at_sec,
        last_seen_sec: node.last_seen_sec,
        last_sync_error: node.last_sync_error.clone(),
    }
}

/// `GET /api/v1/federation/identity` — public cryptographic node identity descriptor.
pub async fn get_federation_identity(State(state): State<AppState>) -> Json<serde_json::Value> {
    let node_name = state
        .federation_node_name
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|_| state.config.node_role.as_str().to_string());
    let endpoint = state
        .federation_advertise_url
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();

    Json(json!({
        "hub_id": state.device_id(),
        "node_name": node_name,
        "node_role": state.node_role().as_str(),
        "public_key_hex": hex::encode(state.device_keypair.signing_public()),
        "visual_fingerprint": state.visual_fingerprint(),
        "endpoint_url": endpoint,
    }))
}

/// `POST /api/v1/federation/pair-token` (`RequireAdmin`) — generates or retrieves active enrollment secret.
pub async fn get_or_rotate_pair_token(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    body: Option<Json<serde_json::Value>>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let rotate = body
        .as_ref()
        .and_then(|b| b.get("rotate").and_then(|v| v.as_bool()))
        .unwrap_or(false);

    let mut guard = state
        .federation_pair_token
        .write()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

    if guard.is_none() || rotate {
        let raw: [u8; 16] = rand::random();
        *guard = Some(format!("umh_node_{}", hex::encode(raw)));
    }

    Ok(Json(json!({
        "pair_token": guard.clone().unwrap_or_default(),
        "node_id": state.device_id(),
        "visual_fingerprint": state.visual_fingerprint(),
        "node_role": state.node_role().as_str(),
    })))
}

/// `GET /api/v1/federation/nodes` — lists enrolled remote nodes & live online/offline health.
pub async fn list_federated_nodes(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<Vec<FederatedNodeView>>, ApiErrorResponse> {
    let is_admin = session.is_admin();
    let guard = state
        .federated_nodes
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    let mut views: Vec<FederatedNodeView> = guard
        .values()
        .filter(|n| n.status != FederationPeerStatus::Revoked)
        .map(|n| node_to_view(n, is_admin))
        .collect();
    views.sort_by(|a, b| a.node_name.cmp(&b.node_name));
    Ok(Json(views))
}

/// Request payload to create a federation pairing invitation (`POST /api/v1/federation/invitations`).
#[derive(Debug, Deserialize)]
pub struct CreateInvitationPayload {
    /// Optional time-to-live in seconds (60..86400, default 3600).
    pub ttl_seconds: Option<u64>,
    /// Optional Primary Hub URL override embedded inside the invitation.
    pub hub_endpoint_url: Option<String>,
}

/// `POST /api/v1/federation/invitations` (`RequireAdmin`) — creates signed `FederationInvitation`.
pub async fn create_federation_invitation(
    State(state): State<AppState>,
    admin: RequireAdmin,
    body: Option<Json<CreateInvitationPayload>>,
) -> Result<Response, ApiErrorResponse> {
    let ttl = body
        .as_ref()
        .and_then(|b| b.ttl_seconds)
        .unwrap_or(3600)
        .clamp(60, 86_400);
    let now = now_secs();

    let mut invite = state.federation_manager.create_invitation(ttl, now);
    if let Some(ref b) = body {
        if let Some(ref custom_url) = b.hub_endpoint_url {
            if !custom_url.trim().is_empty() {
                // Re-sign invitation with overridden advertise endpoint URL
                let sk = signing_key_from_state(&state);
                let coordinator = umh_federation::PairingCoordinator::new(
                    sk,
                    invite.inviter_hub_id.clone(),
                    invite.inviter_name.clone(),
                    custom_url.trim().trim_end_matches('/').to_string(),
                );
                invite = coordinator.create_invitation(ttl, now);
            }
        }
    }

    if let Ok(mut pending) = state.issued_federation_invitations.write() {
        pending.insert(invite.invitation_id.clone(), invite.expires_at_sec);
    }

    let token_json = serde_json::to_string(&invite).unwrap_or_default();
    let _ = record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::StorageRootModified,
        &format!("federation:invite:{}", invite.invitation_id),
        AuditOutcome::Success,
        &json!({ "invitation_id": invite.invitation_id }).to_string(),
    )
    .await;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "invitation": invite,
            "invite_token_json": token_json,
        })),
    )
        .into_response())
}

/// Request payload to enroll a remote `StorageNode` (`POST /api/v1/federation/nodes`).
#[derive(Debug, Deserialize)]
pub struct EnrollNodePayload {
    /// Remote node base HTTP endpoint URL (`http://host:port`).
    pub endpoint_url: Option<String>,
    /// Secret pairing token obtained from the remote node.
    pub pair_token: Option<String>,
    /// Optional display name override.
    pub node_name: Option<String>,
    /// Optional advertised URL of the invoking Primary Hub.
    pub hub_endpoint_url: Option<String>,
    /// Optional local storage root ID allowlist exposed to the Hub.
    pub allowed_root_ids: Option<Vec<String>>,
    /// Signed proposal object when completing an invite-first flow manually.
    pub proposal: Option<FederationLinkProposal>,
}

/// Request sent by Primary Hub to a remote `StorageNode` (`POST /api/v1/federation/pair/accept-invite`).
#[derive(Debug, Serialize, Deserialize)]
pub struct NodeAcceptInviteRequest {
    /// Signed Primary Hub invitation.
    pub invitation: FederationInvitation,
    /// Shared secret pairing token verified in constant time.
    pub pair_token: String,
    /// Optional root allowlist override.
    #[serde(default)]
    pub allowed_root_ids: Option<Vec<String>>,
}

/// Response returned by a `StorageNode` accepting a federation invitation.
#[derive(Debug, Serialize, Deserialize)]
pub struct NodeAcceptInviteResponse {
    /// Cryptographically signed link proposal from the joining node.
    pub proposal: FederationLinkProposal,
    /// Friendly node display name.
    pub node_name: String,
    /// Node operating role string.
    pub node_role: String,
    /// Initial exported read-only roots descriptor list.
    pub shared_roots: Vec<FederatedRootDescriptor>,
}

/// Collects local storage roots formatted as `FederatedRootDescriptor` (filtered by Hub's allowlist).
fn collect_exported_roots(
    state: &AppState,
    allowed_root_ids: &[String],
) -> Vec<FederatedRootDescriptor> {
    let allow_all = allowed_root_ids.iter().any(|r| r == "*");
    state
        .storage_manager
        .list_roots()
        .into_iter()
        .filter(|r| allow_all || allowed_root_ids.contains(&r.root_id))
        .map(|r| FederatedRootDescriptor {
            root_id: r.root_id,
            name: r.name,
            storage_class: r.storage_class,
            status: r.status,
            quota_bytes: r.quota_bytes,
            used_bytes: r.used_bytes,
            available_bytes: r.available_bytes,
            total_bytes: r.total_bytes,
            usage_percentage: r.usage_percentage,
            physical_volume_key: r.physical_volume_key,
            physical_total_bytes: r.physical_total_bytes,
            physical_used_bytes: r.physical_used_bytes,
            physical_available_bytes: r.physical_available_bytes,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .collect()
}

fn verify_pair_token_constant_time(
    state: &AppState,
    supplied: &str,
) -> Result<(), ApiErrorResponse> {
    let expected = state
        .federation_pair_token
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .clone()
        .ok_or_else(|| {
            ApiErrorResponse::forbidden(
                "PAIR_TOKEN_NOT_CONFIGURED",
                "This node does not have an active federation pair token; generate one in Storage Studio",
            )
        })?;

    let a = blake3::hash(expected.as_bytes());
    let b = blake3::hash(supplied.trim().as_bytes());
    if !bool::from(a.as_bytes().ct_eq(b.as_bytes())) {
        return Err(ApiErrorResponse::forbidden(
            "INVALID_PAIR_TOKEN",
            "Invalid federation node pair token",
        ));
    }
    Ok(())
}

/// `POST /api/v1/federation/pair/accept-invite` (StorageNode endpoint authenticated by pair_token + Ed25519 invite signature).
pub async fn accept_hub_invite_on_node(
    State(state): State<AppState>,
    Json(req): Json<NodeAcceptInviteRequest>,
) -> Result<Json<NodeAcceptInviteResponse>, ApiErrorResponse> {
    verify_pair_token_constant_time(&state, &req.pair_token)?;

    let now = now_secs();
    req.invitation.verify(now).map_err(|e| {
        ApiErrorResponse::forbidden("INVALID_FEDERATION_INVITE", format!("Invite rejected: {e}"))
    })?;

    let allowed = req
        .allowed_root_ids
        .clone()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec!["*".to_string()]);
    let shared_roots = collect_exported_roots(&state, &allowed);
    let shared_lib_ids: Vec<String> = shared_roots.iter().map(|r| r.root_id.clone()).collect();

    let proposal = state
        .federation_manager
        .respond_to_invitation(&req.invitation, shared_lib_ids, now)
        .map_err(|e| ApiErrorResponse::internal_error(format!("Failed signing proposal: {e}")))?;

    let trusted = TrustedHubRecord {
        hub_id: req.invitation.inviter_hub_id.clone(),
        hub_name: req.invitation.inviter_name.clone(),
        hub_public_key_hex: req.invitation.inviter_public_key.clone(),
        hub_endpoint_url: req.invitation.endpoint_url.clone(),
        status: FederationPeerStatus::ConnectedReadOnly,
        allowed_root_ids: allowed,
        established_at_sec: now,
        last_sync_sec: now,
    };

    if let Ok(mut guard) = state.trusted_hubs.write() {
        guard.insert(trusted.hub_id.clone(), trusted.clone());
    }
    persist_trusted_hub(&state, &trusted).await;

    let node_name = state
        .federation_node_name
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|_| "StorageNode".to_string());

    info!(
        hub_id = %trusted.hub_id,
        hub_name = %trusted.hub_name,
        "Accepted PrimaryHub federation invitation and recorded Ed25519 trust"
    );

    Ok(Json(NodeAcceptInviteResponse {
        proposal,
        node_name,
        node_role: state.node_role().as_str().to_string(),
        shared_roots,
    }))
}

/// Request payload for a `StorageNode` admin joining a Primary Hub via invitation.
#[derive(Debug, Deserialize)]
pub struct JoinHubPayload {
    /// Signed Primary Hub invitation object.
    pub invitation: FederationInvitation,
    /// Allowed local storage root IDs (`["*"]` if omitted).
    pub allowed_root_ids: Option<Vec<String>>,
    /// Whether to automatically submit the signed proposal back to the Primary Hub.
    #[serde(default = "default_true")]
    pub push_to_hub: bool,
}

fn default_true() -> bool {
    true
}

/// `POST /api/v1/federation/join` (`RequireAdmin` on `StorageNode`) — accepts a PrimaryHub invitation and optionally pushes proposal to Hub.
pub async fn join_primary_hub(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Json(req): Json<JoinHubPayload>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let now = now_secs();
    req.invitation.verify(now).map_err(|e| {
        ApiErrorResponse::forbidden("INVALID_FEDERATION_INVITE", format!("Invite rejected: {e}"))
    })?;

    let allowed = req
        .allowed_root_ids
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec!["*".to_string()]);
    let shared_roots = collect_exported_roots(&state, &allowed);
    let shared_lib_ids: Vec<String> = shared_roots.iter().map(|r| r.root_id.clone()).collect();

    let proposal = state
        .federation_manager
        .respond_to_invitation(&req.invitation, shared_lib_ids, now)
        .map_err(|e| ApiErrorResponse::internal_error(format!("Failed signing proposal: {e}")))?;

    let trusted = TrustedHubRecord {
        hub_id: req.invitation.inviter_hub_id.clone(),
        hub_name: req.invitation.inviter_name.clone(),
        hub_public_key_hex: req.invitation.inviter_public_key.clone(),
        hub_endpoint_url: req.invitation.endpoint_url.clone(),
        status: FederationPeerStatus::ConnectedReadOnly,
        allowed_root_ids: allowed,
        established_at_sec: now,
        last_sync_sec: now,
    };

    if let Ok(mut guard) = state.trusted_hubs.write() {
        guard.insert(trusted.hub_id.clone(), trusted.clone());
    }
    persist_trusted_hub(&state, &trusted).await;

    let mut hub_confirmed = false;
    if req.push_to_hub && !req.invitation.endpoint_url.is_empty() {
        let (_, _resp) = send_json_rpc::<FederationLinkProposal, serde_json::Value>(
            &req.invitation.endpoint_url,
            Method::POST,
            "/api/v1/federation/nodes/complete-join",
            Some(&proposal),
            None,
            10,
        )
        .await?;
        hub_confirmed = true;
    }

    let _ = record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::DevicePairingConfirmed,
        &format!("federation:trusted_hub:{}", trusted.hub_id),
        AuditOutcome::Success,
        &json!({ "hub_id": trusted.hub_id, "hub_confirmed": hub_confirmed }).to_string(),
    )
    .await;

    Ok(Json(json!({
        "joined": true,
        "hub_confirmed": hub_confirmed,
        "trusted_hub": trusted,
        "proposal": proposal,
    })))
}

/// Finalizes a `FederationLinkProposal` on the Primary Hub (shared between admin enroll and `complete-join`).
async fn finalize_peer_enrollment(
    state: &AppState,
    proposal: &FederationLinkProposal,
    node_name_override: Option<String>,
    node_role_override: Option<String>,
    shared_roots: Vec<FederatedRootDescriptor>,
) -> Result<FederatedNodeRecord, ApiErrorResponse> {
    let now = now_secs();
    let peer: FederatedPeerRecord = state
        .federation_manager
        .accept_proposal(proposal, now)
        .map_err(|e| ApiErrorResponse::forbidden("FEDERATION_PAIRING_FAILED", e.to_string()))?;

    let mut record = FederatedNodeRecord {
        node_id: peer.peer_hub_id.clone(),
        node_name: node_name_override
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| peer.peer_name.clone()),
        node_role: node_role_override.unwrap_or_else(|| "StorageNode".to_string()),
        public_key_hex: peer.public_key.clone(),
        endpoint_url: peer.endpoint_url.trim_end_matches('/').to_string(),
        status: FederationPeerStatus::ConnectedReadOnly,
        is_online: true,
        latency_ms: None,
        established_at_sec: peer.established_at_sec,
        last_seen_sec: now,
        last_sync_error: None,
        shared_roots,
        last_catalog: None,
    };

    if let Ok(mut guard) = state.federated_nodes.write() {
        guard.insert(record.node_id.clone(), record.clone());
    }
    update_diagnostics_for_node(state, &record);
    persist_node_record(state, &record).await;

    // Immediately pull initial catalog & root telemetry
    if let Ok(synced) = sync_federated_node(state, &record.node_id).await {
        record = synced;
    } else {
        rebuild_federated_projection(state);
    }

    Ok(record)
}

/// `POST /api/v1/federation/nodes/complete-join` — completes StorageNode-initiated Ed25519 invitation handshake.
pub async fn complete_join_from_proposal(
    State(state): State<AppState>,
    Json(proposal): Json<FederationLinkProposal>,
) -> Result<Response, ApiErrorResponse> {
    let now = now_secs();
    let invite_valid = state
        .issued_federation_invitations
        .write()
        .map(|mut map| match map.remove(&proposal.invitation_id) {
            Some(exp) => now <= exp,
            None => false,
        })
        .unwrap_or(false);

    if !invite_valid {
        return Err(ApiErrorResponse::forbidden(
            "INVALID_INVITATION_ID",
            "Invitation ID is unknown, already redeemed, or expired",
        ));
    }

    let record = finalize_peer_enrollment(&state, &proposal, None, None, Vec::new()).await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "enrolled": true,
            "node": node_to_view(&record, true),
        })),
    )
        .into_response())
}

/// `POST /api/v1/federation/nodes` (`RequireAdmin`) — enrolls a remote `StorageNode` via `{ endpoint_url, pair_token }` or `{ proposal }`.
pub async fn enroll_federated_node(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Json(payload): Json<EnrollNodePayload>,
) -> Result<Response, ApiErrorResponse> {
    let now = now_secs();

    let (proposal, node_name, node_role, shared_roots) = if let Some(prop) = payload.proposal {
        (prop, payload.node_name, None, Vec::new())
    } else {
        let endpoint = payload
            .endpoint_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ApiErrorResponse::bad_request(
                    "endpoint_url is required when no proposal is supplied",
                )
            })?
            .trim_end_matches('/')
            .to_string();
        let pair_token = payload
            .pair_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ApiErrorResponse::bad_request(
                    "pair_token is required to mutually authenticate with the remote StorageNode",
                )
            })?
            .to_string();

        let invite = if let Some(custom_hub) = payload
            .hub_endpoint_url
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            let sk = signing_key_from_state(&state);
            let hub_name = state
                .federation_node_name
                .read()
                .map(|g| g.clone())
                .unwrap_or_else(|_| "PrimaryHub".to_string());
            let coord = umh_federation::PairingCoordinator::new(
                sk,
                state.device_id(),
                hub_name,
                custom_hub.trim().trim_end_matches('/').to_string(),
            );
            coord.create_invitation(3600, now)
        } else {
            state.federation_manager.create_invitation(3600, now)
        };

        let rpc_req = NodeAcceptInviteRequest {
            invitation: invite,
            pair_token,
            allowed_root_ids: payload.allowed_root_ids.clone(),
        };

        let (_, resp) = send_json_rpc::<NodeAcceptInviteRequest, NodeAcceptInviteResponse>(
            &endpoint,
            Method::POST,
            "/api/v1/federation/pair/accept-invite",
            Some(&rpc_req),
            None,
            10,
        )
        .await?;

        let mut accepted_prop = resp.proposal;
        accepted_prop.endpoint_url = endpoint;
        (
            accepted_prop,
            payload.node_name.or(Some(resp.node_name)),
            Some(resp.node_role),
            resp.shared_roots,
        )
    };

    let record =
        finalize_peer_enrollment(&state, &proposal, node_name, node_role, shared_roots).await?;

    let _ = record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::DevicePairingConfirmed,
        &format!("federation:node:{}", record.node_id),
        AuditOutcome::Success,
        &json!({ "node_id": record.node_id, "node_name": record.node_name }).to_string(),
    )
    .await;

    Ok((StatusCode::CREATED, Json(node_to_view(&record, true))).into_response())
}

/// `POST /api/v1/federation/nodes/{node_id}/sync` (`RequireAdmin`) — forces immediate sync from peer node.
pub async fn sync_federated_node_handler(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Path(node_id): Path<String>,
) -> Result<Json<FederatedNodeView>, ApiErrorResponse> {
    let updated = sync_federated_node(&state, &node_id).await?;
    Ok(Json(node_to_view(&updated, true)))
}

/// `DELETE /api/v1/federation/nodes/{node_id}` (`RequireAdmin`) — unilaterally revokes & unenrolls peer node.
pub async fn revoke_federated_node(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Path(node_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let existing = state
        .federated_nodes
        .write()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .remove(&node_id)
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Federated node '{node_id}' not found"))
        })?;

    let _ = state.federation_manager.revoke_peer(
        &node_id,
        "Admin revoked node",
        admin.0.account_id(),
        now_secs(),
    );

    // Best-effort notify remote node to mark Hub trust revoked cleanly
    let endpoint = existing.endpoint_url.clone();
    let kp = state.device_keypair.clone();
    tokio::spawn(async move {
        let _ = send_json_rpc::<(), serde_json::Value>(
            &endpoint,
            Method::POST,
            "/api/v1/federation/export/revoke",
            None,
            Some(&kp),
            4,
        )
        .await;
    });

    // Clean up virtual root ACL grants & SQLite node record
    for r in &existing.shared_roots {
        let vroot_id = compute_virtual_root_id(&node_id, &r.root_id);
        state.root_acls.delete_for_root(&vroot_id);
        state.persist_root_acl_purge(&vroot_id).await;
    }
    if let Some(ref db) = state.db {
        let repo = umh_storage::FederationRepository::new(db.as_ref().clone());
        let _ = repo.delete_node(&node_id).await;
    }

    // Update diagnostics + catalog projection immediately
    let mut revoked_diag = existing.clone();
    revoked_diag.status = FederationPeerStatus::Revoked;
    revoked_diag.is_online = false;
    update_diagnostics_for_node(&state, &revoked_diag);
    rebuild_federated_projection(&state);
    state.storage_analytics_cache.invalidate_all();

    let _ = record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::DeviceRevoked,
        &format!("federation:node:{node_id}"),
        AuditOutcome::Success,
        &json!({ "node_id": node_id }).to_string(),
    )
    .await;

    state
        .ws_hub
        .publish(WsEvent::storage_status(StorageStatusPayload {
            root_id: format!("fed__{}", node_id.chars().take(12).collect::<String>()),
            root_name: existing.node_name,
            status: "Revoked".to_string(),
            used_bytes: 0,
            available_bytes: 0,
            usage_percentage: 0.0,
        }));

    Ok(Json(json!({
        "revoked": true,
        "node_id": node_id,
    })))
}

/// `GET /api/v1/federation/trusted-hubs` (`RequireAdmin` on `StorageNode`).
pub async fn list_trusted_hubs(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<Vec<TrustedHubRecord>>, ApiErrorResponse> {
    let hubs = state
        .trusted_hubs
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .values()
        .cloned()
        .collect();
    Ok(Json(hubs))
}

/// `DELETE /api/v1/federation/trusted-hubs/{hub_id}` (`RequireAdmin` on `StorageNode`) — instant unilateral revocation.
pub async fn revoke_trusted_hub(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Path(hub_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let updated = {
        let mut guard = state
            .trusted_hubs
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        let hub = guard.get_mut(&hub_id).ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Trusted hub '{hub_id}' not found"))
        })?;
        hub.status = FederationPeerStatus::Revoked;
        hub.clone()
    };

    persist_trusted_hub(&state, &updated).await;

    let _ = record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::DeviceRevoked,
        &format!("federation:trusted_hub:{hub_id}"),
        AuditOutcome::Success,
        &json!({ "hub_id": hub_id }).to_string(),
    )
    .await;

    Ok(Json(json!({
        "revoked": true,
        "hub_id": hub_id,
    })))
}

// =========================================================================
// StorageNode Signed Export Endpoints (`/api/v1/federation/export/*`)
// Strictly READ-ONLY, verified via `X-UMH-Fed-*` Ed25519 Hub Signatures
// =========================================================================

fn filter_path_by_hub_roots(state: &AppState, hub: &VerifiedFederatedHub, file_path: &str) -> bool {
    if hub.allowed_root_ids.iter().any(|r| r == "*") {
        return true;
    }
    if let Some(root_id) = crate::middleware::acl::resolve_root_id_for_path(state, file_path) {
        hub.allows_root(&root_id)
    } else {
        false
    }
}

/// `GET /api/v1/federation/export/catalog` — exports signed `FederatedCatalogSnapshot` + rich typed media entities.
pub async fn export_catalog_for_hub(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Result<Json<FederatedNodeCatalogPayload>, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    let now = now_secs();

    let roots = collect_exported_roots(&state, &hub.allowed_root_ids);
    let libraries: Vec<FederatedLibraryMetadata> = roots
        .iter()
        .map(|r| FederatedLibraryMetadata {
            library_id: r.root_id.clone(),
            title: r.name.clone(),
            media_type: "mixed".to_string(),
            item_count: 0,
            last_modified_sec: r.updated_at,
        })
        .collect();

    let (movies, series, tracks, photos) = {
        let cat = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

        let movies: Vec<Movie> = cat
            .all_movies()
            .into_iter()
            .filter(|m| filter_path_by_hub_roots(&state, &hub, &m.file_id))
            .cloned()
            .collect();

        let series: Vec<Series> = cat
            .all_series()
            .into_iter()
            .filter_map(|s| {
                let mut cloned = s.clone();
                for season in &mut cloned.seasons {
                    season.episodes.retain(|ep| {
                        ep.versions
                            .iter()
                            .any(|v| filter_path_by_hub_roots(&state, &hub, &v.file_id))
                    });
                }
                cloned.seasons.retain(|sec| !sec.episodes.is_empty());
                if cloned.seasons.is_empty() {
                    None
                } else {
                    Some(cloned)
                }
            })
            .collect();

        let tracks: Vec<Track> = cat
            .all_tracks()
            .into_iter()
            .filter(|t| filter_path_by_hub_roots(&state, &hub, &t.file_id))
            .cloned()
            .collect();

        let photos: Vec<Photo> = cat
            .all_photos()
            .into_iter()
            .filter(|p| filter_path_by_hub_roots(&state, &hub, &p.file_id))
            .cloned()
            .collect();

        (movies, series, tracks, photos)
    };

    let mut snap_items =
        Vec::with_capacity(movies.len() + series.len() + tracks.len() + photos.len());
    for m in &movies {
        snap_items.push(FederatedMediaItem {
            item_id: m.id.clone(),
            library_id: "movies".to_string(),
            title: m.title.clone(),
            year: m.release_year.and_then(|y| u32::try_from(y).ok()),
            genres: m.genres.iter().map(|g| format!("{g:?}")).collect(),
            poster_url: m.poster_path.clone(),
            duration_seconds: Some(u64::from(m.duration_secs)),
            content_hash_blake3: String::new(),
        });
    }
    for s in &series {
        snap_items.push(FederatedMediaItem {
            item_id: s.id.clone(),
            library_id: "series".to_string(),
            title: s.title.clone(),
            year: s.first_aired_year.and_then(|y| u32::try_from(y).ok()),
            genres: s.genres.iter().map(|g| format!("{g:?}")).collect(),
            poster_url: s.poster_path.clone(),
            duration_seconds: None,
            content_hash_blake3: String::new(),
        });
    }
    for t in &tracks {
        snap_items.push(FederatedMediaItem {
            item_id: t.id.clone(),
            library_id: "music".to_string(),
            title: t.title.clone(),
            year: None,
            genres: Vec::new(),
            poster_url: None,
            duration_seconds: Some(u64::from(t.duration_secs)),
            content_hash_blake3: String::new(),
        });
    }
    for p in &photos {
        snap_items.push(FederatedMediaItem {
            item_id: p.id.clone(),
            library_id: "photos".to_string(),
            title: p.title.clone(),
            year: None,
            genres: Vec::new(),
            poster_url: None,
            duration_seconds: None,
            content_hash_blake3: String::new(),
        });
    }

    let mut snapshot = FederatedCatalogSnapshot {
        origin_hub_id: state.device_id(),
        snapshot_timestamp_sec: now,
        libraries,
        items: snap_items,
        signature: String::new(),
    };
    let sk = signing_key_from_state(&state);
    snapshot.sign(&sk);

    let node_name = state
        .federation_node_name
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|_| "StorageNode".to_string());

    Ok(Json(FederatedNodeCatalogPayload {
        snapshot,
        node_name,
        node_role: state.node_role().as_str().to_string(),
        roots,
        movies,
        series,
        tracks,
        photos,
    }))
}

/// Query parameters for Hub-signed remote directory browsing.
#[derive(Debug, Deserialize)]
pub struct ExportBrowseQuery {
    /// Local storage root ID on this node.
    pub root_id: String,
    /// Relative VFS directory path.
    pub path: Option<String>,
}

/// `GET /api/v1/federation/export/files/browse`
pub async fn export_files_browse(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Query(query): Query<ExportBrowseQuery>,
) -> Result<Json<BrowseDirectoryResponse>, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    if !hub.allows_root(&query.root_id) {
        return Err(ApiErrorResponse::forbidden(
            "FEDERATION_ROOT_DENIED",
            "Root is not shared with this Primary Hub",
        ));
    }
    crate::routes::files::browse_directory_inner(
        &state,
        &query.root_id,
        query.path.as_deref(),
        true,
    )
    .await
}

/// Query parameters for Hub-signed file metadata or download proxy.
#[derive(Debug, Deserialize)]
pub struct ExportFileQuery {
    /// Local storage root ID on this node.
    pub root_id: String,
    /// Confined relative file path.
    pub path: String,
    /// Optional inline preview disposition flag.
    #[serde(default)]
    pub inline: Option<bool>,
}

/// `GET /api/v1/federation/export/files/metadata`
pub async fn export_files_metadata(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Query(query): Query<ExportFileQuery>,
) -> Result<Json<FileMetadataResponse>, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    if !hub.allows_root(&query.root_id) {
        return Err(ApiErrorResponse::forbidden(
            "FEDERATION_ROOT_DENIED",
            "Root is not shared with this Primary Hub",
        ));
    }
    crate::routes::files::get_file_metadata_inner(&state, &query.root_id, &query.path, true).await
}

/// `GET /api/v1/federation/export/files/download` — supports HTTP 206 byte-range & inline preview.
pub async fn export_files_download(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Query(query): Query<ExportFileQuery>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    if !hub.allows_root(&query.root_id) {
        return Err(ApiErrorResponse::forbidden(
            "FEDERATION_ROOT_DENIED",
            "Root is not shared with this Primary Hub",
        ));
    }
    crate::routes::files::download_file_inner(
        &state,
        &query.root_id,
        &query.path,
        query.inline.unwrap_or(false),
        &headers,
    )
    .await
}

/// `POST /api/v1/federation/export/streaming/sessions` — starts local FFmpeg/Direct session on StorageNode.
pub async fn export_start_streaming_session(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Json(req): Json<StartSessionRequest>,
) -> Result<Json<StartSessionResponse>, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::POST, pq, &headers)?;
    crate::routes::streaming::start_session_federated(&state, req, &hub).await
}

/// `GET /api/v1/federation/export/streaming/sessions/{session_id}` — inspects active session on StorageNode.
pub async fn export_get_streaming_session(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path(session_id): Path<String>,
) -> Result<Json<StreamingSession>, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let _hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    Ok(Json(
        crate::routes::streaming::get_session_details_federated(&state, &session_id)?,
    ))
}

/// `POST /api/v1/federation/export/streaming/sessions/{session_id}/heartbeat` — refreshes lease on StorageNode.
pub async fn export_heartbeat_streaming_session(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path(session_id): Path<String>,
    Json(req): Json<HeartbeatRequest>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let _hub = verify_federated_hub_request(&state, &Method::POST, pq, &headers)?;
    crate::routes::streaming::heartbeat_session_federated(&state, &session_id, &req).await
}

/// `DELETE /api/v1/federation/export/streaming/sessions/{session_id}` — terminates FFmpeg/Direct session on StorageNode.
pub async fn export_terminate_streaming_session(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path(session_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let _hub = verify_federated_hub_request(&state, &Method::DELETE, pq, &headers)?;
    crate::routes::streaming::terminate_session_federated(&state, &session_id).await
}

/// `GET /api/v1/federation/export/streaming/hls/{session_id}/master.m3u8`
pub async fn export_hls_master(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path(session_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let _hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::streaming::get_master_playlist_inner(&state, &session_id, None).await
}

/// `GET /api/v1/federation/export/streaming/hls/{session_id}/stream_{tier_idx}/index.m3u8`
pub async fn export_hls_variant(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path((session_id, tier_idx)): Path<(String, usize)>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let _hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::streaming::get_variant_playlist_inner(&state, &session_id, tier_idx, None).await
}

/// `GET /api/v1/federation/export/streaming/hls/{session_id}/stream_{tier_idx}/{filename}`
pub async fn export_hls_segment(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path((session_id, tier_idx, filename)): Path<(String, usize, String)>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let _hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::streaming::get_hls_segment_inner(&state, &session_id, tier_idx, &filename).await
}

/// `GET /api/v1/federation/export/streaming/direct/{media_id}/{version_id}` — HTTP 206 byte-range stream.
pub async fn export_direct_stream(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path((media_id, version_id)): Path<(String, String)>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::streaming::direct_stream_federated(
        &state,
        &media_id,
        &version_id,
        &headers,
        &hub,
    )
    .await
}

/// `GET /api/v1/federation/export/streaming/subtitles/{media_id}/{stream_index}`
pub async fn export_subtitles(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path((media_id, stream_index)): Path<(String, u32)>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::streaming::get_subtitles_federated(&state, &media_id, stream_index, &hub).await
}

/// Query parameters for Hub-signed trickplay frame export.
#[derive(Debug, Deserialize)]
pub struct ExportTrickplayQuery {
    /// Requested playback timestamp in seconds.
    pub ts: f64,
}

/// `GET /api/v1/federation/export/streaming/trickplay/{media_id}`
pub async fn export_trickplay_frame(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path(media_id): Path<String>,
    Query(query): Query<ExportTrickplayQuery>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::streaming::get_trickplay_frame_federated(&state, &media_id, query.ts, &hub).await
}

/// `GET /api/v1/federation/export/streaming/trickplay/{media_id}/cues.vtt`
pub async fn export_trickplay_cues(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::streaming::get_trickplay_cues_federated(&state, &media_id, &hub).await
}

/// `GET /api/v1/federation/export/media/items/{media_id}/artwork/{kind}`
pub async fn export_media_artwork(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path((media_id, kind)): Path<(String, String)>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::media::get_media_artwork_federated(&state, &media_id, &kind, &hub).await
}

/// `GET /api/v1/federation/export/media/photos/{photo_id}/file`
pub async fn export_photo_file(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path(photo_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::media::get_photo_file_federated(&state, &photo_id, &hub).await
}

/// Query parameters for Hub-signed photo thumbnail export.
#[derive(Debug, Deserialize)]
pub struct ExportPhotoThumbQuery {
    /// Target thumbnail width bucket (`320` or `1080`).
    pub size: Option<u32>,
}

/// `GET /api/v1/federation/export/media/photos/{photo_id}/thumbnail`
pub async fn export_photo_thumbnail(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path(photo_id): Path<String>,
    Query(query): Query<ExportPhotoThumbQuery>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::media::get_photo_thumbnail_federated(
        &state,
        &photo_id,
        query.size.unwrap_or(320),
        &hub,
    )
    .await
}

/// `GET /api/v1/federation/export/media/{media_id}/thumbnail`
pub async fn export_media_thumbnail(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::GET, pq, &headers)?;
    crate::routes::media::get_media_thumbnail_federated(&state, &media_id, &hub).await
}

/// `POST /api/v1/federation/export/revoke` — Hub notifies StorageNode it has revoked the link.
pub async fn export_hub_revoked_notice(
    State(state): State<AppState>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let pq = uri
        .path_and_query()
        .map(|v| v.as_str())
        .unwrap_or_else(|| uri.path());
    let hub = verify_federated_hub_request(&state, &Method::POST, pq, &headers)?;
    let maybe_updated = {
        state.trusted_hubs.write().ok().and_then(|mut guard| {
            guard.get_mut(&hub.hub_id).map(|entry| {
                entry.status = FederationPeerStatus::Revoked;
                entry.clone()
            })
        })
    };
    if let Some(cloned) = maybe_updated {
        persist_trusted_hub(&state, &cloned).await;
    }
    Ok(Json(json!({ "acknowledged": true })))
}

// =========================================================================
// PrimaryHub Proxy Helpers (called by files.rs / streaming.rs / media.rs)
// =========================================================================

/// Proxies a directory listing from a paired remote `StorageNode`.
pub async fn proxy_federated_file_browse(
    state: &AppState,
    virtual_root_id: &str,
    path: Option<&str>,
) -> Result<Json<BrowseDirectoryResponse>, ApiErrorResponse> {
    let (node, remote_root_id) = resolve_federated_root(state, virtual_root_id)?;
    let rel = path.unwrap_or("/");
    let pq = format!(
        "/api/v1/federation/export/files/browse?root_id={}&path={}",
        percent_encode(&remote_root_id),
        percent_encode(rel)
    );
    let (_, mut resp) = send_json_rpc::<(), BrowseDirectoryResponse>(
        &node.endpoint_url,
        Method::GET,
        &pq,
        None,
        Some(&state.device_keypair),
        10,
    )
    .await?;
    resp.root_id = virtual_root_id.to_string();
    // Federation peers are always ReadOnly
    for entry in &mut resp.entries {
        entry.is_readonly = true;
    }
    Ok(Json(resp))
}

/// Proxies file metadata and BLAKE3 checksum inspection from a paired remote `StorageNode`.
pub async fn proxy_federated_file_metadata(
    state: &AppState,
    virtual_root_id: &str,
    path: &str,
) -> Result<Json<FileMetadataResponse>, ApiErrorResponse> {
    let (node, remote_root_id) = resolve_federated_root(state, virtual_root_id)?;
    let pq = format!(
        "/api/v1/federation/export/files/metadata?root_id={}&path={}",
        percent_encode(&remote_root_id),
        percent_encode(path)
    );
    let (_, mut resp) = send_json_rpc::<(), FileMetadataResponse>(
        &node.endpoint_url,
        Method::GET,
        &pq,
        None,
        Some(&state.device_keypair),
        10,
    )
    .await?;
    resp.root_id = virtual_root_id.to_string();
    resp.is_readonly = true;
    Ok(Json(resp))
}

/// Proxies a file download or HTTP 206 byte range in O(1) RAM from a paired remote `StorageNode`.
pub async fn proxy_federated_file_download(
    state: &AppState,
    virtual_root_id: &str,
    path: &str,
    inline: bool,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, remote_root_id) = resolve_federated_root(state, virtual_root_id)?;
    let pq = format!(
        "/api/v1/federation/export/files/download?root_id={}&path={}&inline={}",
        percent_encode(&remote_root_id),
        percent_encode(path),
        inline
    );
    let hint = format!("{}{}", node.endpoint_url.trim_end_matches('/'), pq);
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, Some(hint)).await
}

/// Proxies `POST /api/v1/streaming/sessions` for a federated media item onto its owning StorageNode.
pub async fn proxy_federated_start_session(
    state: &AppState,
    mut req: StartSessionRequest,
    token_param: Option<&str>,
) -> Result<Json<StartSessionResponse>, ApiErrorResponse> {
    let fed_media_id = req.media_id.clone();
    let fed_version_id = req.version_id.clone();
    let (node, route, _) = authorize_federated_media_access(state, &fed_media_id, "stream")?;

    let local_session_id = format!("sess_fed_{}", hex::encode(rand::random::<[u8; 8]>()));
    let remote_version_id = req
        .version_id
        .strip_prefix(&format!(
            "fed__{}__",
            route.node_id.chars().take(16).collect::<String>()
        ))
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            route
                .orig_version_id
                .clone()
                .unwrap_or(req.version_id.clone())
        });

    req.media_id = route.orig_id.clone();
    req.version_id = remote_version_id.clone();
    req.replace_session_id = None;
    req.fallback_version = None;

    let (_, mut remote_resp) = send_json_rpc::<StartSessionRequest, StartSessionResponse>(
        &node.endpoint_url,
        Method::POST,
        "/api/v1/federation/export/streaming/sessions",
        Some(&req),
        Some(&state.device_keypair),
        12,
    )
    .await?;

    let remote_session_id = remote_resp.session_id.clone();
    let remote_direct_path = format!(
        "/api/v1/federation/export/streaming/direct/{}/{}",
        percent_encode(&route.orig_id),
        percent_encode(&remote_version_id)
    );

    if let Ok(mut proj) = state.federated_catalog.write() {
        proj.hls_routes.insert(
            local_session_id.clone(),
            FederatedHlsRoute {
                node_id: node.node_id.clone(),
                remote_media_id: route.orig_id.clone(),
                remote_session_id,
                remote_direct_path,
                fed_media_id: fed_media_id.clone(),
                fed_version_id: fed_version_id.clone(),
                virtual_root_id: route.virtual_root_id.clone(),
                capability_token_id: String::new(),
                duration_secs: remote_resp.duration_secs,
            },
        );
    }

    let suffix = token_param
        .map(|t| format!("?token={}", percent_encode(t)))
        .unwrap_or_default();
    remote_resp.session_id = local_session_id.clone();
    remote_resp.media_id = fed_media_id.clone();
    if remote_resp.master_playlist_url.is_some() {
        remote_resp.master_playlist_url = Some(format!(
            "/api/v1/streaming/hls/{local_session_id}/master.m3u8{suffix}"
        ));
    }
    if remote_resp.direct_stream_url.is_some() {
        remote_resp.direct_stream_url = Some(format!(
            "/api/v1/streaming/direct/{fed_media_id}/{fed_version_id}{suffix}"
        ));
    }
    remote_resp.version_id = fed_version_id;

    Ok(Json(remote_resp))
}

fn rewrite_m3u8_tokens(raw_playlist: &str, token: Option<&str>) -> String {
    let Some(tok) = token else {
        return raw_playlist.to_string();
    };
    let enc = percent_encode(tok);
    raw_playlist
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                line.to_string()
            } else if trimmed.contains('?') {
                format!("{trimmed}&token={enc}")
            } else {
                format!("{trimmed}?token={enc}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

async fn resolve_hls_route(
    state: &AppState,
    local_session_id: &str,
) -> Result<(FederatedNodeRecord, FederatedHlsRoute), ApiErrorResponse> {
    let route = state
        .federated_catalog
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .hls_routes
        .get(local_session_id)
        .cloned()
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!(
                "Federated streaming session '{local_session_id}' not found"
            ))
        })?;
    let node = state
        .federated_nodes
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .get(&route.node_id)
        .cloned()
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Federated node '{}' not found", route.node_id))
        })?;
    if !node.is_online || node.status == FederationPeerStatus::Revoked {
        return Err(ApiErrorResponse::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "FEDERATION_NODE_OFFLINE",
            format!("Federated node '{}' is offline or revoked", node.node_name),
        ));
    }
    Ok((node, route))
}

/// Proxies an HLS master playlist for a federated streaming session.
pub async fn proxy_federated_hls_master(
    state: &AppState,
    local_session_id: &str,
    headers: &HeaderMap,
    token: Option<&str>,
) -> Result<Response, ApiErrorResponse> {
    let (node, route) = resolve_hls_route(state, local_session_id).await?;
    let pq = format!(
        "/api/v1/federation/export/streaming/hls/{}/master.m3u8",
        percent_encode(&route.remote_session_id)
    );
    let resp = proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await?;
    let status = resp.status();
    if !status.is_success() {
        return Ok(resp);
    }
    let body_bytes = axum::body::to_bytes(resp.into_body(), 2 * 1024 * 1024)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    let rewritten = rewrite_m3u8_tokens(&String::from_utf8_lossy(&body_bytes), token);
    Ok((
        status,
        [
            (header::CONTENT_TYPE, "application/vnd.apple.mpegurl"),
            (header::CACHE_CONTROL, "no-cache, no-store, must-revalidate"),
        ],
        Body::from(rewritten),
    )
        .into_response())
}

/// Proxies an HLS media variant playlist for a federated streaming session.
pub async fn proxy_federated_hls_variant(
    state: &AppState,
    local_session_id: &str,
    tier_idx: usize,
    headers: &HeaderMap,
    token: Option<&str>,
) -> Result<Response, ApiErrorResponse> {
    let (node, route) = resolve_hls_route(state, local_session_id).await?;
    let pq = format!(
        "/api/v1/federation/export/streaming/hls/{}/stream_{tier_idx}/index.m3u8",
        percent_encode(&route.remote_session_id)
    );
    let resp = proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await?;
    let status = resp.status();
    if !status.is_success() {
        return Ok(resp);
    }
    let body_bytes = axum::body::to_bytes(resp.into_body(), 2 * 1024 * 1024)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    let rewritten = rewrite_m3u8_tokens(&String::from_utf8_lossy(&body_bytes), token);
    Ok((
        status,
        [
            (header::CONTENT_TYPE, "application/vnd.apple.mpegurl"),
            (header::CACHE_CONTROL, "no-cache, no-store, must-revalidate"),
        ],
        Body::from(rewritten),
    )
        .into_response())
}

/// Proxies an HLS `.ts` video segment in O(1) RAM from a remote `StorageNode`.
pub async fn proxy_federated_hls_segment(
    state: &AppState,
    local_session_id: &str,
    tier_idx: usize,
    filename: &str,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, route) = resolve_hls_route(state, local_session_id).await?;
    let pq = format!(
        "/api/v1/federation/export/streaming/hls/{}/stream_{tier_idx}/{}",
        percent_encode(&route.remote_session_id),
        percent_encode(filename)
    );
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await
}

fn ensure_federated_session_acl(
    state: &AppState,
    auth: &AuthenticatedSession,
    fed_media_id: &str,
    action_desc: &str,
) -> Result<(), ApiErrorResponse> {
    if state.root_acls.is_enforced()
        && !crate::middleware::acl::can_read_media_id(
            state,
            auth.account_id(),
            auth.role(),
            fed_media_id,
        )
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to {action_desc} this federated streaming session"),
        ));
    }
    Ok(())
}

/// Fetches session details for an active federated streaming session (`sess_fed_*`).
pub async fn proxy_federated_session_details(
    state: &AppState,
    local_session_id: &str,
    auth: &AuthenticatedSession,
) -> Result<Json<StreamingSession>, ApiErrorResponse> {
    let (node, route) = resolve_hls_route(state, local_session_id).await?;
    ensure_federated_session_acl(state, auth, &route.fed_media_id, "view")?;
    let pq = format!(
        "/api/v1/federation/export/streaming/sessions/{}",
        percent_encode(&route.remote_session_id)
    );
    let (_, mut sess) = send_json_rpc::<(), StreamingSession>(
        &node.endpoint_url,
        Method::GET,
        &pq,
        None,
        Some(&state.device_keypair),
        8,
    )
    .await?;
    sess.session_id = local_session_id.to_string();
    sess.media_id = route.fed_media_id;
    sess.version_id = route.fed_version_id;
    Ok(Json(sess))
}

/// Records heartbeat progress on PrimaryHub and forwards lease refresh to the owning `StorageNode`.
pub async fn proxy_federated_heartbeat(
    state: &AppState,
    local_session_id: &str,
    auth: &AuthenticatedSession,
    req: &HeartbeatRequest,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let (node, route) = resolve_hls_route(state, local_session_id).await?;
    ensure_federated_session_acl(state, auth, &route.fed_media_id, "update")?;

    let profile_id = auth.profile_id().unwrap_or_else(|| auth.account_id());
    let now_str = format!("{}", now_secs());
    let wp = state.watch_history.update_progress(
        profile_id,
        &route.fed_media_id,
        req.position_secs as u32,
        route.duration_secs,
        Some(&node.node_id),
        None,
        None,
        false,
        &now_str,
    );
    state.persist_watch_progress(&wp).await;

    let pq = format!(
        "/api/v1/federation/export/streaming/sessions/{}/heartbeat",
        percent_encode(&route.remote_session_id)
    );
    let _ = send_json_rpc::<HeartbeatRequest, serde_json::Value>(
        &node.endpoint_url,
        Method::POST,
        &pq,
        Some(req),
        Some(&state.device_keypair),
        8,
    )
    .await?;

    Ok(Json(json!({
        "status": "ok",
        "session_id": local_session_id,
        "position_secs": req.position_secs,
        "is_paused": req.is_paused,
    })))
}

/// Terminates a federated streaming session (`sess_fed_*`) and cleans up remote transcode state.
pub async fn proxy_federated_terminate_session(
    state: &AppState,
    local_session_id: &str,
    auth: &AuthenticatedSession,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let route = state
        .federated_catalog
        .write()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .hls_routes
        .remove(local_session_id)
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!(
                "Federated streaming session '{local_session_id}' not found"
            ))
        })?;

    ensure_federated_session_acl(state, auth, &route.fed_media_id, "terminate")?;

    if let Some(node) = state
        .federated_nodes
        .read()
        .ok()
        .and_then(|g| g.get(&route.node_id).cloned())
    {
        let pq = format!(
            "/api/v1/federation/export/streaming/sessions/{}",
            percent_encode(&route.remote_session_id)
        );
        let _ = send_json_rpc::<(), serde_json::Value>(
            &node.endpoint_url,
            Method::DELETE,
            &pq,
            None,
            Some(&state.device_keypair),
            5,
        )
        .await;
    }

    Ok(Json(json!({
        "status": "terminated",
        "session_id": local_session_id,
        "media_id": route.fed_media_id,
    })))
}

/// Proxies a direct HTTP 206 video stream in O(1) RAM from a remote `StorageNode`.
pub async fn proxy_federated_direct_stream(
    state: &AppState,
    fed_media_id: &str,
    fed_version_id: &str,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, route, _) = authorize_federated_media_access(state, fed_media_id, "stream")?;
    let orig_version = route.orig_version_id.as_deref().unwrap_or(fed_version_id);
    let pq = format!(
        "/api/v1/federation/export/streaming/direct/{}/{}",
        percent_encode(&route.orig_id),
        percent_encode(orig_version)
    );
    let hint = format!("{}{}", node.endpoint_url.trim_end_matches('/'), pq);
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, Some(hint)).await
}

/// Proxies WebVTT subtitle delivery from a remote `StorageNode`.
pub async fn proxy_federated_subtitles(
    state: &AppState,
    fed_media_id: &str,
    stream_index: u32,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, route, _) = authorize_federated_media_access(state, fed_media_id, "stream")?;
    let pq = format!(
        "/api/v1/federation/export/streaming/subtitles/{}/{stream_index}",
        percent_encode(&route.orig_id)
    );
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await
}

/// Proxies a timeline trickplay JPEG preview frame from a remote `StorageNode`.
pub async fn proxy_federated_trickplay_frame(
    state: &AppState,
    fed_media_id: &str,
    ts: f64,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, route, _) = authorize_federated_media_access(state, fed_media_id, "stream")?;
    let pq = format!(
        "/api/v1/federation/export/streaming/trickplay/{}?ts={ts:.3}",
        percent_encode(&route.orig_id)
    );
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await
}

/// Proxies a trickplay WebVTT cue map from a remote `StorageNode`.
pub async fn proxy_federated_trickplay_cues(
    state: &AppState,
    fed_media_id: &str,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, route, _) = authorize_federated_media_access(state, fed_media_id, "stream")?;
    let pq = format!(
        "/api/v1/federation/export/streaming/trickplay/{}/cues.vtt",
        percent_encode(&route.orig_id)
    );
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await
}

/// Proxies cached movie/series poster or backdrop artwork from a remote `StorageNode`.
pub async fn proxy_federated_artwork(
    state: &AppState,
    fed_media_id: &str,
    kind: &str,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, route, _) = authorize_federated_media_access(state, fed_media_id, "stream")?;
    let pq = format!(
        "/api/v1/federation/export/media/items/{}/artwork/{}",
        percent_encode(&route.orig_id),
        percent_encode(kind)
    );
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await
}

/// Proxies a full-resolution personal photo file from a remote `StorageNode`.
pub async fn proxy_federated_photo_file(
    state: &AppState,
    fed_photo_id: &str,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, route, _) = authorize_federated_media_access(state, fed_photo_id, "download")?;
    let pq = format!(
        "/api/v1/federation/export/media/photos/{}/file",
        percent_encode(&route.orig_id)
    );
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await
}

/// Proxies a 320px/1080px WebP photo thumbnail from a remote `StorageNode`.
pub async fn proxy_federated_photo_thumbnail(
    state: &AppState,
    fed_photo_id: &str,
    size: u32,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, route, _) = authorize_federated_media_access(state, fed_photo_id, "download")?;
    let pq = format!(
        "/api/v1/federation/export/media/photos/{}/thumbnail?size={size}",
        percent_encode(&route.orig_id)
    );
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await
}

/// Proxies a media card poster/video frame thumbnail from a remote `StorageNode`.
pub async fn proxy_federated_media_thumbnail(
    state: &AppState,
    fed_media_id: &str,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let (node, route, _) = authorize_federated_media_access(state, fed_media_id, "stream")?;
    let pq = format!(
        "/api/v1/federation/export/media/{}/thumbnail",
        percent_encode(&route.orig_id)
    );
    proxy_signed_stream(state, &node.endpoint_url, &pq, headers, None).await
}

/// Standard JSON federation RPC routes (placed inside `timeout_layer`).
pub fn standard_router() -> Router<AppState> {
    Router::new()
        .route("/federation/identity", get(get_federation_identity))
        .route("/federation/pair-token", post(get_or_rotate_pair_token))
        .route(
            "/federation/nodes",
            get(list_federated_nodes).post(enroll_federated_node),
        )
        .route(
            "/federation/nodes/complete-join",
            post(complete_join_from_proposal),
        )
        .route("/federation/nodes/{node_id}", delete(revoke_federated_node))
        .route(
            "/federation/nodes/{node_id}/sync",
            post(sync_federated_node_handler),
        )
        .route(
            "/federation/invitations",
            post(create_federation_invitation),
        )
        .route("/federation/join", post(join_primary_hub))
        .route(
            "/federation/pair/accept-invite",
            post(accept_hub_invite_on_node),
        )
        .route("/federation/trusted-hubs", get(list_trusted_hubs))
        .route(
            "/federation/trusted-hubs/{hub_id}",
            delete(revoke_trusted_hub),
        )
        .route("/federation/export/catalog", get(export_catalog_for_hub))
        .route("/federation/export/files/browse", get(export_files_browse))
        .route(
            "/federation/export/files/metadata",
            get(export_files_metadata),
        )
        .route(
            "/federation/export/streaming/sessions",
            post(export_start_streaming_session),
        )
        .route(
            "/federation/export/streaming/sessions/{session_id}",
            get(export_get_streaming_session).delete(export_terminate_streaming_session),
        )
        .route(
            "/federation/export/streaming/sessions/{session_id}/heartbeat",
            post(export_heartbeat_streaming_session),
        )
        .route("/federation/export/revoke", post(export_hub_revoked_notice))
        .route(
            "/federation/agent/pairing-code",
            post(issue_agent_pairing_code),
        )
        .route("/federation/agent/enroll", post(enroll_storage_agent))
        .route(
            "/federation/agent/index-diff",
            post(ingest_agent_index_diff),
        )
        .route("/federation/agent/heartbeat", post(ingest_agent_heartbeat))
        .route("/federation/agents", get(list_enrolled_agents))
        .route(
            "/federation/agents/{agent_id}/capability-token",
            post(issue_agent_capability_token),
        )
}

/// Long-running O(1) streaming federation export endpoints (bypass short RPC `timeout_layer`).
pub fn streaming_router() -> Router<AppState> {
    Router::new()
        .route("/federation/peer-stream", get(serve_peer_capability_stream))
        .route(
            "/federation/export/files/download",
            get(export_files_download),
        )
        .route(
            "/federation/export/streaming/direct/{media_id}/{version_id}",
            get(export_direct_stream),
        )
        .route(
            "/federation/export/streaming/hls/{session_id}/master.m3u8",
            get(export_hls_master),
        )
        .route(
            "/federation/export/streaming/hls/{session_id}/stream_{tier_idx}/index.m3u8",
            get(export_hls_variant),
        )
        .route(
            "/federation/export/streaming/hls/{session_id}/stream_{tier_idx}/{filename}",
            get(export_hls_segment),
        )
        .route(
            "/federation/export/streaming/subtitles/{media_id}/{stream_index}",
            get(export_subtitles),
        )
        .route(
            "/federation/export/streaming/trickplay/{media_id}",
            get(export_trickplay_frame),
        )
        .route(
            "/federation/export/streaming/trickplay/{media_id}/cues.vtt",
            get(export_trickplay_cues),
        )
        .route(
            "/federation/export/media/items/{media_id}/artwork/{kind}",
            get(export_media_artwork),
        )
        .route(
            "/federation/export/media/photos/{photo_id}/file",
            get(export_photo_file),
        )
        .route(
            "/federation/export/media/photos/{photo_id}/thumbnail",
            get(export_photo_thumbnail),
        )
        .route(
            "/federation/export/media/{media_id}/thumbnail",
            get(export_media_thumbnail),
        )
}

/// Request payload to mint a single-use `XXXX-XXXX` StorageAgent onboarding pairing ticket.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct IssueAgentPairingCodeRequest {
    /// Ticket validity in seconds (`60..=3600`, defaults to `300` = 5m).
    pub ttl_secs: Option<u64>,
    /// Optional Primary Hub URL embedded in onboarding commands.
    pub hub_endpoint_url: Option<String>,
}

/// Request payload sent by an authenticated client to mint a direct peer streaming capability token.
#[derive(Debug, Clone, Deserialize)]
pub struct IssuePeerCapabilityRequest {
    /// Target storage root ID on the `StorageAgent`.
    pub root_id: String,
    /// Forward-slash relative path inside `root_id`.
    pub relative_path: String,
    /// Optional requested token TTL in seconds (`1..=900`; defaults to `900` = 15m).
    pub ttl_secs: Option<u64>,
    /// Whether blind `umh-relay` fallback descriptor should be included behind symmetric NAT.
    pub include_relay_fallback: Option<bool>,
}

/// Blind `umh-relay` E2EE fallback descriptor emitted when client or agent is behind symmetric NAT.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerRelayFallbackDescriptor {
    /// Hub-signed single-use relay admission ticket.
    pub ticket: RelayAdmissionTicket,
    /// Target StorageAgent Ed25519 verifying key in lowercase hex.
    pub target_node_signing_public_hex: String,
    /// Relay control TCP address if configured on Primary Hub.
    pub control_addr: Option<String>,
    /// Relay data TCP address if configured on Primary Hub.
    pub data_addr: Option<String>,
    /// HTTP path + capability query to tunnel inside `EncryptedTunnelStream`.
    pub peer_stream_path: String,
}

/// Response returned by `POST /api/v1/federation/agents/{agent_id}/capability-token`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssuePeerCapabilityResponse {
    /// Structured signed capability token (`exp <= 15m`, scoped to BLAKE3 file hash + ACL).
    pub token: PeerStreamCapabilityToken,
    /// Compact ASCII encoding for `?cap=` or `X-UMH-Capability-Token` transport.
    pub compact_token: String,
    /// Direct HTTP/HTTPS URL on the `StorageAgent` (when agent advertises a reachable endpoint).
    pub direct_stream_url: Option<String>,
    /// Optional zero-knowledge `umh-relay` fallback ticket + peer stream path for symmetric NAT.
    pub relay_fallback: Option<PeerRelayFallbackDescriptor>,
}

/// Query parameters for `GET /api/v1/federation/peer-stream`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PeerStreamQuery {
    /// Compact signed [`PeerStreamCapabilityToken`].
    pub cap: Option<String>,
}

fn extract_bearer_or_agent_header(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// `POST /api/v1/federation/agent/pairing-code` (`RequireAdmin`) — generates single-use `XXXX-XXXX` ticket.
pub async fn issue_agent_pairing_code(
    State(state): State<AppState>,
    admin: RequireAdmin,
    body: Option<Json<IssueAgentPairingCodeRequest>>,
) -> Result<(StatusCode, Json<AgentPairingTicket>), ApiErrorResponse> {
    let req = body.map(|b| b.0).unwrap_or_default();
    let hub_url = req
        .hub_endpoint_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            state
                .federation_advertise_url
                .read()
                .map(|g| g.clone())
                .unwrap_or_else(|_| "http://127.0.0.1:8080".to_string())
        });

    let ticket = {
        let mut coord = state.agent_coordinator.write().await;
        coord.issue_pairing_ticket(&state.device_keypair, hub_url, req.ttl_secs, now_secs())
    };

    let _ = record_admin_audit_persisted(
        &state,
        &admin.0,
        AuditEventType::DevicePairingInitiated,
        &format!("federation:agent_ticket:{}", ticket.pair_code),
        AuditOutcome::Success,
        &json!({ "expires_at_sec": ticket.expires_at_sec }).to_string(),
    )
    .await;

    Ok((StatusCode::CREATED, Json(ticket)))
}

/// `POST /api/v1/federation/agent/enroll` — validates & consumes `XXXX-XXXX` StorageAgent enrollment.
pub async fn enroll_storage_agent(
    State(state): State<AppState>,
    Json(req): Json<AgentEnrollmentRequest>,
) -> Result<(StatusCode, Json<umh_identity::AgentEnrollmentReceipt>), ApiErrorResponse> {
    let now = now_secs();
    let (receipt, record) = {
        let mut coord = state.agent_coordinator.write().await;
        coord
            .redeem_enrollment(&state.device_keypair, &req, 15, now)
            .map_err(|e| {
                ApiErrorResponse::forbidden(
                    "AGENT_ENROLLMENT_REJECTED",
                    format!("StorageAgent enrollment rejected: {e}"),
                )
            })?
    };

    {
        let mut mirrors = state.agent_mirrors.write().await;
        mirrors.insert(
            record.agent_device_id.clone(),
            AgentHubIndexMirror::new(
                record.agent_device_id.clone(),
                record.ed25519_public_hex.clone(),
            ),
        );
    }

    if let Some(ref endpoint) = record.advertise_endpoint {
        let fed_rec = FederatedNodeRecord {
            node_id: record.agent_device_id.clone(),
            node_name: record.agent_name.clone(),
            node_role: "StorageAgent".to_string(),
            public_key_hex: record.ed25519_public_hex.clone(),
            endpoint_url: endpoint.trim_end_matches('/').to_string(),
            status: FederationPeerStatus::ConnectedReadOnly,
            is_online: true,
            latency_ms: None,
            established_at_sec: now,
            last_seen_sec: now,
            last_sync_error: None,
            shared_roots: Vec::new(),
            last_catalog: None,
        };
        if let Ok(mut guard) = state.federated_nodes.write() {
            guard.insert(fed_rec.node_id.clone(), fed_rec.clone());
        }
        persist_node_record(&state, &fed_rec).await;
    }

    info!(
        agent_device_id = %record.agent_device_id,
        agent_name = %record.agent_name,
        "StorageAgent enrolled via XXXX-XXXX mutual handshake"
    );

    Ok((StatusCode::CREATED, Json(receipt)))
}

async fn authenticate_agent_bearer(
    state: &AppState,
    headers: &HeaderMap,
    agent_device_id: &str,
) -> Result<umh_identity::AgentEnrollmentRecord, ApiErrorResponse> {
    let token = extract_bearer_or_agent_header(headers).ok_or_else(|| {
        ApiErrorResponse::unauthorized(
            "MISSING_AGENT_SESSION",
            "Agent endpoint requires Authorization: Bearer <session_token>",
        )
    })?;
    let coord = state.agent_coordinator.read().await;
    let rec = coord
        .get_active_agent(agent_device_id)
        .ok_or_else(|| {
            ApiErrorResponse::forbidden(
                "AGENT_UNKNOWN_OR_REVOKED",
                format!("StorageAgent '{agent_device_id}' is unknown or revoked"),
            )
        })?
        .clone();
    if !bool::from(rec.session_token.as_bytes().ct_eq(token.as_bytes())) {
        return Err(ApiErrorResponse::unauthorized(
            "INVALID_AGENT_SESSION",
            "Agent session token mismatch",
        ));
    }
    Ok(rec)
}

/// `POST /api/v1/federation/agent/index-diff` — applies signed incremental folder index deltas from an agent.
pub async fn ingest_agent_index_diff(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(batch): Json<AgentIndexDiffBatch>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let _rec = authenticate_agent_bearer(&state, &headers, &batch.agent_device_id).await?;
    let (applied, seq, total_tracked) = {
        let mut mirrors = state.agent_mirrors.write().await;
        let mirror = mirrors.get_mut(&batch.agent_device_id).ok_or_else(|| {
            ApiErrorResponse::not_found(format!(
                "Agent mirror for '{}' not initialized",
                batch.agent_device_id
            ))
        })?;
        let applied = mirror.apply_diff_batch(&batch).map_err(|e| {
            ApiErrorResponse::forbidden(
                "INVALID_AGENT_INDEX_DIFF",
                format!("Agent index diff rejected: {e}"),
            )
        })?;
        (applied, mirror.sequence_no(), mirror.entries().len())
    };

    Ok(Json(json!({
        "accepted": true,
        "applied_deltas": applied,
        "sequence_no": seq,
        "tracked_files": total_tracked,
    })))
}

/// `POST /api/v1/federation/agent/heartbeat` — verifies mutual Ed25519 agent heartbeat & updates endpoint state.
pub async fn ingest_agent_heartbeat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(hb): Json<AgentHeartbeatMessage>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let rec = authenticate_agent_bearer(&state, &headers, &hb.agent_device_id).await?;
    hb.verify(&rec.ed25519_public_hex).map_err(|e| {
        ApiErrorResponse::forbidden(
            "INVALID_AGENT_HEARTBEAT",
            format!("Heartbeat signature verification failed: {e}"),
        )
    })?;

    let now = now_secs();
    if let Ok(mut guard) = state.federated_nodes.write() {
        if let Some(node) = guard.get_mut(&hb.agent_device_id) {
            node.is_online = true;
            node.last_seen_sec = now;
            if let Some(ref ep) = hb.advertise_endpoint {
                node.endpoint_url = ep.trim_end_matches('/').to_string();
            }
        }
    }

    Ok(Json(json!({
        "ok": true,
        "last_seen_sec": now,
        "sequence_no": hb.sequence_no,
        "tracked_file_count": hb.tracked_file_count,
    })))
}

/// `GET /api/v1/federation/agents` (`AuthenticatedSession`) — lists active enrolled StorageAgents.
pub async fn list_enrolled_agents(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
) -> Json<Vec<serde_json::Value>> {
    let agents = state.agent_coordinator.read().await.list_agents();
    let mirrors = state.agent_mirrors.read().await;
    let views = agents
        .into_iter()
        .filter(|a| !a.is_revoked)
        .map(|a| {
            let tracked = mirrors
                .get(&a.agent_device_id)
                .map_or(0, |m| m.entries().len());
            json!({
                "agent_device_id": a.agent_device_id,
                "agent_name": a.agent_name,
                "agent_visual_fingerprint": a.agent_visual_fingerprint,
                "advertise_endpoint": a.advertise_endpoint,
                "transport": a.transport,
                "watched_roots": a.watched_roots,
                "tracked_files": tracked,
                "enrolled_at_sec": a.enrolled_at_sec,
                "last_seen_sec": a.last_seen_sec,
            })
        })
        .collect();
    Json(views)
}

/// `POST /api/v1/federation/agents/{agent_id}/capability-token` (`AuthenticatedSession`) —
/// validates user per-root ACL, verifies target file inside the agent's index mirror,
/// and issues a short-lived (`exp <= 15m`) Ed25519 capability token + optional `umh-relay` fallback.
pub async fn issue_agent_capability_token(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(agent_id): Path<String>,
    Json(req): Json<IssuePeerCapabilityRequest>,
) -> Result<Json<IssuePeerCapabilityResponse>, ApiErrorResponse> {
    if state.root_acls.is_enforced() && !session.is_admin() {
        let direct_perm = state.root_acls.effective_permission(
            &req.root_id,
            session.account_id(),
            session.role(),
        );
        let fed_root_key = format!("fed__{agent_id}__{}", req.root_id);
        let fed_perm = state.root_acls.effective_permission(
            &fed_root_key,
            session.account_id(),
            session.role(),
        );
        if direct_perm < crate::middleware::acl::AclPermission::ReadOnly
            && fed_perm < crate::middleware::acl::AclPermission::ReadOnly
        {
            return Err(ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!(
                    "You do not have read access to agent '{agent_id}' root '{}'",
                    req.root_id
                ),
            ));
        }
    }

    let agent_rec = {
        let coord = state.agent_coordinator.read().await;
        coord
            .get_active_agent(&agent_id)
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!("Active StorageAgent '{agent_id}' not found"))
            })?
            .clone()
    };

    let rel_clean = req.relative_path.trim().trim_start_matches('/').to_string();
    let file_entry = {
        let mirrors = state.agent_mirrors.read().await;
        let mirror = mirrors.get(&agent_id).ok_or_else(|| {
            ApiErrorResponse::not_found(format!("No mirrored file index for agent '{agent_id}'"))
        })?;
        mirror
            .entries()
            .get(&(req.root_id.clone(), rel_clean.clone()))
            .map(|(_, e)| e.clone())
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!(
                    "File '{}/{}' not found on StorageAgent '{agent_id}'",
                    req.root_id, rel_clean
                ))
            })?
    };

    let ttl_secs = req.ttl_secs.unwrap_or(DEFAULT_PEER_CAPABILITY_TTL_SECS);
    if ttl_secs == 0 || ttl_secs > MAX_PEER_CAPABILITY_TTL_SECS {
        return Err(ApiErrorResponse::bad_request(format!(
            "Capability ttl_secs must be between 1 and {MAX_PEER_CAPABILITY_TTL_SECS} seconds (15m max)"
        )));
    }

    let now = now_secs();
    let allow_relay = req.include_relay_fallback.unwrap_or(true);
    let token = PeerStreamCapabilityToken::issue(
        &state.device_keypair,
        agent_id.clone(),
        session.account_id().to_string(),
        session.profile_id().map(ToOwned::to_owned),
        req.root_id.clone(),
        rel_clean,
        file_entry.blake3_hash.clone(),
        file_entry.size_bytes,
        ttl_secs,
        allow_relay,
        now,
    )
    .map_err(|e| ApiErrorResponse::forbidden("CAPABILITY_ISSUE_FAILED", e.to_string()))?;

    let compact_token = token
        .encode_compact()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
    let peer_stream_path = format!("/api/v1/federation/peer-stream?cap={compact_token}");
    let direct_stream_url = agent_rec
        .advertise_endpoint
        .as_deref()
        .map(|ep| format!("{}{}", ep.trim_end_matches('/'), peer_stream_path));

    let relay_cfg = state
        .relay_config
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    let need_relay = allow_relay
        && (relay_cfg.enabled
            || direct_stream_url.is_none()
            || req.include_relay_fallback == Some(true));

    let relay_fallback = if need_relay {
        let mut target_node_bytes = [0u8; 32];
        if let Ok(decoded) = hex::decode(&agent_rec.ed25519_public_hex) {
            if decoded.len() == 32 {
                target_node_bytes.copy_from_slice(&decoded);
            }
        }
        let mut ticket = RelayAdmissionTicket {
            ticket_id: rand::random(),
            hub_id: state.device_keypair.signing_public(),
            client_fingerprint: *blake3::hash(session.account_id().as_bytes()).as_bytes(),
            target_node_id: target_node_bytes,
            max_bandwidth_kbps: 50_000,
            max_duration_sec: ttl_secs.min(u64::from(u32::MAX)) as u32,
            expires_at: now + ttl_secs.min(DEFAULT_MAX_TICKET_TTL_SECS),
            signature: [0u8; 64],
        };
        ticket.sign_with_hub_key(&state.device_keypair);
        Some(PeerRelayFallbackDescriptor {
            ticket,
            target_node_signing_public_hex: agent_rec.ed25519_public_hex.clone(),
            control_addr: relay_cfg.control_addr,
            data_addr: relay_cfg.data_addr,
            peer_stream_path,
        })
    } else {
        None
    };

    Ok(Json(IssuePeerCapabilityResponse {
        token,
        compact_token,
        direct_stream_url,
        relay_fallback,
    }))
}

async fn compute_vfs_file_blake3_hex(
    vfs: &dyn umh_storage::StorageBackend,
    vfs_path: &VfsPath,
    total_size: u64,
) -> Result<String, ApiErrorResponse> {
    const CHUNK_LEN: usize = 64 * 1024;
    let mut hasher = blake3::Hasher::new();
    let mut offset = 0u64;
    while offset < total_size {
        let to_read = (total_size - offset).min(CHUNK_LEN as u64) as usize;
        let bytes = vfs
            .read_range(vfs_path, offset, to_read)
            .await
            .map_err(ApiErrorResponse::from)?;
        if bytes.is_empty() {
            break;
        }
        hasher.update(&bytes);
        offset = offset.saturating_add(bytes.len() as u64);
    }
    Ok(hex::encode(hasher.finalize().as_bytes()))
}

/// `GET /api/v1/federation/peer-stream?cap=<token>` — serves HTTP `200`/`206 Partial Content` directly
/// from the `StorageAgent` after verifying the Hub's Ed25519 capability signature, `<= 15m` TTL,
/// `StorageSandbox` containment, and live on-disk BLAKE3 hash match.
pub async fn serve_peer_capability_stream(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PeerStreamQuery>,
) -> Result<Response, ApiErrorResponse> {
    let raw_cap = query
        .cap
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| {
            headers
                .get("x-umh-capability-token")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .or_else(|| extract_bearer_or_agent_header(&headers))
        .ok_or_else(|| {
            ApiErrorResponse::unauthorized(
                "MISSING_CAPABILITY_TOKEN",
                "Direct peer stream requires ?cap=<token>, X-UMH-Capability-Token, or Bearer capability",
            )
        })?;

    let token = PeerStreamCapabilityToken::decode_compact(&raw_cap)
        .map_err(|e| ApiErrorResponse::forbidden("INVALID_CAPABILITY_TOKEN", e.to_string()))?;

    // Resolve trusted Hub Ed25519 public key (trusted federated Hub OR local Hub keypair in hybrid/loopback).
    let trusted_hub_pub_hex = if token.issuer_hub_id == state.device_id() {
        hex::encode(state.device_keypair.signing_public())
    } else {
        let guard = state
            .trusted_hubs
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        let hub = guard.get(&token.issuer_hub_id).ok_or_else(|| {
            ApiErrorResponse::forbidden(
                "UNTRUSTED_ISSUER_HUB",
                format!(
                    "Capability issuer Hub '{}' is not trusted",
                    token.issuer_hub_id
                ),
            )
        })?;
        if hub.status == FederationPeerStatus::Revoked {
            return Err(ApiErrorResponse::forbidden(
                "TRUSTED_HUB_REVOKED",
                "Capability issuer Hub trust has been revoked",
            ));
        }
        hub.hub_public_key_hex.clone()
    };

    // Enforce physical StorageSandbox / OpenDAL containment & live file BLAKE3 hash pin before serving bytes.
    let (vfs, _root) =
        crate::routes::files::resolve_storage_backend(&state, &token.root_id).await?;
    let vfs_path = VfsPath::new(&token.relative_path).map_err(ApiErrorResponse::from)?;
    let meta = vfs
        .metadata(&vfs_path)
        .await
        .map_err(ApiErrorResponse::from)?;
    let actual_blake3_hex =
        compute_vfs_file_blake3_hex(vfs.as_ref(), &vfs_path, meta.size_bytes).await?;

    token
        .verify_for_stream(
            &trusted_hub_pub_hex,
            &state.device_id(),
            &actual_blake3_hex,
            now_secs(),
        )
        .map_err(|e| {
            ApiErrorResponse::forbidden("CAPABILITY_VERIFICATION_FAILED", e.to_string())
        })?;

    // Validate strict RFC 9110 Range header upfront for deterministic 416 responses on invalid seeks.
    let range_hdr = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    if parse_http_byte_range(range_hdr, meta.size_bytes).is_err() {
        let mut res = (StatusCode::RANGE_NOT_SATISFIABLE, Body::empty()).into_response();
        res.headers_mut()
            .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        if let Ok(cr) = HeaderValue::from_str(&format!("bytes */{}", meta.size_bytes)) {
            res.headers_mut().insert(header::CONTENT_RANGE, cr);
        }
        return Ok(res);
    }

    let mut resp = crate::routes::files::download_file_inner(
        &state,
        &token.root_id,
        &token.relative_path,
        true,
        &headers,
    )
    .await?;

    resp.headers_mut().insert(
        HeaderName::from_static("x-umh-peer-direct"),
        HeaderValue::from_static("true"),
    );
    if let Ok(hv) = HeaderValue::from_str(&token.token_id) {
        resp.headers_mut()
            .insert(HeaderName::from_static("x-umh-capability-id"), hv);
    }
    if let Ok(hv) = HeaderValue::from_str(&actual_blake3_hex) {
        resp.headers_mut()
            .insert(HeaderName::from_static("x-umh-file-blake3"), hv);
    }
    Ok(resp)
}

#[cfg(test)]
mod peer_stream_tests {
    use super::*;
    use axum::body::to_bytes;
    use umh_crypto::identity::DeviceIdentityKeypair;
    use umh_federation::{AgentLocalIndexTracker, AgentWatchedRoot};
    use umh_identity::{AccountRole, AgentEnrollmentRequest};
    use umh_storage::EnrollRootRequest;

    #[tokio::test]
    async fn agent_enrollment_capability_minting_acl_and_direct_byte_range_stream() {
        let hub_kp = DeviceIdentityKeypair::generate();
        let hub_state = AppState::new(crate::config::ApiServerConfig::default(), hub_kp, None);

        let agent_kp = DeviceIdentityKeypair::generate();
        let agent_state = AppState::new(
            crate::config::ApiServerConfig::default(),
            DeviceIdentityKeypair::from_bytes(
                &agent_kp.export_private_keys().0,
                &agent_kp.export_private_keys().1,
            ),
            None,
        );

        // Register trusted Hub on Agent state
        {
            let mut hubs = agent_state.trusted_hubs.write().expect("lock hubs");
            hubs.insert(
                hub_state.device_id(),
                TrustedHubRecord {
                    hub_id: hub_state.device_id(),
                    hub_name: "PrimaryHub".to_string(),
                    hub_public_key_hex: hex::encode(hub_state.device_keypair.signing_public()),
                    hub_endpoint_url: "http://127.0.0.1:8080".to_string(),
                    status: FederationPeerStatus::ConnectedReadOnly,
                    allowed_root_ids: vec!["*".to_string()],
                    established_at_sec: now_secs(),
                    last_sync_sec: now_secs(),
                },
            );
        }

        // Create StorageSandbox-enrolled temp directory on Agent node
        let tmp_dir = std::env::temp_dir().join(format!(
            "umh_peer_stream_test_{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&tmp_dir).expect("mkdir");
        let payload = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        std::fs::write(tmp_dir.join("clip.bin"), payload).expect("write clip");

        let canonical = std::fs::canonicalize(&tmp_dir).expect("canonicalize");
        let enrolled_root = agent_state
            .storage_manager
            .enroll_root(
                EnrollRootRequest {
                    name: "Agent Media".to_string(),
                    path: canonical.display().to_string(),
                    storage_class: None,
                    access_mode: Some(StorageAccessMode::ReadOnly),
                    quota_bytes: None,
                    versioning_enabled: None,
                },
                &agent_state.device_id(),
            )
            .await
            .expect("enroll root");
        let root_id = enrolled_root.root_id.as_str();

        // Configure Hub ACL isolating enrolled agent root to alice only (bob denied)
        hub_state.root_acls.upsert_grant(
            root_id,
            crate::middleware::acl::AclPrincipalType::Account,
            "alice",
            crate::middleware::acl::AclPermission::ReadOnly,
        );

        // 1. Issue pairing ticket & enroll agent
        let ticket = hub_state
            .agent_coordinator
            .write()
            .await
            .issue_pairing_ticket(
                &hub_state.device_keypair,
                "http://127.0.0.1:8080",
                None,
                now_secs(),
            );
        let enroll_req = AgentEnrollmentRequest::build_signed(
            &agent_kp,
            &ticket.pair_code,
            "AgentNode".to_string(),
            Some("http://127.0.0.1:8090".to_string()),
            None,
            Vec::new(),
            now_secs(),
        )
        .expect("enroll req");
        let (_, Json(receipt)) = enroll_storage_agent(State(hub_state.clone()), Json(enroll_req))
            .await
            .expect("agent enrolls");
        assert!(receipt.accepted);

        // 2. Agent scans folder & pushes diff batch + heartbeat to Hub
        let mut tracker = AgentLocalIndexTracker::new(agent_kp.device_id());
        let batch = tracker
            .scan_and_sign_diff(
                &agent_kp,
                &[AgentWatchedRoot {
                    root_id: root_id.to_string(),
                    root_name: "Agent Media".to_string(),
                    local_path: canonical,
                }],
                now_secs(),
            )
            .expect("scan diff");
        let mut auth_headers = HeaderMap::new();
        auth_headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {}", receipt.session_token)).expect("hdr"),
        );
        let _ =
            ingest_agent_index_diff(State(hub_state.clone()), auth_headers.clone(), Json(batch))
                .await
                .expect("diff applied on hub");

        // 3. Denied user (bob) fails ACL check on capability-token minting
        let bob_session = AuthenticatedSession {
            claims: umh_identity::SessionClaims {
                session_id: "sess-bob".to_string(),
                account_id: "bob".to_string(),
                profile_id: None,
                device_id: "dev-bob".to_string(),
                role: AccountRole::StandardUser,
                generation: 1,
                issued_at: now_secs(),
                expires_at: now_secs() + 900,
            },
        };
        let denied = issue_agent_capability_token(
            State(hub_state.clone()),
            bob_session,
            Path(agent_kp.device_id()),
            Json(IssuePeerCapabilityRequest {
                root_id: root_id.to_string(),
                relative_path: "clip.bin".to_string(),
                ttl_secs: Some(300),
                include_relay_fallback: Some(true),
            }),
        )
        .await;
        assert!(denied.is_err());

        // 4. Authorized user (alice) receives <=15m capability + direct URL + relay admission ticket
        let alice_session = AuthenticatedSession {
            claims: umh_identity::SessionClaims {
                session_id: "sess-alice".to_string(),
                account_id: "alice".to_string(),
                profile_id: None,
                device_id: "dev-alice".to_string(),
                role: AccountRole::StandardUser,
                generation: 1,
                issued_at: now_secs(),
                expires_at: now_secs() + 900,
            },
        };
        let Json(cap_resp) = issue_agent_capability_token(
            State(hub_state.clone()),
            alice_session,
            Path(agent_kp.device_id()),
            Json(IssuePeerCapabilityRequest {
                root_id: root_id.to_string(),
                relative_path: "clip.bin".to_string(),
                ttl_secs: Some(300),
                include_relay_fallback: Some(true),
            }),
        )
        .await
        .expect("alice gets capability token");
        assert!(cap_resp.direct_stream_url.as_deref().is_some_and(
            |u| u.starts_with("http://127.0.0.1:8090/api/v1/federation/peer-stream?cap=")
        ));
        assert!(cap_resp.relay_fallback.is_some());

        // 5. Client streams byte range directly from StorageAgent with HTTP 206 Partial Content
        let mut range_hdrs = HeaderMap::new();
        range_hdrs.insert(header::RANGE, HeaderValue::from_static("bytes=10-15"));
        let resp = serve_peer_capability_stream(
            State(agent_state.clone()),
            range_hdrs,
            Query(PeerStreamQuery {
                cap: Some(cap_resp.compact_token.clone()),
            }),
        )
        .await
        .expect("peer stream succeeds");
        assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            resp.headers()
                .get("x-umh-peer-direct")
                .and_then(|v| v.to_str().ok()),
            Some("true")
        );
        let streamed_bytes = to_bytes(resp.into_body(), 1024).await.expect("body");
        assert_eq!(&streamed_bytes[..], b"ABCDEF");

        // 6. On-disk file modification invalidates BLAKE3 hash-pinned capability token (403)
        std::fs::write(
            tmp_dir.join("clip.bin"),
            b"TAMPERED_REPLACEMENT_PAYLOAD_00000000",
        )
        .expect("tamper file");
        let rejected = serve_peer_capability_stream(
            State(agent_state),
            HeaderMap::new(),
            Query(PeerStreamQuery {
                cap: Some(cap_resp.compact_token),
            }),
        )
        .await;
        assert!(rejected.is_err());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
