//! Core configuration models, environment matrix, and validation for Universal Media Hub.
//!
//! Governed by: NFR-RES-001..005, NFR-SEC-001..005, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::env;
use thiserror::Error;

/// Configuration validation errors.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    /// Invalid network bind address.
    #[error("Invalid bind address '{0}': must be in host:port format")]
    InvalidBindAddress(String),
    /// Invalid port number.
    #[error("Invalid port '{0}': must be between 1 and 65535")]
    InvalidPort(u16),
    /// Insecure path selection.
    #[error("Insecure path selection '{0}': points to root or forbidden operating system path")]
    InsecurePath(String),
    /// Invalid watermark threshold.
    #[error("Invalid watermark: high ({0}%) must be strictly greater than low ({1}%)")]
    InvalidWatermark(u8, u8),
    /// Resource limit exceeded baseline bounds.
    #[error("Invalid resource limit for {0}: {1}")]
    InvalidResourceLimit(String, String),
}

/// Node operating role configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NodeRoleConfig {
    /// Primary Hub managing catalog, auth, and playback coordination.
    #[default]
    PrimaryHub,
    /// Storage Node serving remote disk roots.
    StorageNode,
    /// Hybrid node acting as both Hub and Storage Node.
    Hybrid,
}

impl NodeRoleConfig {
    /// Parses a role string.
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "storagenode" | "storage" | "node" => Self::StorageNode,
            "hybrid" => Self::Hybrid,
            _ => Self::PrimaryHub,
        }
    }

    /// Returns display name.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PrimaryHub => "PrimaryHub",
            Self::StorageNode => "StorageNode",
            Self::Hybrid => "Hybrid",
        }
    }
}

/// Cryptographic and session security parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityConfig {
    /// Lifetime of authentication session tokens in seconds (default: 86400 / 24 hours).
    pub session_ttl_secs: u64,
    /// Time-to-live for device pairing short codes in seconds (default: 300 / 5 minutes).
    pub pairing_ttl_secs: u64,
    /// Maximum failed pairing attempts before lockout (default: 3).
    pub max_pairing_attempts: u32,
    /// Lockout duration in seconds upon 3 failed attempts (default: 900 / 15 minutes).
    pub lockout_duration_secs: u64,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            session_ttl_secs: 86_400,
            pairing_ttl_secs: 300,
            max_pairing_attempts: 3,
            lockout_duration_secs: 900,
        }
    }
}

/// Resource bounds and hardware allocation ceilings (`NFR-RES-001..005`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceLimitsConfig {
    /// Maximum host resident set size (RSS) memory in bytes (default: 1.5 GiB).
    pub max_memory_rss_bytes: u64,
    /// Maximum disk space allocated for transcode scratch staging (default: 4 GiB).
    pub max_scratch_bytes: u64,
    /// Maximum concurrent active transcoding sessions (default: 2 on CPU, 4 on GPU).
    pub max_concurrent_transcodes: u32,
    /// Maximum bound for event queue channels (default: 512).
    pub max_queue_capacity: usize,
}

impl Default for ResourceLimitsConfig {
    fn default() -> Self {
        Self {
            max_memory_rss_bytes: 1_610_612_736, // 1.5 GiB
            max_scratch_bytes: 4_294_967_296,    // 4 GiB
            max_concurrent_transcodes: 2,
            max_queue_capacity: 512,
        }
    }
}

/// WebAssembly plugin sandbox execution bounds (`ADR-015`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSandboxConfig {
    /// Maximum CPU execution fuel quota per invocation (default: 5,000,000 units).
    pub fuel_limit: u64,
    /// Maximum linear memory bytes per plugin instance (default: 64 MiB).
    pub max_linear_memory_bytes: usize,
    /// Maximum isolated scratch storage bytes per plugin (default: 4 MiB).
    pub max_scratch_bytes: usize,
    /// Circuit breaker failure threshold before quarantine (default: 3).
    pub failure_threshold: u32,
}

impl Default for PluginSandboxConfig {
    fn default() -> Self {
        Self {
            fuel_limit: 5_000_000,
            max_linear_memory_bytes: 67_108_864, // 64 MiB
            max_scratch_bytes: 4_194_304,        // 4 MiB
            failure_threshold: 3,
        }
    }
}

/// Storage governance, scrubbing, and tiering watermarks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageGovernanceConfig {
    /// Background bit-rot scrubbing interval in seconds (default: 604,800 / 7 days).
    pub scrub_interval_secs: u64,
    /// High watermark disk usage percentage triggering tiering migration (default: 85%).
    pub high_watermark_pct: u8,
    /// Low watermark disk usage target percentage after migration (default: 70%).
    pub low_watermark_pct: u8,
}

impl Default for StorageGovernanceConfig {
    fn default() -> Self {
        Self {
            scrub_interval_secs: 604_800,
            high_watermark_pct: 85,
            low_watermark_pct: 70,
        }
    }
}

/// Unified, cross-subsystem root configuration for Universal Media Hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    /// Host server network bind address (default: "127.0.0.1:8080").
    pub bind_address: String,
    /// Storage database connection URL (default: "sqlite://umh.db?mode=rwc").
    pub database_url: String,
    /// Base application data directory for keystores, caches, and catalogs.
    pub data_dir: String,
    /// Staging directory for transcoded chunks and temporary scratch files.
    pub transcode_dir: String,
    /// Node operating role.
    pub node_role: NodeRoleConfig,
    /// Security and pairing parameters.
    pub security: SecurityConfig,
    /// Hardware resource ceilings.
    pub resources: ResourceLimitsConfig,
    /// WebAssembly sandbox constraints.
    pub plugins: PluginSandboxConfig,
    /// Storage governance policies.
    pub governance: StorageGovernanceConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            bind_address: "127.0.0.1:8080".to_string(),
            database_url: "sqlite://umh.db?mode=rwc".to_string(),
            data_dir: "./data".to_string(),
            transcode_dir: "./data/transcode".to_string(),
            node_role: NodeRoleConfig::default(),
            security: SecurityConfig::default(),
            resources: ResourceLimitsConfig::default(),
            plugins: PluginSandboxConfig::default(),
            governance: StorageGovernanceConfig::default(),
        }
    }
}

impl AppConfig {
    /// Constructs configuration by reading standard environment variables with fallback to defaults.
    #[must_use]
    pub fn from_env() -> Self {
        let mut config = Self::default();

        if let Ok(addr) = env::var("UMH_BIND_ADDR").or_else(|_| env::var("BIND_ADDR")) {
            config.bind_address = addr;
        }

        if let Ok(db) = env::var("UMH_DATABASE_URL").or_else(|_| env::var("DATABASE_URL")) {
            config.database_url = db;
        }

        if let Ok(data) = env::var("UMH_DATA_DIR") {
            config.data_dir = data;
        }

        if let Ok(transcode) = env::var("UMH_TRANSCODE_DIR") {
            config.transcode_dir = transcode;
        }

        if let Ok(role) = env::var("UMH_ROLE") {
            config.node_role = NodeRoleConfig::parse(&role);
        }

        if let Ok(ttl) = env::var("UMH_SESSION_TTL_SECS")
            .and_then(|v| v.parse::<u64>().map_err(|_| env::VarError::NotPresent))
        {
            config.security.session_ttl_secs = ttl;
        }

        if let Ok(max_mem) = env::var("UMH_MAX_MEMORY_BYTES")
            .and_then(|v| v.parse::<u64>().map_err(|_| env::VarError::NotPresent))
        {
            config.resources.max_memory_rss_bytes = max_mem;
        }

        if let Ok(high_wm) = env::var("UMH_TIER_HIGH_WATERMARK")
            .and_then(|v| v.parse::<u8>().map_err(|_| env::VarError::NotPresent))
        {
            config.governance.high_watermark_pct = high_wm;
        }

        if let Ok(low_wm) = env::var("UMH_TIER_LOW_WATERMARK")
            .and_then(|v| v.parse::<u8>().map_err(|_| env::VarError::NotPresent))
        {
            config.governance.low_watermark_pct = low_wm;
        }

        config
    }

    /// Validates configuration against security invariants and system boundaries.
    ///
    /// # Errors
    /// Returns `ConfigError` if any parameter breaches constraints.
    pub fn validate(&self) -> Result<(), ConfigError> {
        // 1. Validate bind address format (host:port)
        let parts: Vec<&str> = self.bind_address.split(':').collect();
        if parts.len() != 2 {
            return Err(ConfigError::InvalidBindAddress(self.bind_address.clone()));
        }

        let port: u16 = parts[1]
            .parse()
            .map_err(|_| ConfigError::InvalidBindAddress(self.bind_address.clone()))?;

        if port == 0 {
            return Err(ConfigError::InvalidPort(port));
        }

        // 2. Validate paths against root filesystem escape
        let forbidden = [
            "/",
            "\\",
            "C:\\",
            "C:/",
            "/etc",
            "/sys",
            "/proc",
            "C:\\Windows",
        ];
        for forb in &forbidden {
            if self.data_dir.trim().eq_ignore_ascii_case(forb) {
                return Err(ConfigError::InsecurePath(self.data_dir.clone()));
            }
            if self.transcode_dir.trim().eq_ignore_ascii_case(forb) {
                return Err(ConfigError::InsecurePath(self.transcode_dir.clone()));
            }
        }

        // 3. Validate storage tiering watermarks
        if self.governance.high_watermark_pct <= self.governance.low_watermark_pct
            || self.governance.high_watermark_pct > 100
        {
            return Err(ConfigError::InvalidWatermark(
                self.governance.high_watermark_pct,
                self.governance.low_watermark_pct,
            ));
        }

        // 4. Validate resource limits
        if self.resources.max_memory_rss_bytes < 104_857_600 {
            // Minimum 100 MiB required for stable execution
            return Err(ConfigError::InvalidResourceLimit(
                "max_memory_rss_bytes".to_string(),
                "Must be at least 100 MiB (104,857,600 bytes)".to_string(),
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_validation() {
        let config = AppConfig::default();
        assert!(config.validate().is_ok());
        assert_eq!(config.node_role, NodeRoleConfig::PrimaryHub);
        assert_eq!(config.bind_address, "127.0.0.1:8080");
        assert_eq!(config.security.session_ttl_secs, 86400);
        assert_eq!(config.governance.high_watermark_pct, 85);
        assert_eq!(config.governance.low_watermark_pct, 70);
    }

    #[test]
    fn test_invalid_bind_address_rejection() {
        let mut config = AppConfig {
            bind_address: "invalid_no_port".to_string(),
            ..Default::default()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidBindAddress(_))
        ));

        config.bind_address = "127.0.0.1:99999".to_string(); // Port > 65535
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidBindAddress(_))
        ));
    }

    #[test]
    fn test_insecure_path_rejection() {
        let mut config = AppConfig {
            transcode_dir: "/".to_string(),
            ..Default::default()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InsecurePath(_))
        ));

        config.data_dir = "C:\\Windows".to_string();
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InsecurePath(_))
        ));
    }

    #[test]
    fn test_watermark_logic_validation() {
        let mut config = AppConfig::default();
        config.governance.high_watermark_pct = 60;
        config.governance.low_watermark_pct = 75; // Low > High is invalid
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidWatermark(60, 75))
        ));
    }

    #[test]
    fn test_node_role_parsing() {
        assert_eq!(
            NodeRoleConfig::parse("storage"),
            NodeRoleConfig::StorageNode
        );
        assert_eq!(
            NodeRoleConfig::parse("StorageNode"),
            NodeRoleConfig::StorageNode
        );
        assert_eq!(NodeRoleConfig::parse("hybrid"), NodeRoleConfig::Hybrid);
        assert_eq!(NodeRoleConfig::parse("unknown"), NodeRoleConfig::PrimaryHub);
    }
}
