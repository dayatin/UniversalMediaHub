//! Configuration and resource limits for the WebAssembly plugin sandbox.

use serde::{Deserialize, Serialize};

/// Resource and execution boundaries for sandboxed WebAssembly execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxConfig {
    /// Maximum linear memory in bytes (hard ceiling). Default: 64 MB (67,108,864 bytes).
    pub max_linear_memory_bytes: usize,

    /// Initial memory allocation in 64 KiB WebAssembly pages. Default: 16 (1 MiB).
    pub initial_memory_pages: u32,

    /// Maximum memory allocation in 64 KiB WebAssembly pages. Default: 1024 (64 MiB).
    pub max_memory_pages: u32,

    /// Fuel instruction quota per invocation. Default: 1,000,000,000 units (~2.0s CPU ceiling).
    pub fuel_limit: u64,

    /// Wall-clock timeout in milliseconds. Default: 3,000 ms.
    pub call_timeout_ms: u64,

    /// Maximum scratch storage capacity in bytes per plugin. Default: 10 MiB.
    pub max_scratch_bytes: usize,

    /// Consecutive trap threshold before automatic transition to Quarantined. Default: 3.
    pub max_consecutive_traps: u32,

    /// Minimum cooldown in seconds before an administrative unquarantine is permitted. Default: 300s.
    pub quarantine_cooldown_secs: u64,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            max_linear_memory_bytes: 64 * 1024 * 1024, // 64 MB
            initial_memory_pages: 16,                  // 1 MB
            max_memory_pages: 1024,                    // 64 MB
            fuel_limit: 1_000_000_000,                 // ~2.0s CPU budget
            call_timeout_ms: 3_000,
            max_scratch_bytes: 10 * 1024 * 1024, // 10 MB
            max_consecutive_traps: 3,
            quarantine_cooldown_secs: 300,
        }
    }
}

impl SandboxConfig {
    /// Creates a strict minimal configuration suitable for untrusted community plugins.
    #[must_use]
    pub fn strict() -> Self {
        Self {
            max_linear_memory_bytes: 16 * 1024 * 1024, // 16 MB
            initial_memory_pages: 4,                   // 256 KB
            max_memory_pages: 256,                     // 16 MB
            fuel_limit: 250_000_000,                   // ~500ms CPU budget
            call_timeout_ms: 1_000,
            max_scratch_bytes: 2 * 1024 * 1024, // 2 MB
            max_consecutive_traps: 2,
            quarantine_cooldown_secs: 600,
        }
    }

    /// Creates a high-throughput configuration suitable for local AI/intensive scrapers.
    #[must_use]
    pub fn performance() -> Self {
        Self {
            max_linear_memory_bytes: 128 * 1024 * 1024, // 128 MB
            initial_memory_pages: 64,                   // 4 MB
            max_memory_pages: 2048,                     // 128 MB
            fuel_limit: 5_000_000_000,
            call_timeout_ms: 10_000,
            max_scratch_bytes: 50 * 1024 * 1024,
            max_consecutive_traps: 5,
            quarantine_cooldown_secs: 180,
        }
    }
}
