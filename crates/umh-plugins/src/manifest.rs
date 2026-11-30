//! Plugin manifest schema and cryptographic integrity verification.

use serde::{Deserialize, Serialize};

use crate::capability::{Capability, CapabilitySet};
use crate::error::{PluginError, PluginResult};

/// The category/type of the plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginType {
    /// Metadata scraper plugin (fetches posters, plots, credits).
    MetadataScraper,
    /// Notification sink plugin (dispatches alerts to Discord, Matrix, etc.).
    NotificationSink,
    /// Transcode pipeline hook / filter.
    TranscodeHook,
    /// Generic background extension.
    Generic,
}

/// The declarative manifest for a UMH WebAssembly plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginManifest {
    /// Unique reverse-DNS identifier (e.g., `org.umh.scraper.tmdb`).
    pub id: String,

    /// Human-readable display name.
    pub name: String,

    /// Semantic version string (e.g. `1.2.0`).
    pub version: String,

    /// Short description of the plugin's purpose.
    pub description: String,

    /// Author or organization name.
    pub author: String,

    /// License identifier (e.g. `Apache-2.0 OR MIT`).
    pub license: String,

    /// Type of plugin.
    pub plugin_type: PluginType,

    /// SHA-256 checksum in hexadecimal format of the compiled `.wasm` binary.
    pub wasm_sha256: String,

    /// Declared capability permissions requested by this plugin.
    pub capabilities: Vec<Capability>,

    /// Exported entrypoint symbol in the WebAssembly module. Default: `umh_plugin_invoke`.
    #[serde(default = "default_entrypoint")]
    pub entrypoint: String,
}

fn default_entrypoint() -> String {
    "umh_plugin_invoke".to_string()
}

impl PluginManifest {
    /// Parses and validates a JSON string into a `PluginManifest`.
    ///
    /// # Errors
    /// Returns `PluginError::ManifestError` or `PluginError::SecurityViolation` if validation fails.
    pub fn from_json(json_str: &str) -> PluginResult<Self> {
        let manifest: Self = serde_json::from_str(json_str)
            .map_err(|e| PluginError::ManifestError(format!("Failed to parse JSON: {e}")))?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validates static manifest constraints.
    pub fn validate(&self) -> PluginResult<()> {
        if self.id.trim().is_empty() {
            return Err(PluginError::ManifestError(
                "Plugin ID cannot be empty".to_string(),
            ));
        }
        if !self
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
        {
            return Err(PluginError::ManifestError(format!(
                "Plugin ID '{}' contains illegal characters. Only [a-zA-Z0-9.-_] are allowed.",
                self.id
            )));
        }
        if self.name.trim().is_empty() {
            return Err(PluginError::ManifestError(
                "Plugin name cannot be empty".to_string(),
            ));
        }
        if self.version.trim().is_empty() {
            return Err(PluginError::ManifestError(
                "Plugin version cannot be empty".to_string(),
            ));
        }
        if self.wasm_sha256.len() != 64 || !self.wasm_sha256.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(PluginError::ManifestError(format!(
                "Invalid wasm_sha256 checksum: '{}'. Must be 64 hexadecimal characters.",
                self.wasm_sha256
            )));
        }

        // Validate all declared capabilities through CapabilitySet
        let _ = CapabilitySet::try_from_iter(self.capabilities.clone())?;

        Ok(())
    }

    /// Verifies that the provided WebAssembly binary bytes match the manifest's `wasm_sha256`.
    ///
    /// # Errors
    /// Returns `PluginError::SignatureMismatch` if the hash does not match.
    pub fn verify_wasm_integrity(&self, wasm_bytes: &[u8]) -> PluginResult<()> {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(wasm_bytes);
        let calculated = hex::encode(hasher.finalize());

        if !calculated.eq_ignore_ascii_case(&self.wasm_sha256) {
            return Err(PluginError::SignatureMismatch {
                expected: self.wasm_sha256.to_lowercase(),
                actual: calculated,
            });
        }
        Ok(())
    }

    /// Converts the manifest's capabilities into an active `CapabilitySet`.
    pub fn capability_set(&self) -> PluginResult<CapabilitySet> {
        CapabilitySet::try_from_iter(self.capabilities.clone())
    }
}
