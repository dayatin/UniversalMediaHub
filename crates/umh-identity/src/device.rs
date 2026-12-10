//! Enrolled device management and lifecycle tracking (`FR-IAM-004`, `FR-IAM-006`, `NFR-SEC-003`).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use umh_core::error::UMHError;
use umh_crypto::pairing::DeviceRole;

/// Representation of an enrolled client or storage host device (`FR-IAM-004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnrolledDevice {
    /// Canonical 64-character lowercase hex DeviceId derived from public key.
    pub device_id: String,
    /// Human-friendly device name (e.g. "Living Room TV", "Maya's iPad").
    pub device_name: String,
    /// Assigned role within the UMH topology.
    pub role: DeviceRole,
    /// Human-verifiable visual fingerprint (`UMH-DEV-XXXX-XXXX-XXXX`).
    pub visual_fingerprint: String,
    /// Hex-encoded Ed25519 signing public key.
    pub signing_public_hex: String,
    /// Hex-encoded X25519 agreement public key.
    pub agreement_public_hex: String,
    /// Account ID that enrolled or owns this device.
    pub enrolled_by_account_id: String,
    /// Storage root IDs granted to this device.
    pub granted_root_ids: Vec<String>,
    /// Enrollment timestamp in epoch seconds.
    pub enrolled_at_epoch_secs: u64,
    /// Last seen activity timestamp in epoch seconds.
    pub last_seen_epoch_secs: u64,
    /// Whether enrollment has been revoked (`FR-IAM-006`, `NFR-SEC-003`).
    pub is_revoked: bool,
}

/// Thread-safe in-memory manager for enrolled devices.
#[derive(Debug, Clone, Default)]
pub struct EnrolledDeviceManager {
    devices: Arc<RwLock<HashMap<String, EnrolledDevice>>>,
}

impl EnrolledDeviceManager {
    /// Creates a new empty `EnrolledDeviceManager`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            devices: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Enrolls or updates a device record.
    pub async fn enroll_device(&self, device: EnrolledDevice) {
        let mut lock = self.devices.write().await;
        lock.insert(device.device_id.clone(), device);
    }

    /// Looks up an enrolled device by its canonical DeviceId.
    pub async fn get_device(&self, device_id: &str) -> Option<EnrolledDevice> {
        let lock = self.devices.read().await;
        lock.get(device_id).cloned()
    }

    /// Lists all enrolled devices.
    pub async fn list_devices(&self) -> Vec<EnrolledDevice> {
        let lock = self.devices.read().await;
        lock.values().cloned().collect()
    }

    /// Lists all enrolled devices owned by a specific account.
    pub async fn list_devices_for_account(&self, account_id: &str) -> Vec<EnrolledDevice> {
        let lock = self.devices.read().await;
        lock.values()
            .filter(|d| d.enrolled_by_account_id == account_id)
            .cloned()
            .collect()
    }

    /// Revokes an enrolled device (`FR-IAM-006`, `NFR-SEC-003`).
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` if the device does not exist.
    pub async fn revoke_device(&self, device_id: &str) -> Result<bool, UMHError> {
        let mut lock = self.devices.write().await;
        if let Some(dev) = lock.get_mut(device_id) {
            dev.is_revoked = true;
            Ok(true)
        } else {
            Err(UMHError::NotFound(format!(
                "Device '{device_id}' not found"
            )))
        }
    }

    /// Updates the `last_seen_epoch_secs` timestamp for an active device.
    pub async fn update_last_seen(&self, device_id: &str, now_epoch_secs: u64) {
        let mut lock = self.devices.write().await;
        if let Some(dev) = lock.get_mut(device_id) {
            dev.last_seen_epoch_secs = now_epoch_secs;
        }
    }

    /// Hydrates enrolled devices from durable storage on boot.
    pub async fn hydrate_devices(&self, devices: Vec<EnrolledDevice>) {
        let mut lock = self.devices.write().await;
        for dev in devices {
            lock.insert(dev.device_id.clone(), dev);
        }
    }
}
