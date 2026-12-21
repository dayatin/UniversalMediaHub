//! Persistent Ed25519 + X25519 cryptographic identity store for `umh-node` (`FR-IAM-005`, `FR-MESH-001`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::path::Path;
use umh_core::error::UMHError;
use umh_crypto::identity::DeviceIdentityKeypair;

#[derive(Serialize, Deserialize)]
struct PersistedNodeIdentity {
    version: u8,
    device_id: String,
    ed25519_secret_hex: String,
    x25519_secret_hex: String,
}

/// Manages loading or generating a stable cryptographic identity for a standalone `umh-node`.
pub struct NodeIdentityStore;

impl NodeIdentityStore {
    /// Loads an existing Ed25519/X25519 keypair from `identity_path`, or generates and persists
    /// a new keypair atomically on first boot.
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] or [`UMHError::Config`] if the identity file cannot be read,
    /// parsed, or persisted.
    pub fn load_or_create(identity_path: &Path) -> Result<DeviceIdentityKeypair, UMHError> {
        if identity_path.exists() {
            let raw = std::fs::read_to_string(identity_path).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed reading node identity '{}': {e}",
                    identity_path.display()
                ))
            })?;
            let persisted: PersistedNodeIdentity = serde_json::from_str(&raw).map_err(|e| {
                UMHError::Config(format!(
                    "Corrupt node identity JSON '{}': {e}",
                    identity_path.display()
                ))
            })?;
            let ed_bytes = hex::decode(persisted.ed25519_secret_hex.trim()).map_err(|e| {
                UMHError::Config(format!("Invalid Ed25519 secret hex in node identity: {e}"))
            })?;
            let x_bytes = hex::decode(persisted.x25519_secret_hex.trim()).map_err(|e| {
                UMHError::Config(format!("Invalid X25519 secret hex in node identity: {e}"))
            })?;
            if ed_bytes.len() != 32 || x_bytes.len() != 32 {
                return Err(UMHError::Config(
                    "Persisted node identity key material must be 32 bytes each".to_string(),
                ));
            }
            let mut ed_arr = [0u8; 32];
            let mut x_arr = [0u8; 32];
            ed_arr.copy_from_slice(&ed_bytes);
            x_arr.copy_from_slice(&x_bytes);
            return Ok(DeviceIdentityKeypair::from_bytes(&ed_arr, &x_arr));
        }

        if let Some(parent) = identity_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed creating node identity directory '{}': {e}",
                    parent.display()
                ))
            })?;
        }

        let keypair = DeviceIdentityKeypair::generate();
        let (ed_sec, x_sec) = keypair.export_private_keys();
        let record = PersistedNodeIdentity {
            version: 1,
            device_id: keypair.device_id(),
            ed25519_secret_hex: hex::encode(ed_sec),
            x25519_secret_hex: hex::encode(x_sec),
        };
        let serialized = serde_json::to_string_pretty(&record)
            .map_err(|e| UMHError::Internal(format!("Failed serializing node identity: {e}")))?;

        let tmp_path = identity_path.with_extension("json.tmp");
        std::fs::write(&tmp_path, serialized).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed writing temporary node identity '{}': {e}",
                tmp_path.display()
            ))
        })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp_path, identity_path).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed atomically committing node identity '{}': {e}",
                identity_path.display()
            ))
        })?;

        Ok(keypair)
    }
}
