//! Real-time WebSocket event models and payload schemas (`FR-HOST-002`, `FR-STR-002`, `FR-MED-007`, `FR-STM-007`, `FR-NET-007`, `ADR-011`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use umh_identity::AccountRole;

fn current_timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Host system resource telemetry payload (`FR-HOST-002`, `NFR-RES-001`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SystemTelemetryPayload {
    /// Host CPU utilization percentage (0.0 to 100.0).
    pub cpu_usage_pct: f64,
    /// Host physical RAM used in megabytes.
    pub memory_used_mb: u64,
    /// Total host physical RAM in megabytes.
    pub memory_total_mb: u64,
    /// Count of active media streaming sessions.
    pub active_streaming_sessions: usize,
    /// Count of active concurrent WebSocket clients.
    pub active_ws_connections: usize,
    /// System uptime in seconds.
    pub uptime_secs: u64,
}

/// Storage Studio root status change and capacity payload (`FR-STR-002`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StorageStatusPayload {
    /// Storage root identifier.
    pub root_id: String,
    /// Human-friendly storage root name.
    pub root_name: String,
    /// 7-state lifecycle status (Active, Syncing, Degraded, Suspended, Offline, ReadOnlyLocked, Revoked).
    pub status: String,
    /// Used storage in bytes.
    pub used_bytes: u64,
    /// Free available storage in bytes.
    pub available_bytes: u64,
    /// Storage usage percentage (0.0 to 100.0).
    pub usage_percentage: f64,
}

/// Media Library background scanner progress payload (`FR-MED-001`, `FR-MED-004`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScannerProgressPayload {
    /// Active media domain ("movies", "series", "music", "photos").
    pub domain: String,
    /// Current scanner phase ("Discovering", "Probing", "Indexing", "Idle").
    pub phase: String,
    /// Count of items processed so far.
    pub items_scanned: usize,
    /// Estimated total items to scan.
    pub total_items: usize,
    /// Progress completion percentage (0.0 to 100.0).
    pub progress_pct: f64,
    /// Current path being inspected.
    pub current_path: Option<String>,
}

/// Real-time playback heartbeat and position synchronization payload (`FR-MED-007`, `FR-STM-007`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlaybackHeartbeatPayload {
    /// Active streaming session ID.
    pub session_id: String,
    /// Account ID owning the playback.
    pub account_id: String,
    /// Media item ID.
    pub media_id: String,
    /// Current playback offset in seconds.
    pub position_secs: f64,
    /// Total media duration in seconds.
    pub duration_secs: f64,
    /// Playback state ("InProgress", "Completed", "Paused").
    pub state: String,
}

/// Real-time per-profile watch progress delta broadcast for "Continue Watching" sync (`Subphase 4.2.3`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WatchProgressDeltaPayload {
    /// Optional owning account ID (used to verify default-profile ownership without sub-profile ID).
    pub account_id: Option<String>,
    /// User profile identifier receiving the synchronized progress update.
    pub profile_id: String,
    /// Target media item identifier (movie or episode ID).
    pub media_id: String,
    /// Current playback offset in seconds.
    pub position_secs: u32,
    /// Total duration of media item in seconds.
    pub duration_secs: u32,
    /// Watched ratio in `[0.0, 1.0]`.
    pub progress_ratio: f32,
    /// Calculated playback state (`"Unplayed"`, `"InProgress"`, `"Completed"`).
    pub state: String,
    /// Number of times completed.
    pub play_count: u32,
    /// Timestamp of this update.
    pub last_played_at: String,
    /// Device ID that reported this update, if known.
    pub device_id: Option<String>,
    /// Preferred audio stream index.
    pub selected_audio_stream: Option<u32>,
    /// Preferred subtitle stream index.
    pub selected_subtitle_stream: Option<u32>,
    /// Whether subtitles were enabled.
    pub subtitle_enabled: bool,
    /// True when the item was explicitly reset to unplayed and removed from Continue Watching.
    pub removed: bool,
}

/// Distributed storage node file mutation sync payload (`FR-NET-007`, `FR-FIL-001`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SyncEventPayload {
    /// Enrolled storage root ID.
    pub root_id: String,
    /// Relative virtual file path.
    pub path: String,
    /// Mutation type ("Created", "Modified", "Deleted", "Renamed").
    pub change_type: String,
    /// File size in bytes.
    pub size_bytes: Option<u64>,
    /// BLAKE3 cryptographic content hash in hex.
    pub blake3_hex: Option<String>,
}

/// Live transcoding supervisor performance payload (`FR-STM-004`, `NFR-RES-001`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TranscodeProgressPayload {
    /// Streaming session ID.
    pub session_id: String,
    /// Current video segment index being encoded.
    pub current_segment: u32,
    /// Estimated total segments.
    pub total_segments: Option<u32>,
    /// Transcoder encoding frame rate (FPS).
    pub fps: f64,
    /// Real-time encoding speed factor (e.g. 2.4x).
    pub speed_ratio: f64,
    /// Scratch buffer disk consumption in bytes.
    pub scratch_bytes_used: u64,
}

/// Instant revocation security event payload (`FR-IAM-006`, `NFR-SEC-003`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RevocationPayload {
    /// Target classification ("Session", "Device", "Account").
    pub revocation_type: String,
    /// Target identifier that was revoked.
    pub target_id: String,
    /// Reason description.
    pub reason: String,
}

/// Real-time remote Cast playback session synchronization payload (`FR-NET-003`, `FR-CAST-002`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CastSessionStatePayload {
    /// Active remote cast session ID.
    pub cast_session_id: String,
    /// Target device ID receiving playback.
    pub target_id: String,
    /// Human-friendly target display name.
    pub target_name: String,
    /// Target protocol (`"chromecast"`, `"android_tv"`, `"dlna"`, `"airplay"`, `"umh_receiver"`).
    pub protocol: String,
    /// Account ID owning this remote cast session.
    pub account_id: String,
    /// Media item identifier.
    pub media_id: String,
    /// Version identifier.
    pub version_id: String,
    /// Display media title.
    pub title: String,
    /// Display subtitle / episode label.
    pub subtitle: String,
    /// Authenticated playback stream URL delivered to the target receiver.
    pub stream_url: String,
    /// Current remote playback state (`"Playing"`, `"Paused"`, `"Buffering"`, `"Stopped"`).
    pub playback_state: String,
    /// Synced playback offset in seconds.
    pub position_secs: f64,
    /// Total duration in seconds.
    pub duration_secs: f64,
    /// Volume level in `[0.0, 1.0]`.
    pub volume: f64,
    /// Mute flag.
    pub is_muted: bool,
    /// Transport delivery status (`"dlna_soap_sent"`, `"umh_ws_ready"`, etc.).
    pub transport_status: String,
    /// Last update timestamp in epoch seconds.
    pub updated_epoch_secs: u64,
}

/// Polymorphic broadcast event payload variants.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "payload")]
pub enum WsEventPayload {
    /// Host resource telemetry.
    SystemTelemetry(SystemTelemetryPayload),
    /// Storage root status.
    StorageStatus(StorageStatusPayload),
    /// Media scanner progress.
    ScannerProgress(ScannerProgressPayload),
    /// Playback progress heartbeat.
    PlaybackHeartbeat(PlaybackHeartbeatPayload),
    /// Per-profile watch progress delta for `<1s` Continue Watching sync.
    WatchProgressDelta(WatchProgressDeltaPayload),
    /// File mutation event.
    SyncEvent(SyncEventPayload),
    /// Transcoding progress.
    TranscodeProgress(TranscodeProgressPayload),
    /// Security revocation event.
    Revocation(RevocationPayload),
    /// Remote Cast session state synchronization event.
    CastSessionState(Box<CastSessionStatePayload>),
}

/// Canonical broadcast event envelope dispatched over the WebSocket hub (`ADR-011`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WsEvent {
    /// Topic channel routing key (e.g. "system:telemetry", "media:scanner").
    pub topic: String,
    /// Timestamp when event was dispatched (UTC milliseconds).
    pub timestamp_ms: u64,
    /// Typed event payload.
    #[serde(flatten)]
    pub payload: WsEventPayload,
}

impl WsEvent {
    /// Constructs a system telemetry event.
    #[must_use]
    pub fn system_telemetry(payload: SystemTelemetryPayload) -> Self {
        Self {
            topic: "system:telemetry".to_string(),
            timestamp_ms: current_timestamp_ms(),
            payload: WsEventPayload::SystemTelemetry(payload),
        }
    }

    /// Constructs a storage status change event.
    #[must_use]
    pub fn storage_status(payload: StorageStatusPayload) -> Self {
        Self {
            topic: format!("storage:{}", payload.root_id),
            timestamp_ms: current_timestamp_ms(),
            payload: WsEventPayload::StorageStatus(payload),
        }
    }

    /// Constructs a media scanner progress event.
    #[must_use]
    pub fn scanner_progress(payload: ScannerProgressPayload) -> Self {
        Self {
            topic: "media:scanner".to_string(),
            timestamp_ms: current_timestamp_ms(),
            payload: WsEventPayload::ScannerProgress(payload),
        }
    }

    /// Constructs a playback heartbeat event.
    #[must_use]
    pub fn playback_heartbeat(payload: PlaybackHeartbeatPayload) -> Self {
        Self {
            topic: format!("playback:{}", payload.session_id),
            timestamp_ms: current_timestamp_ms(),
            payload: WsEventPayload::PlaybackHeartbeat(payload),
        }
    }

    /// Constructs a profile-scoped watch progress delta event on `watch_progress:<profile_id>`.
    #[must_use]
    pub fn watch_progress_delta(payload: WatchProgressDeltaPayload) -> Self {
        Self {
            topic: format!("watch_progress:{}", payload.profile_id),
            timestamp_ms: current_timestamp_ms(),
            payload: WsEventPayload::WatchProgressDelta(payload),
        }
    }

    /// Constructs a sync file mutation event.
    #[must_use]
    pub fn sync_event(payload: SyncEventPayload) -> Self {
        Self {
            topic: "sync:events".to_string(),
            timestamp_ms: current_timestamp_ms(),
            payload: WsEventPayload::SyncEvent(payload),
        }
    }

    /// Constructs a transcoding supervisor progress event.
    #[must_use]
    pub fn transcode_progress(payload: TranscodeProgressPayload) -> Self {
        Self {
            topic: format!("transcode:{}", payload.session_id),
            timestamp_ms: current_timestamp_ms(),
            payload: WsEventPayload::TranscodeProgress(payload),
        }
    }

    /// Constructs an instant revocation security event.
    #[must_use]
    pub fn revocation(payload: RevocationPayload) -> Self {
        Self {
            topic: "auth:revocation".to_string(),
            timestamp_ms: current_timestamp_ms(),
            payload: WsEventPayload::Revocation(payload),
        }
    }

    /// Constructs a remote Cast session synchronization event on `cast:<target_id>`.
    #[must_use]
    pub fn cast_session_state(payload: CastSessionStatePayload) -> Self {
        Self {
            topic: format!("cast:{}", payload.target_id),
            timestamp_ms: current_timestamp_ms(),
            payload: WsEventPayload::CastSessionState(Box::new(payload)),
        }
    }
}

/// Incoming client message commands sent to the WebSocket hub.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", content = "data")]
pub enum ClientMessage {
    /// Explicit in-band authentication (used if connection query token was not provided).
    Authenticate {
        /// Bearer access token string.
        token: String,
    },
    /// Subscribes to one or more topic channels.
    Subscribe {
        /// Topics to subscribe to (e.g. ["system:telemetry", "media:scanner"]).
        topics: Vec<String>,
    },
    /// Unsubscribes from one or more topic channels.
    Unsubscribe {
        /// Topics to remove.
        topics: Vec<String>,
    },
    /// Client keep-alive ping.
    Ping {
        /// Optional client nonce echoed back in Pong.
        nonce: Option<String>,
    },
    /// Real-time playback offset synchronization from client player bridge (`FR-STM-007`).
    PlaybackHeartbeat {
        /// Active streaming session ID.
        session_id: String,
        /// Current playback offset in seconds.
        position_secs: f64,
        /// Total media duration in seconds.
        duration_secs: f64,
        /// Whether playback is currently paused.
        is_paused: bool,
    },
    /// Storage node file mutation announcement (`FR-NET-007`).
    SyncNotification {
        /// Target storage root ID.
        root_id: String,
        /// Relative virtual file path.
        path: String,
        /// Mutation type.
        change_type: String,
        /// File size.
        size_bytes: Option<u64>,
        /// BLAKE3 hash in hex.
        blake3_hex: Option<String>,
    },
}

/// Outgoing server messages sent from the WebSocket hub to connected clients.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "data")]
pub enum ServerMessage {
    /// Acknowledgment of successful authentication.
    Authenticated {
        /// Authenticated user account ID.
        account_id: String,
        /// Account role granted.
        role: AccountRole,
        /// Bound device ID.
        device_id: String,
    },
    /// Acknowledgment of topic subscriptions.
    Subscribed {
        /// Successfully subscribed topics.
        topics: Vec<String>,
    },
    /// Acknowledgment of topic unsubscriptions.
    Unsubscribed {
        /// Removed topics.
        topics: Vec<String>,
    },
    /// Keep-alive pong reply.
    Pong {
        /// Client nonce if sent in Ping.
        nonce: Option<String>,
        /// Server epoch timestamp in milliseconds.
        timestamp_ms: u64,
    },
    /// Broadcast event matching an active client topic subscription.
    Event(WsEvent),
    /// Domain error notification.
    Error {
        /// Machine-readable error code.
        code: String,
        /// Sanitized human-readable error description.
        message: String,
    },
}
