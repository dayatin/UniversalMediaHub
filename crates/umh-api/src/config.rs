//! API server configuration and runtime parameters (`FR-HOST-001`, `NFR-RES-001`, `NFR-SEC-001`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Operating role of the Universal Media Hub node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum NodeRole {
    /// Primary Hub managing user accounts, RBAC, central media catalog, and optional relay.
    #[default]
    PrimaryHub,
    /// Storage Host Node managing enrolled local storage roots and VFS providers.
    StorageNode,
    /// Hybrid Hub acting as both Primary Hub and local Storage Host.
    Hybrid,
}

impl NodeRole {
    /// Human-readable label for UI badges and diagnostics.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PrimaryHub => "PrimaryHub",
            Self::StorageNode => "StorageNode",
            Self::Hybrid => "Hybrid",
        }
    }
}

/// Configuration settings governing the HTTP/REST and WebSocket server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiServerConfig {
    /// IP address and port to bind (e.g. "127.0.0.1:8080" or "0.0.0.0:8080").
    pub bind_addr: String,
    /// Allowed CORS origins for browser web apps.
    pub cors_allowed_origins: Vec<String>,
    /// Request timeout in seconds (default: 30s per SLA).
    pub request_timeout_secs: u64,
    /// Maximum permitted request body size in bytes (default: 16 MB).
    pub max_request_body_bytes: usize,
    /// Whether response compression is enabled.
    pub enable_compression: bool,
    /// Operating role of this node.
    pub node_role: NodeRole,
}

impl Default for ApiServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:8080".to_string(),
            cors_allowed_origins: vec![
                "http://localhost:5173".to_string(),
                "http://127.0.0.1:5173".to_string(),
                "http://localhost:8080".to_string(),
                "http://127.0.0.1:8080".to_string(),
            ],
            request_timeout_secs: 30,
            max_request_body_bytes: 16 * 1024 * 1024, // 16 MB
            enable_compression: true,
            node_role: NodeRole::PrimaryHub,
        }
    }
}

impl ApiServerConfig {
    /// Constructs a configuration bound to specified address and port.
    pub fn new(bind_addr: impl Into<String>, role: NodeRole) -> Self {
        Self {
            bind_addr: bind_addr.into(),
            node_role: role,
            ..Default::default()
        }
    }

    /// Constructs an ephemeral loopback configuration suitable for automated unit/integration tests.
    pub fn test_config() -> Self {
        Self {
            bind_addr: "127.0.0.1:0".to_string(), // Ephemeral port assigned by OS
            cors_allowed_origins: vec!["*".to_string()],
            request_timeout_secs: 5,
            max_request_body_bytes: 4 * 1024 * 1024,
            enable_compression: false,
            node_role: NodeRole::Hybrid,
        }
    }
}
