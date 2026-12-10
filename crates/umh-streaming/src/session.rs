//! Active streaming session manager, heartbeat tracking, and transcode concurrency bounds (`FR-STM-001`, `FR-MED-004`, `NFR-RES-001`, `NFR-RES-003`).

#![forbid(unsafe_code)]

use crate::error::{Result, StreamingError};
use crate::matrix::{
    evaluate_playback_decision, ClientDeviceProfile, ClientPlatform, PlaybackRequestOptions,
    StreamingDecision,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, info, warn};
use umh_media::models::MediaVersion;

/// Default maximum concurrent video transcode sessions permitted on host (`NFR-RES-001`, `NFR-RES-003`).
pub const DEFAULT_MAX_CONCURRENT_TRANSCODES: usize = 2;

/// Default idle timeout before dead sessions are pruned (60 seconds).
pub const DEFAULT_IDLE_TIMEOUT_SECS: u64 = 60;

/// Default telemetry heartbeat cadence expected from client players (`FR-MED-004`).
pub const DEFAULT_HEARTBEAT_INTERVAL_SECS: u64 = 10;

/// Current operational state of a playback session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SessionState {
    /// Actively streaming and receiving heartbeats.
    Active,
    /// Player is currently paused by user.
    Paused,
    /// Stream has completed or was explicitly terminated.
    Terminated,
}

impl SessionState {
    /// UI display label.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Paused => "Paused",
            Self::Terminated => "Terminated",
        }
    }
}

/// Metadata and tracking state for an active streaming session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamingSession {
    /// Unique session identifier.
    pub session_id: String,
    /// Media item identifier (Movie or Episode ID).
    pub media_id: String,
    /// Specific media version being streamed.
    pub version_id: String,
    /// User profile identifier consuming the stream.
    pub profile_id: String,
    /// Enrolled client device identifier.
    pub device_id: String,
    /// Client platform type.
    pub client_platform: ClientPlatform,
    /// 4-stage decision cascade outcome.
    pub decision: StreamingDecision,
    /// Current session lifecycle state.
    pub state: SessionState,
    /// Unix timestamp when session was initialized.
    pub start_time_secs: u64,
    /// Unix timestamp of last received heartbeat.
    pub last_heartbeat_secs: u64,
    /// Playback offset position in seconds.
    pub current_position_secs: f64,
    /// Total duration of the media in seconds.
    pub duration_secs: u32,
    /// Effective stream bitrate in kbps.
    pub bitrate_kbps: u32,
    /// Optional background transcode supervisor task ID.
    pub transcode_task_id: Option<String>,
    /// Selected audio stream index.
    pub selected_audio_index: Option<u32>,
    /// Selected subtitle stream index.
    pub selected_subtitle_index: Option<u32>,
    /// Opt-in server-side FFmpeg upscaling enabled for this session (`Subphase 3.1.2`).
    #[serde(default)]
    pub server_upscale: bool,
}

impl StreamingSession {
    /// Whether this session is currently active or paused (not terminated).
    pub fn is_alive(&self) -> bool {
        self.state != SessionState::Terminated
    }

    /// Whether this session is actively consuming a video transcode slot.
    pub fn is_transcoding(&self) -> bool {
        self.is_alive() && self.decision.consumes_transcode_slot()
    }

    /// Calculates seconds elapsed since the last received heartbeat.
    pub fn idle_duration_secs(&self, now_secs: u64) -> u64 {
        now_secs.saturating_sub(self.last_heartbeat_secs)
    }
}

/// Configuration parameters for `StreamingSessionManager`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionManagerConfig {
    /// Host limit on concurrent video transcoding sessions (`NFR-RES-001`, `NFR-RES-003`).
    pub max_concurrent_transcodes: usize,
    /// Inactivity period before idle sessions are automatically pruned.
    pub idle_timeout_secs: u64,
    /// Expected heartbeat interval from client.
    pub heartbeat_interval_secs: u64,
}

impl Default for SessionManagerConfig {
    fn default() -> Self {
        Self {
            max_concurrent_transcodes: DEFAULT_MAX_CONCURRENT_TRANSCODES,
            idle_timeout_secs: DEFAULT_IDLE_TIMEOUT_SECS,
            heartbeat_interval_secs: DEFAULT_HEARTBEAT_INTERVAL_SECS,
        }
    }
}

/// Parameters for initializing a new playback streaming session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateSessionParams {
    /// Target media identifier (Movie or Episode ID).
    pub media_id: String,
    /// User profile identifier consuming the stream.
    pub profile_id: String,
    /// Enrolled client device identifier.
    pub device_id: String,
    /// Total duration of the media item in seconds.
    pub duration_secs: u32,
    /// Specific playback request options (audio/sub streams, bandwidth, GPU flag).
    pub options: PlaybackRequestOptions,
}

impl CreateSessionParams {
    /// Convenience constructor with default playback options.
    pub fn new(
        media_id: impl Into<String>,
        profile_id: impl Into<String>,
        device_id: impl Into<String>,
        duration_secs: u32,
    ) -> Self {
        Self {
            media_id: media_id.into(),
            profile_id: profile_id.into(),
            device_id: device_id.into(),
            duration_secs,
            options: PlaybackRequestOptions::default(),
        }
    }

    /// Sets playback options.
    pub fn with_options(mut self, options: PlaybackRequestOptions) -> Self {
        self.options = options;
        self
    }
}

/// Central registry managing all active media playback sessions.
pub struct StreamingSessionManager {
    sessions: RwLock<HashMap<String, StreamingSession>>,
    config: RwLock<SessionManagerConfig>,
}

impl StreamingSessionManager {
    /// Creates a new `StreamingSessionManager` with custom configuration.
    pub fn new(config: SessionManagerConfig) -> Self {
        Self {
            sessions: RwLock::new(HashMap::new()),
            config: RwLock::new(config),
        }
    }

    /// Creates a `StreamingSessionManager` with default resource limits.
    pub fn with_default_limits() -> Self {
        Self::new(SessionManagerConfig::default())
    }

    /// Returns current unix timestamp in seconds.
    fn current_timestamp_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    /// Generates a randomized session token.
    fn generate_session_id() -> String {
        format!(
            "sess_{:016x}{:016x}",
            rand::random::<u64>(),
            rand::random::<u64>()
        )
    }

    /// Evaluates playback capabilities, validates host transcode concurrency limits,
    /// and establishes a new `StreamingSession`.
    pub fn create_session(
        &self,
        client: &ClientDeviceProfile,
        media_version: &MediaVersion,
        params: CreateSessionParams,
    ) -> Result<StreamingSession> {
        // 1. Evaluate 4-stage decision cascade
        let decision = evaluate_playback_decision(client, media_version, None, &params.options);

        // 2. Reject if prohibited by host policy (e.g. 4K CPU transcode prohibition)
        if let StreamingDecision::Prohibited { ref reason } = decision {
            return Err(StreamingError::Cpu4kTranscodeProhibited {
                version_id: media_version.version_id.clone(),
                reason: reason.clone(),
            });
        }

        // 3. Enforce host transcode concurrency limits
        if decision.consumes_transcode_slot() {
            let active_transcodes = self.active_transcode_count();
            let max_transcodes = self.max_concurrent_transcodes();
            if active_transcodes >= max_transcodes {
                warn!(
                    active = active_transcodes,
                    max = max_transcodes,
                    "Host video transcode concurrency ceiling reached"
                );
                return Err(StreamingError::MaxTranscodeLimitReached {
                    current: active_transcodes,
                    max: max_transcodes,
                });
            }
        }

        let now = Self::current_timestamp_secs();
        let session_id = Self::generate_session_id();
        let transcode_task_id =
            if decision.consumes_transcode_slot() || decision.is_audio_transcode() {
                Some(format!("tc_{:016x}", rand::random::<u64>()))
            } else {
                None
            };

        let effective_bitrate = match &decision {
            StreamingDecision::FullTranscode {
                target_bitrate_kbps,
                ..
            } => *target_bitrate_kbps,
            _ => media_version.bitrate_kbps,
        };

        let session = StreamingSession {
            session_id: session_id.clone(),
            media_id: params.media_id,
            version_id: media_version.version_id.clone(),
            profile_id: params.profile_id,
            device_id: params.device_id,
            client_platform: client.platform.clone(),
            decision,
            state: SessionState::Active,
            start_time_secs: now,
            last_heartbeat_secs: now,
            current_position_secs: 0.0,
            duration_secs: params.duration_secs,
            bitrate_kbps: effective_bitrate,
            transcode_task_id,
            selected_audio_index: params.options.selected_audio_index,
            selected_subtitle_index: params.options.selected_subtitle_index,
            server_upscale: params.options.server_upscale,
        };

        {
            let mut guard = self
                .sessions
                .write()
                .map_err(|e| StreamingError::Internal(format!("RwLock poisoned: {e}")))?;
            guard.insert(session_id.clone(), session.clone());
        }

        info!(
            session_id = %session_id,
            decision = session.decision.category_name(),
            bitrate_kbps = session.bitrate_kbps,
            "Streaming session created successfully"
        );

        Ok(session)
    }

    /// Records periodic telemetry heartbeat from client, updating playback position and timestamp.
    pub fn record_heartbeat(
        &self,
        session_id: &str,
        position_secs: f64,
        is_paused: bool,
    ) -> Result<()> {
        let now = Self::current_timestamp_secs();
        let mut guard = self
            .sessions
            .write()
            .map_err(|e| StreamingError::Internal(format!("RwLock poisoned: {e}")))?;

        let session = guard
            .get_mut(session_id)
            .ok_or_else(|| StreamingError::SessionNotFound(session_id.to_string()))?;

        if session.state == SessionState::Terminated {
            return Err(StreamingError::SessionTerminated(session_id.to_string()));
        }

        session.last_heartbeat_secs = now;
        session.current_position_secs = position_secs;
        session.state = if is_paused {
            SessionState::Paused
        } else {
            SessionState::Active
        };

        debug!(
            session_id = %session_id,
            position = position_secs,
            state = session.state.as_str(),
            "Heartbeat recorded"
        );

        Ok(())
    }

    /// Explicitly terminates a streaming session, freeing transcode capacity.
    pub fn terminate_session(&self, session_id: &str) -> Result<StreamingSession> {
        let mut guard = self
            .sessions
            .write()
            .map_err(|e| StreamingError::Internal(format!("RwLock poisoned: {e}")))?;

        let mut session = guard
            .remove(session_id)
            .ok_or_else(|| StreamingError::SessionNotFound(session_id.to_string()))?;

        session.state = SessionState::Terminated;

        info!(
            session_id = %session_id,
            decision = session.decision.category_name(),
            "Streaming session terminated"
        );

        Ok(session)
    }

    /// Scans for sessions that have timed out without receiving a heartbeat within `idle_timeout_secs`,
    /// removing them from the active registry and returning them for supervisor resource cleanup.
    pub fn prune_idle_sessions(&self, now_secs: u64) -> Result<Vec<StreamingSession>> {
        let mut guard = self
            .sessions
            .write()
            .map_err(|e| StreamingError::Internal(format!("RwLock poisoned: {e}")))?;

        let timeout = self
            .config
            .read()
            .map(|c| c.idle_timeout_secs)
            .unwrap_or(DEFAULT_IDLE_TIMEOUT_SECS);
        let mut expired_keys = Vec::new();

        for (id, sess) in guard.iter() {
            if sess.idle_duration_secs(now_secs) > timeout {
                expired_keys.push(id.clone());
            }
        }

        let mut pruned = Vec::new();
        for key in expired_keys {
            if let Some(mut sess) = guard.remove(&key) {
                sess.state = SessionState::Terminated;
                warn!(
                    session_id = %key,
                    idle_secs = sess.idle_duration_secs(now_secs),
                    "Pruning inactive streaming session due to heartbeat timeout"
                );
                pruned.push(sess);
            }
        }

        Ok(pruned)
    }

    /// Fetches a clone of an active session by ID.
    pub fn get_session(&self, session_id: &str) -> Result<Option<StreamingSession>> {
        let guard = self
            .sessions
            .read()
            .map_err(|e| StreamingError::Internal(format!("RwLock poisoned: {e}")))?;
        Ok(guard.get(session_id).cloned())
    }

    /// Returns a list of all current active sessions.
    pub fn list_active_sessions(&self) -> Result<Vec<StreamingSession>> {
        let guard = self
            .sessions
            .read()
            .map_err(|e| StreamingError::Internal(format!("RwLock poisoned: {e}")))?;
        Ok(guard.values().cloned().collect())
    }

    /// Returns the number of currently tracked sessions.
    pub fn active_session_count(&self) -> usize {
        self.sessions
            .read()
            .map(|guard| guard.values().filter(|s| s.is_alive()).count())
            .unwrap_or(0)
    }

    /// Returns the number of active sessions that consume a video transcode slot.
    pub fn active_transcode_count(&self) -> usize {
        self.sessions
            .read()
            .map(|guard| guard.values().filter(|s| s.is_transcoding()).count())
            .unwrap_or(0)
    }

    /// Returns current maximum concurrent video transcoding slots permitted.
    pub fn max_concurrent_transcodes(&self) -> usize {
        self.config
            .read()
            .map(|c| c.max_concurrent_transcodes)
            .unwrap_or(DEFAULT_MAX_CONCURRENT_TRANSCODES)
    }

    /// Sets the maximum concurrent video transcoding slots permitted (`NFR-RES-001`).
    pub fn set_max_concurrent_transcodes(&self, limit: usize) {
        if let Ok(mut lock) = self.config.write() {
            lock.max_concurrent_transcodes = limit;
        }
    }

    /// Returns a copy of the current session manager configuration.
    pub fn config(&self) -> SessionManagerConfig {
        self.config.read().map(|c| c.clone()).unwrap_or_default()
    }
}
