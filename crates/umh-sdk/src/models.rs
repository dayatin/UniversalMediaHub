//! Data Transfer Objects and typed models for the UMH Rust SDK.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Node operational health rating.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthStatus {
    /// Liveness status string ("healthy", "degraded").
    pub status: String,
    /// Canonical hex-encoded device ID.
    pub node_id: String,
    /// Visual fingerprint format (`UMH-DEV-XXXX-XXXX-XXXX`).
    pub visual_fingerprint: String,
    /// Operating role (`PrimaryHub`, `StorageNode`, `Hybrid`).
    pub node_role: String,
    /// Current software version.
    pub version: String,
    /// Process uptime in seconds.
    pub uptime_secs: u64,
    /// SQLite database connection status ("connected" or "disconnected").
    pub database: String,
}

/// Lightweight liveness probe response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivenessStatus {
    /// Status string ("alive").
    pub status: String,
    /// Canonical node ID.
    pub node_id: String,
    /// Host uptime in seconds.
    pub uptime_secs: u64,
    /// Evaluation timestamp in milliseconds since epoch.
    pub timestamp_ms: u64,
}

/// Comprehensive readiness probe response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadinessStatus {
    /// Readiness status ("ready" or "not_ready").
    pub status: String,
    /// Boolean readiness flag.
    pub ready: bool,
    /// Canonical node ID.
    pub node_id: String,
    /// Active node role.
    pub role: String,
    /// Subsystem check ratings.
    pub checks: HashMap<String, String>,
    /// Array of failure reasons if unready.
    pub failure_reasons: Vec<String>,
}

/// Platform capabilities summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformCapabilities {
    /// Whether Direct Play is enabled.
    pub direct_play: bool,
    /// Whether HLS streaming is supported.
    pub hls_streaming: bool,
    /// Whether Storage Studio is active.
    pub storage_studio: bool,
    /// Whether local AI subsystem is loaded.
    pub local_ai: bool,
    /// Whether blind relay forwarding is enabled.
    pub relay_forwarding: bool,
}

/// Diagnostic system info response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SystemInfo {
    /// Product name label.
    pub name: String,
    /// Software release version.
    pub version: String,
    /// Target operating system.
    pub os: String,
    /// Target CPU architecture.
    pub arch: String,
    /// Node role (`PrimaryHub`, `StorageNode`, `Hybrid`).
    pub node_role: String,
    /// Host RAM budget ceiling in MB.
    pub max_memory_mb: usize,
    /// Transcode scratch disk quota ceiling in GB.
    pub max_scratch_gb: usize,
    /// Process uptime in seconds.
    pub uptime_secs: u64,
    /// Capabilities summary.
    pub capabilities: PlatformCapabilities,
}

/// Fast ping response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingResult {
    /// Server responsiveness flag.
    pub pong: bool,
    /// Current server UTC timestamp in milliseconds.
    pub timestamp_ms: u64,
}

/// Authentication token pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthTokens {
    /// Short-lived JWT access token.
    pub access_token: String,
    /// Long-lived rotating refresh token.
    pub refresh_token: String,
    /// Token type string ("Bearer").
    pub token_type: String,
    /// Access token lifetime in seconds.
    pub expires_in_secs: u64,
}

/// User account profile details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserAccount {
    /// Unique user account identifier.
    pub id: String,
    /// Username string.
    pub username: String,
    /// User access role.
    pub role: String,
}

/// Storage root volume metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageRoot {
    /// Root identifier.
    #[serde(alias = "root_id")]
    pub id: String,
    /// Absolute host path.
    #[serde(alias = "canonical_host_path", default)]
    pub path: String,
    /// Human-friendly display label.
    #[serde(alias = "name")]
    pub label: String,
    /// Accessibility status.
    #[serde(default)]
    pub is_accessible: bool,
}

/// Virtual directory listing response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryListing {
    /// Virtual directory path.
    pub path: String,
    /// Array of child file or directory entries.
    pub entries: Vec<FileEntry>,
}

/// File or folder entry descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// Entry name.
    pub name: String,
    /// Virtual path.
    pub path: String,
    /// True if directory, false if file.
    pub is_directory: bool,
    /// Size in bytes.
    pub size_bytes: u64,
    /// Last modified timestamp in seconds.
    pub modified_at: u64,
    /// Optional BLAKE3 checksum string.
    pub blake3_hash: Option<String>,
}

/// Device pairing challenge payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingChallenge {
    /// Challenge identifier.
    pub challenge_id: String,
    /// 6-digit short code for manual input.
    pub short_code: String,
    /// Payload formatted for QR code presentation.
    pub qr_payload: String,
    /// Epoch expiration timestamp in seconds.
    pub expires_at_epoch: u64,
}
