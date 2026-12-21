//! Shared application state for Axum API handlers (`FR-HOST-001`, `ADR-001`).

#![forbid(unsafe_code)]

use crate::config::{ApiServerConfig, NodeRole};
use crate::middleware::{acl::RootAclStore, rate_limit::SlidingWindowRateLimiter};
use crate::ws::CastSessionStatePayload;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Instant;
use tokio::sync::{Mutex as AsyncMutex, RwLock as AsyncRwLock};
use umh_ai::{engine::AiManager, governor::AiResourceGovernor};
use umh_crypto::{
    audit::AuditChainBuilder, identity::DeviceIdentityKeypair, pairing::PairingSessionManager,
};
use umh_identity::{AccountManager, BootstrapManager, EnrolledDeviceManager, SessionTokenManager};
use umh_media::{MediaCatalog, ScannerProgress, WatchHistoryManager};
use umh_storage::{db::SqliteDb, StorageStudioManager, UploadManager};
use umh_streaming::{
    cache::{SegmentCacheConfig, TranscodeSegmentCache},
    hwaccel::{HwAccelCapabilities, HwAccelDetector},
    scratch::ScratchManager,
    session::StreamingSessionManager,
    supervisor::TranscodeProcessGuard,
};

/// Thread-safe per-profile custom media tag map keyed by `(profile_id, entity_id)`.
pub type UserTagStore = Arc<RwLock<HashMap<(String, String), Vec<String>>>>;

/// Live background local-AI worker progress snapshot (`Subphase 4.2.1`).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct AiWorkerStatus {
    /// Whether background photo AI indexing is currently active.
    pub is_indexing: bool,
    /// Pending photos remaining in queue.
    pub queue_depth: usize,
    /// Photos analyzed and stored in the current or last job.
    pub processed_photos: usize,
    /// Photos skipped because already indexed cleanly.
    pub skipped_photos: usize,
    /// Total tasks yielded due to active video playback.
    pub preempted_count: usize,
    /// Last engine mode executed (`local-vision` or `onnx+vision`).
    pub last_engine_mode: String,
    /// Optional last error string if a photo decode failed.
    pub last_error: Option<String>,
}

/// Thread-safe application state shared across Axum request handlers via Axum's `State` extractor.
#[derive(Clone)]
pub struct AppState {
    /// Server configuration and parameters.
    pub config: ApiServerConfig,
    /// Host service boot timestamp for uptime calculation.
    pub start_time: Instant,
    /// Cryptographic device identity keypair.
    pub device_keypair: Arc<DeviceIdentityKeypair>,
    /// SQLite dual-pool database connection engine if initialized.
    pub db: Option<Arc<SqliteDb>>,
    /// Streaming session manager tracking active playback sessions and transcode concurrency.
    pub streaming_sessions: Arc<StreamingSessionManager>,
    /// Local AI manager governing search embeddings, whisper, and marker detection.
    pub ai_manager: Option<Arc<AiManager>>,
    /// AI resource governor coordinating memory/CPU limits and playback yielding (`Subphase 4.2.1`).
    pub ai_governor: Arc<AiResourceGovernor>,
    /// Live local AI photo indexing worker telemetry (`Subphase 4.2.1`).
    pub ai_worker_status: Arc<RwLock<AiWorkerStatus>>,
    /// Identity and account manager (`FR-IAM-001`, `FR-IAM-002`).
    pub account_manager: Arc<AccountManager>,
    /// Session token manager with instant revocation (`FR-IAM-009`, `NFR-SEC-003`).
    pub session_token_manager: Arc<SessionTokenManager>,
    /// First-run bootstrap manager for zero-cloud setup (`FR-IAM-001`).
    pub bootstrap_manager: Arc<BootstrapManager>,
    /// Storage Studio volume manager (`FR-STR-001`, `FR-STR-002`).
    pub storage_manager: Arc<StorageStudioManager>,
    /// Unified media catalog repository (`FR-MED-001`, `FR-MED-005`).
    pub media_catalog: Arc<RwLock<MediaCatalog>>,
    /// Resumable playback watch history and Next Up engine (`FR-MED-007`, `FR-MED-008`).
    pub watch_history: Arc<WatchHistoryManager>,
    /// Incremental media scanner telemetry and progress state (`FR-MED-001`, `FR-MED-005`).
    pub scanner_progress: Arc<RwLock<ScannerProgress>>,
    /// Ephemeral transcode scratch disk quota supervisor (`NFR-RES-004`, `FR-STM-005`).
    pub scratch_manager: Arc<ScratchManager>,
    /// Bounded LRU transcode segment cache (`Subphase 3.1.2`, `UMH_TRANSCODE_CACHE_MB`).
    pub segment_cache: Arc<TranscodeSegmentCache>,
    /// Count of automatic GPU-to-CPU (`libx264`) transcode failovers triggered by watchdog.
    pub gpu_fallback_count: Arc<AtomicU64>,
    /// Active chunked upload staging registry (`FR-FIL-004`).
    pub upload_manager: Arc<UploadManager>,
    /// Zero-trust pairing protocol session manager (`FR-IAM-005`, `FR-IAM-006`).
    pub pairing_manager: Arc<PairingSessionManager>,
    /// Enrolled device lifecycle and authorization manager (`FR-IAM-004`, `FR-IAM-006`).
    pub device_manager: Arc<EnrolledDeviceManager>,
    /// Real-time WebSocket hub and broadcast event bus (`FR-HOST-002`, `ADR-011`).
    pub ws_hub: Arc<crate::ws::WsHub>,
    /// Tamper-evident cryptographic BLAKE3 audit log chain (`FR-IAM-010`, `ADR-012`).
    pub audit_chain: Arc<RwLock<AuditChainBuilder>>,
    /// Storage governance coordinator: bit-rot scrubber, dedup, tiering, health (`FR-STR-001`, `FR-STR-007`).
    pub storage_governance: Arc<umh_storage::governance::StorageGovernanceCoordinator>,
    /// Central system administration and diagnostics coordinator (`FR-ADM-001`, `FR-HOST-002`, `FR-HOST-003`).
    pub diagnostics: Arc<umh_core::diagnostics::DiagnosticsCoordinator>,
    /// Active FFmpeg HLS remux/transcode workers keyed by streaming session ID.
    pub hls_processes: Arc<AsyncMutex<HashMap<String, TranscodeProcessGuard>>>,
    /// Upload session ownership tracking (`upload_id` -> `account_id`).
    pub upload_owners: Arc<RwLock<HashMap<String, String>>>,
    /// Probed host hardware video acceleration capabilities (`FR-STM-004`, `NFR-RES-003`).
    pub hwaccel_capabilities: Arc<RwLock<HwAccelCapabilities>>,
    /// Incremental media scanner modification timestamps (`canonical_file_path` -> `mtime_epoch_secs`).
    pub scanned_file_mtimes: Arc<RwLock<HashMap<String, u64>>>,
    /// Per-profile favorited media items keyed by `(profile_id, media_id)` -> RFC 3339 timestamp.
    pub favorites: Arc<RwLock<HashMap<(String, String), String>>>,
    /// Per-profile custom media tags keyed by `(profile_id, entity_id)` -> normalized tags.
    pub user_tags: UserTagStore,
    /// LAN Cast / Smart TV / DLNA discovery registry (`FR-NET-003`, `FR-CAST-001`).
    pub cast_discovery: Arc<umh_networking::CastDiscoveryService>,
    /// Active remote Cast playback sessions keyed by `cast_session_id` (`FR-CAST-002`).
    pub cast_sessions: Arc<AsyncRwLock<HashMap<String, CastSessionStatePayload>>>,
    /// Sliding-window rate limiter protecting auth and pairing endpoints (`NFR-SEC-001`).
    pub rate_limiter: SlidingWindowRateLimiter,
    /// Per-root and per-library ACL grant store (`Subphase 1.2.2`, `FR-IAM-008`).
    pub root_acls: RootAclStore,
    /// Optional explicit artwork cache directory override (primarily for isolated tests).
    pub artwork_cache_dir: Option<PathBuf>,
    /// Cached per-root storage analytics breakdown & duplicate index (`Subphase 5.1.1`).
    pub storage_analytics_cache: Arc<crate::routes::analytics::StorageAnalyticsCache>,
    /// Active & historical share links keyed by token (`Subphase 5.1.2`).
    pub share_links: Arc<RwLock<HashMap<String, crate::routes::shares::ShareLinkRecord>>>,
    /// Global administrator toggle governing public share endpoints (`Subphase 5.1.2`).
    pub public_shares_enabled: Arc<AtomicBool>,
    /// Server-side secret key signing temporary password unlock tickets (`Subphase 5.1.2`).
    pub share_ticket_secret: [u8; 32],
    /// Multi-node mutual cryptographic federation manager (`Subphase 5.2.1`).
    pub federation_manager: Arc<umh_federation::FederationManager>,
    /// Enrolled remote `StorageNode`s managed by this Primary Hub (`Subphase 5.2.1`).
    pub federated_nodes:
        Arc<RwLock<HashMap<String, crate::routes::federation::FederatedNodeRecord>>>,
    /// Trusted Primary Hubs authorized to query/stream from this `StorageNode` (`Subphase 5.2.1`).
    pub trusted_hubs: Arc<RwLock<HashMap<String, crate::routes::federation::TrustedHubRecord>>>,
    /// Unified projected remote roots, catalog items, and HLS session routes (`Subphase 5.2.1`).
    pub federated_catalog: Arc<RwLock<crate::routes::federation::FederatedCatalogProjection>>,
    /// Anti-replay nonce cache for inbound Ed25519 signed federation requests (`Subphase 5.2.1`).
    pub federation_nonce_cache: crate::routes::federation_proxy::FederationNonceCache,
    /// Pending single-use invitation IDs issued by this Hub (`invitation_id -> expires_at_sec`).
    pub issued_federation_invitations: Arc<RwLock<HashMap<String, u64>>>,
    /// Active node enrollment secret (`pair_token`) allowing authorized Hub pairing (`Subphase 5.2.1`).
    pub federation_pair_token: Arc<RwLock<Option<String>>>,
    /// Friendly display name advertised by this node in federation metadata.
    pub federation_node_name: Arc<RwLock<String>>,
    /// Public/LAN base endpoint URL advertised by this node in federation invitations.
    pub federation_advertise_url: Arc<RwLock<String>>,
    /// Live telemetry reported by the outbound `umh-relay` tunnel dialer (`Subphase 5.2.2`).
    pub relay_telemetry: Arc<umh_networking::relay::HostRelayTunnelTelemetry>,
    /// Telemetry counters for HTTP requests, security events, backups, and OTLP (`Subphase 7.2.1`).
    pub telemetry: Arc<crate::telemetry::TelemetryCounters>,
    /// Persistent host data directory containing `umh.db` and `identity.seed` (`Subphase 7.2.1`).
    pub data_dir: PathBuf,
    /// Relay configuration and endpoints.
    /// Configured `UMH_RELAY_URL` control/data endpoints tracked for API & UI diagnostics.
    pub relay_config: Arc<RwLock<crate::routes::relay::RelayTunnelEndpointConfig>>,
    /// Short-lived 5-minute single-use Quick-Connect codes for zero-password TV/mobile pairing.
    pub quick_connect_codes:
        Arc<RwLock<HashMap<String, crate::routes::pairing::QuickConnectCodeRecord>>>,
    /// Dynamic CORS origins (initialized from config + persisted `remote_access.json` Cloudflare/Web origins).
    pub allowed_web_origins: Arc<RwLock<Vec<String>>>,
    /// Single-use `XXXX-XXXX` StorageAgent enrollment coordinator (`Subphase 3.1.1`/`3.1.2`).
    pub agent_coordinator: Arc<AsyncRwLock<umh_identity::AgentEnrollmentCoordinator>>,
    /// Verified Hub-side incremental file mirrors for enrolled `StorageAgent`s (`Subphase 3.1.1`/`3.1.2`).
    pub agent_mirrors: Arc<AsyncRwLock<HashMap<String, umh_federation::AgentHubIndexMirror>>>,
    /// Unified Connectivity Fabric transport manager & diagnostics store (`Subphase 2.1.3`).
    pub transport_manager: Arc<umh_networking::TransportManager>,
}

impl AppState {
    /// Constructs a new application state container.
    pub fn new(
        config: ApiServerConfig,
        device_keypair: DeviceIdentityKeypair,
        db: Option<SqliteDb>,
    ) -> Self {
        let storage_manager = if let Some(ref d) = db {
            StorageStudioManager::new().with_db(d.clone())
        } else {
            StorageStudioManager::new()
        };

        let host_id = hex::encode(device_keypair.signing_public());
        let audit_chain = Arc::new(RwLock::new(AuditChainBuilder::new(host_id)));
        let diagnostics = Arc::new(umh_core::diagnostics::DiagnosticsCoordinator::new(
            device_keypair.device_id(),
        ));

        let scratch_manager = Arc::new(ScratchManager::with_default_limits());
        let segment_cache = Arc::new(TranscodeSegmentCache::new(
            SegmentCacheConfig::from_scratch_root(scratch_manager.scratch_root()),
        ));

        let (sig_raw, _) = device_keypair.export_private_keys();
        let fed_signing_key = ed25519_dalek::SigningKey::from_bytes(&sig_raw);
        let default_node_name = format!(
            "{} ({})",
            config.node_role.as_str(),
            &device_keypair.device_id()[..8]
        );
        let default_advertise_url = if config.bind_addr.starts_with("0.0.0.0:") {
            config
                .bind_addr
                .replacen("0.0.0.0:", "http://127.0.0.1:", 1)
        } else {
            format!("http://{}", config.bind_addr)
        };
        let federation_manager = Arc::new(umh_federation::FederationManager::new(
            fed_signing_key,
            device_keypair.device_id(),
            default_node_name.clone(),
            default_advertise_url.clone(),
        ));

        let initial_cors = config.cors_allowed_origins.clone();
        Self {
            config,
            start_time: Instant::now(),
            device_keypair: Arc::new(device_keypair),
            db: db.map(Arc::new),
            streaming_sessions: Arc::new(StreamingSessionManager::with_default_limits()),
            ai_manager: None,
            ai_governor: Arc::new(AiResourceGovernor::default()),
            ai_worker_status: Arc::new(RwLock::new(AiWorkerStatus::default())),
            account_manager: Arc::new(AccountManager::new()),
            session_token_manager: Arc::new(SessionTokenManager::new()),
            bootstrap_manager: Arc::new(BootstrapManager::new()),
            storage_manager: Arc::new(storage_manager),
            media_catalog: Arc::new(RwLock::new(MediaCatalog::new())),
            watch_history: Arc::new(WatchHistoryManager::new()),
            scanner_progress: Arc::new(RwLock::new(ScannerProgress::default())),
            scratch_manager,
            segment_cache,
            gpu_fallback_count: Arc::new(AtomicU64::new(0)),
            upload_manager: Arc::new(UploadManager::new()),
            pairing_manager: Arc::new(PairingSessionManager::new()),
            device_manager: Arc::new(EnrolledDeviceManager::new()),
            ws_hub: Arc::new(crate::ws::WsHub::default()),
            audit_chain,
            storage_governance: Arc::new(
                umh_storage::governance::StorageGovernanceCoordinator::default(),
            ),
            diagnostics,
            hls_processes: Arc::new(AsyncMutex::new(HashMap::new())),
            upload_owners: Arc::new(RwLock::new(HashMap::new())),
            hwaccel_capabilities: Arc::new(RwLock::new(HwAccelCapabilities::cpu_only())),
            scanned_file_mtimes: Arc::new(RwLock::new(HashMap::new())),
            favorites: Arc::new(RwLock::new(HashMap::new())),
            user_tags: Arc::new(RwLock::new(HashMap::new())),
            cast_discovery: Arc::new(umh_networking::CastDiscoveryService::new()),
            cast_sessions: Arc::new(AsyncRwLock::new(HashMap::new())),
            rate_limiter: SlidingWindowRateLimiter::new(),
            root_acls: RootAclStore::new(),
            artwork_cache_dir: None,
            storage_analytics_cache: Arc::new(
                crate::routes::analytics::StorageAnalyticsCache::new(),
            ),
            share_links: Arc::new(RwLock::new(HashMap::new())),
            public_shares_enabled: Arc::new(AtomicBool::new(true)),
            share_ticket_secret: rand::random(),
            federation_manager,
            federated_nodes: Arc::new(RwLock::new(HashMap::new())),
            trusted_hubs: Arc::new(RwLock::new(HashMap::new())),
            federated_catalog: Arc::new(RwLock::new(
                crate::routes::federation::FederatedCatalogProjection::default(),
            )),
            federation_nonce_cache: crate::routes::federation_proxy::FederationNonceCache::default(
            ),
            issued_federation_invitations: Arc::new(RwLock::new(HashMap::new())),
            federation_pair_token: Arc::new(RwLock::new(None)),
            federation_node_name: Arc::new(RwLock::new(default_node_name)),
            federation_advertise_url: Arc::new(RwLock::new(default_advertise_url)),
            relay_telemetry: umh_networking::relay::HostRelayTunnelTelemetry::new(),
            telemetry: crate::telemetry::TelemetryCounters::new(),
            data_dir: std::env::var("UMH_DATA_DIR")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("data").join("host")),
            relay_config: Arc::new(RwLock::new(
                crate::routes::relay::RelayTunnelEndpointConfig::default(),
            )),
            quick_connect_codes: Arc::new(RwLock::new(HashMap::new())),
            allowed_web_origins: Arc::new(RwLock::new(initial_cors)),
            agent_coordinator: Arc::new(AsyncRwLock::new(
                umh_identity::AgentEnrollmentCoordinator::new(),
            )),
            agent_mirrors: Arc::new(AsyncRwLock::new(HashMap::new())),
            transport_manager: Arc::new(umh_networking::TransportManager::new(
                umh_networking::TransportManagerConfig::default(),
            )),
        }
    }

    /// Configures relay tunnel endpoints shown by `/api/v1/relay/status` (`Subphase 5.2.2`).
    pub fn configure_relay_tunnel(
        &self,
        relay_url: impl Into<String>,
        control_addr: impl Into<String>,
        data_addr: impl Into<String>,
    ) {
        if let Ok(mut guard) = self.relay_config.write() {
            *guard = crate::routes::relay::RelayTunnelEndpointConfig {
                enabled: true,
                relay_url: Some(relay_url.into()),
                control_addr: Some(control_addr.into()),
                data_addr: Some(data_addr.into()),
            };
        }
    }

    /// Attaches an initialized AI manager to the application state.
    pub fn with_ai_manager(mut self, ai_manager: AiManager) -> Self {
        let cfg = ai_manager.config().clone();
        self.ai_governor = Arc::new(AiResourceGovernor::new(
            cfg.max_memory_mb,
            cfg.yield_to_playback,
        ));
        self.ai_manager = Some(Arc::new(ai_manager));
        self
    }

    /// Initializes local-only AI when `UMH_ENABLE_LOCAL_AI=1`; otherwise guarantees 0 MB AI RAM overhead.
    pub fn with_local_ai_from_env(mut self) -> Self {
        let enabled = std::env::var("UMH_ENABLE_LOCAL_AI")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);
        if !enabled {
            return self;
        }
        let model_dir = std::env::var("UMH_AI_MODEL_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("data").join("models"));
        let mut cfg = umh_ai::AiConfig::local_only(model_dir);
        if let Some(mb) = std::env::var("UMH_AI_MAX_MEMORY_MB")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
        {
            cfg.max_memory_mb = mb.clamp(64, 1536);
        }
        if let Some(threads) = std::env::var("UMH_AI_THREADS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
        {
            let max_cores = std::thread::available_parallelism()
                .map(|n| n.get() / 2)
                .unwrap_or(2)
                .max(1);
            cfg.max_cpu_threads = threads.clamp(1, max_cores);
        }
        let consent = Arc::new(umh_ai::PrivacyConsentGate::new());
        if let Ok(local) = umh_ai::LocalAiEngine::new(cfg.clone()) {
            let mgr = AiManager::with_engine(cfg.clone(), consent, Arc::new(local));
            self.ai_governor = Arc::new(AiResourceGovernor::new(
                cfg.max_memory_mb,
                cfg.yield_to_playback,
            ));
            self.ai_manager = Some(Arc::new(mgr));
        }
        self
    }

    /// Configures the session token manager with a persistent 256-bit HMAC-BLAKE3 signing key.
    pub fn with_session_signing_key(mut self, signing_key: [u8; 32]) -> Self {
        self.session_token_manager = Arc::new(SessionTokenManager::with_key(signing_key));
        self.share_ticket_secret =
            umh_crypto::hash::derive_key("umh:share:unlock-ticket-v1", &signing_key);
        self
    }

    /// Configures an isolated or custom LRU transcode segment cache (e.g. for bounded benchmarks).
    pub fn with_segment_cache(mut self, cache: Arc<TranscodeSegmentCache>) -> Self {
        self.segment_cache = cache;
        self
    }

    /// Configures an explicit on-disk host data directory (`umh.db`, `identity.seed`, backups).
    pub fn with_data_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.data_dir = dir.into();
        crate::routes::remote_access::apply_saved_settings_to_state(&self);
        self
    }

    /// Resolves the canonical Hub base URL used in QR links, client onboarding, and federation.
    pub fn resolve_canonical_hub_url(&self) -> String {
        if let Ok(env_url) = std::env::var("UMH_PUBLIC_URL") {
            let trimmed = env_url.trim().trim_end_matches('/');
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if let Some(saved) = crate::routes::remote_access::load_settings(&self.data_dir) {
            if let Some(url) = saved.public_url {
                let trimmed = url.trim().trim_end_matches('/');
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
        self.federation_advertise_url
            .read()
            .map(|g| g.trim_end_matches('/').to_string())
            .unwrap_or_else(|_| "http://127.0.0.1:8080".to_string())
    }

    /// Configures an explicit on-disk directory for cached poster/backdrop artwork.
    pub fn with_artwork_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.artwork_cache_dir = Some(dir.into());
        self
    }

    /// Directory caching local/sidecar and opt-in TMDb poster/backdrop artwork (`data/artwork/`).
    pub fn artwork_dir(&self) -> PathBuf {
        if let Some(ref dir) = self.artwork_cache_dir {
            return dir.clone();
        }
        std::env::var("UMH_ARTWORK_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("data").join("artwork"))
    }

    /// Returns cumulative count of automatic GPU->CPU (`libx264`) fallback events.
    pub fn gpu_fallback_total(&self) -> u64 {
        self.gpu_fallback_count.load(Ordering::Relaxed)
    }

    /// Creates an in-memory application state for automated testing.
    pub fn test_state() -> Self {
        let keypair = DeviceIdentityKeypair::generate();
        let config = ApiServerConfig::test_config();
        let mut state = Self::new(config, keypair, None);
        state.account_manager = Arc::new(AccountManager::fast_test());
        state
    }

    /// Elapsed time in seconds since the API server was initialized.
    pub fn uptime_secs(&self) -> u64 {
        self.start_time.elapsed().as_secs()
    }

    /// Canonical hex-encoded device ID derived from public identity key.
    pub fn device_id(&self) -> String {
        self.device_keypair.device_id()
    }

    /// Human-friendly visual device fingerprint (e.g. `UMH-DEV-XXXX-XXXX-XXXX`).
    pub fn visual_fingerprint(&self) -> String {
        self.device_keypair.visual_fingerprint()
    }

    /// Returns the operating role of this node.
    pub fn node_role(&self) -> NodeRole {
        self.config.node_role
    }

    /// Probes host GPU video encoders via `HwAccelDetector` and tunes transcode concurrency bounds.
    pub async fn probe_hardware_acceleration(&self, ffmpeg_path: &Path) -> HwAccelCapabilities {
        let caps = HwAccelDetector::new().detect(ffmpeg_path).await;
        if let Ok(mut guard) = self.hwaccel_capabilities.write() {
            *guard = caps.clone();
        }
        self.streaming_sessions
            .set_max_concurrent_transcodes(caps.max_concurrency);
        caps
    }

    /// Returns a snapshot of detected hardware acceleration capabilities.
    pub fn get_hwaccel_capabilities(&self) -> HwAccelCapabilities {
        self.hwaccel_capabilities
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_else(|_| HwAccelCapabilities::cpu_only())
    }

    /// Whether the SQLite database connection is established.
    pub fn is_db_connected(&self) -> bool {
        self.db.is_some()
    }

    /// Hydrates persisted share links and global public-sharing policy from SQLite (`Subphase 5.1.2`).
    pub async fn hydrate_shares_from_db(&self) -> Result<usize, umh_core::error::UMHError> {
        let Some(ref db) = self.db else {
            return Ok(0);
        };
        let repo = umh_storage::ShareLinksRepository::new(db.as_ref().clone());
        let enabled = repo.get_public_shares_enabled().await?;
        self.public_shares_enabled.store(enabled, Ordering::Relaxed);
        let persisted = repo.list_all().await?;
        let count = persisted.len();
        if let Ok(mut guard) = self.share_links.write() {
            guard.clear();
            for row in persisted {
                let rec = crate::routes::shares::ShareLinkRecord::from_persisted(row);
                guard.insert(rec.token.clone(), rec);
            }
        }
        Ok(count)
    }

    /// Configures node display name, advertised URL, and optional static pair token for federation (`Subphase 5.2.1`).
    pub fn configure_federation(
        &self,
        node_name: Option<String>,
        advertise_url: Option<String>,
        pair_token: Option<String>,
    ) {
        if let Some(name) = node_name.filter(|s| !s.trim().is_empty()) {
            if let Ok(mut guard) = self.federation_node_name.write() {
                *guard = name.trim().to_string();
            }
        }
        if let Some(url) = advertise_url.filter(|s| !s.trim().is_empty()) {
            if let Ok(mut guard) = self.federation_advertise_url.write() {
                *guard = url.trim().trim_end_matches('/').to_string();
            }
        }
        if let Some(tok) = pair_token.filter(|s| !s.trim().is_empty()) {
            if let Ok(mut guard) = self.federation_pair_token.write() {
                *guard = Some(tok.trim().to_string());
            }
        }
    }

    /// Hydrates paired federation nodes and trusted Primary Hubs from SQLite on boot (`Subphase 5.2.1`).
    pub async fn hydrate_federation_from_db(
        &self,
    ) -> Result<(usize, usize), umh_core::error::UMHError> {
        let Some(ref db) = self.db else {
            return Ok((0, 0));
        };
        let repo = umh_storage::FederationRepository::new(db.as_ref().clone());
        let persisted_nodes = repo.list_nodes().await?;
        let persisted_hubs = repo.list_trusted_hubs().await?;
        let n_count = persisted_nodes.len();
        let h_count = persisted_hubs.len();

        if let Ok(mut guard) = self.federated_nodes.write() {
            guard.clear();
            for row in persisted_nodes {
                let status = match row.status.as_str() {
                    "revoked" => umh_federation::FederationPeerStatus::Revoked,
                    "pending_verification" => {
                        umh_federation::FederationPeerStatus::PendingVerification
                    }
                    _ => umh_federation::FederationPeerStatus::ConnectedReadOnly,
                };
                let shared_roots: Vec<crate::routes::federation::FederatedRootDescriptor> =
                    serde_json::from_str(&row.shared_roots_json).unwrap_or_default();
                let last_catalog: Option<crate::routes::federation::FederatedNodeCatalogPayload> =
                    row.last_catalog_json
                        .as_deref()
                        .and_then(|s| serde_json::from_str(s).ok());
                let lib_ids: Vec<String> = shared_roots.iter().map(|r| r.root_id.clone()).collect();

                let _ = self
                    .federation_manager
                    .hydrate_peer(umh_federation::FederatedPeerRecord {
                        peer_hub_id: row.node_id.clone(),
                        peer_name: row.node_name.clone(),
                        public_key: row.public_key_hex.clone(),
                        endpoint_url: row.endpoint_url.clone(),
                        status,
                        shared_libraries: lib_ids,
                        established_at_sec: row.established_at_sec.max(0) as u64,
                        last_seen_sec: row.last_seen_sec.max(0) as u64,
                    });
                if let Some(ref cat) = last_catalog {
                    let _ = self.federation_manager.ingest_catalog_snapshot(
                        cat.snapshot.clone(),
                        row.last_seen_sec.max(0) as u64,
                    );
                }

                guard.insert(
                    row.node_id.clone(),
                    crate::routes::federation::FederatedNodeRecord {
                        node_id: row.node_id,
                        node_name: row.node_name,
                        node_role: row.node_role,
                        public_key_hex: row.public_key_hex,
                        endpoint_url: row.endpoint_url,
                        status,
                        is_online: false, // verified on initial sync cycle
                        latency_ms: None,
                        established_at_sec: row.established_at_sec.max(0) as u64,
                        last_seen_sec: row.last_seen_sec.max(0) as u64,
                        last_sync_error: row.last_sync_error,
                        shared_roots,
                        last_catalog,
                    },
                );
            }
        }

        if let Ok(mut guard) = self.trusted_hubs.write() {
            guard.clear();
            for h in persisted_hubs {
                let status = match h.status.as_str() {
                    "revoked" => umh_federation::FederationPeerStatus::Revoked,
                    _ => umh_federation::FederationPeerStatus::ConnectedReadOnly,
                };
                let allowed_root_ids: Vec<String> = serde_json::from_str(&h.allowed_root_ids_json)
                    .unwrap_or_else(|_| vec!["*".to_string()]);
                guard.insert(
                    h.hub_id.clone(),
                    crate::routes::federation::TrustedHubRecord {
                        hub_id: h.hub_id,
                        hub_name: h.hub_name,
                        hub_public_key_hex: h.hub_public_key_hex,
                        hub_endpoint_url: h.hub_endpoint_url,
                        status,
                        allowed_root_ids,
                        established_at_sec: h.established_at_sec.max(0) as u64,
                        last_sync_sec: h.last_sync_sec.max(0) as u64,
                    },
                );
            }
        }

        crate::routes::federation::rebuild_federated_projection(self);
        Ok((n_count, h_count))
    }
}
