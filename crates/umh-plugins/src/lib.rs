//! `umh-plugins`: WebAssembly capability-isolated plugin sandbox for Universal Media Hub.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod abi;
pub mod capability;
pub mod config;
pub mod error;
pub mod manager;
pub mod manifest;
pub mod reference;
pub mod runtime;
pub mod supervisor;

use serde::{Deserialize, Serialize};

/// Plugin lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginStatus {
    /// Installed on disk but not activated.
    Disabled,
    /// Verified and running in sandboxed Wasm instance.
    Active,
    /// Quarantined following repeated traps or fuel exhaustion.
    Quarantined,
}
