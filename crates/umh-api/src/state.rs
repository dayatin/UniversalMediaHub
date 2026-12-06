//! Shared application state for Axum API handlers (`FR-HOST-001`, `ADR-001`).

#![forbid(unsafe_code)]

use crate::config::{ApiServerConfig, NodeRole};
use crate::ws::CastSessionStatePayload;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Instant;
use tokio::sync::{Mutex as AsyncMutex, RwLock as AsyncRwLock};
use umh_ai::engine::AiManager;
use umh_crypto::{
    audit::AuditChainBuilder, identity::DeviceIdentityKeypair, pairing::PairingSessionManager,
};
use umh_identity::{AccountManager, BootstrapManager, EnrolledDeviceManager, SessionTokenManager};
use umh_media::{MediaCatalog, ScannerProgress, WatchHistoryManager};
use umh_storage::{db::SqliteDb, StorageStudioManager, UploadManager};
use umh_streaming::{
    hwaccel::{HwAccelCapabilities, HwAccelDetector},
    scratch::ScratchManager,
    session::StreamingSessionManager,
    supervisor::TranscodeProcessGuard,
};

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
    /// LAN Cast / Smart TV / DLNA discovery registry (`FR-NET-003`, `FR-CAST-001`).
    pub cast_discovery: Arc<umh_networking::CastDiscoveryService>,
    /// Active remote Cast playback sessions keyed by `cast_session_id` (`FR-CAST-002`).
    pub cast_sessions: Arc<AsyncRwLock<HashMap<String, CastSessionStatePayload>>>,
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

        Self {
            config,
            start_time: Instant::now(),
            device_keypair: Arc::new(device_keypair),
            db: db.map(Arc::new),
            streaming_sessions: Arc::new(StreamingSessionManager::with_default_limits()),
            ai_manager: None,
            account_manager: Arc::new(AccountManager::new()),
            session_token_manager: Arc::new(SessionTokenManager::new()),
            bootstrap_manager: Arc::new(BootstrapManager::new()),
            storage_manager: Arc::new(storage_manager),
            media_catalog: Arc::new(RwLock::new(MediaCatalog::new())),
            watch_history: Arc::new(WatchHistoryManager::new()),
            scanner_progress: Arc::new(RwLock::new(ScannerProgress::default())),
            scratch_manager: Arc::new(ScratchManager::with_default_limits()),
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
            cast_discovery: Arc::new(umh_networking::CastDiscoveryService::new()),
            cast_sessions: Arc::new(AsyncRwLock::new(HashMap::new())),
        }
    }

    /// Attaches an initialized AI manager to the application state.
    pub fn with_ai_manager(mut self, ai_manager: AiManager) -> Self {
        self.ai_manager = Some(Arc::new(ai_manager));
        self
    }

    /// Configures the session token manager with a persistent 256-bit HMAC-BLAKE3 signing key.
    pub fn with_session_signing_key(mut self, signing_key: [u8; 32]) -> Self {
        self.session_token_manager = Arc::new(SessionTokenManager::with_key(signing_key));
        self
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
}
