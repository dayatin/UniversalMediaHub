//! High-level Storage Studio manager and telemetry aggregation (`FR-STR-001`, `FR-STR-002`, `FR-STR-005`, `FR-STR-007`).

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    process::Command,
    sync::{Arc, RwLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tracing::{info, warn};
use umh_core::error::UMHError;

use crate::{
    containment::validate_storage_root_path,
    db::SqliteDb,
    metadata::{StorageAccessMode, StorageClass, StorageRootDescriptor, StorageRootId},
    repository::{models::StorageRootRecord, StorageRootRepository},
    StorageRootStatus,
};

/// Real OS physical disk volume capacity snapshot (`FR-STR-002`, `FR-STR-007`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsDiskVolumeStats {
    /// Canonical volume mount key (e.g. `"C:\\"` on Windows or `"/mnt/nas"` on Unix).
    pub volume_key: String,
    /// Physical filesystem total capacity in bytes.
    pub total_bytes: u64,
    /// Physical filesystem consumed bytes (`total_bytes - available_bytes`).
    pub used_bytes: u64,
    /// Physical filesystem available free bytes for unprivileged callers.
    pub available_bytes: u64,
}

/// Enrolled storage root view for API consumers (`FR-STR-001`, `FR-STR-002`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageRootView {
    /// Unique root identifier.
    pub root_id: String,
    /// Friendly display name.
    pub name: String,
    /// Enrolled host device ID that owns this root (`FR-HOST-001`).
    pub host_device_id: String,
    /// Canonical host directory path.
    pub canonical_host_path: String,
    /// Physical storage classification (`FastNvme`, `LocalDisk`, `NetworkShare`, etc.).
    pub storage_class: StorageClass,
    /// Configured access permissions (`ReadOnly` or `ReadWrite`).
    pub access_mode: StorageAccessMode,
    /// Current 7-state lifecycle status (`FR-STR-002`).
    pub status: StorageRootStatus,
    /// Maximum storage quota allocated in bytes (if constrained).
    pub quota_bytes: Option<u64>,
    /// Used storage in bytes (quota-scoped if `quota_bytes` is set, otherwise physical volume).
    pub used_bytes: u64,
    /// Remaining available free storage in bytes.
    pub available_bytes: u64,
    /// Total storage capacity in bytes (quota-scoped if `quota_bytes` is set, otherwise physical volume).
    pub total_bytes: u64,
    /// Storage usage percentage (0.0 to 100.0).
    pub usage_percentage: f64,
    /// Real OS physical volume mount identifier hosting this root.
    #[serde(default)]
    pub physical_volume_key: Option<String>,
    /// Real OS physical volume total capacity in bytes (independent of logical quota).
    #[serde(default)]
    pub physical_total_bytes: u64,
    /// Real OS physical volume consumed bytes.
    #[serde(default)]
    pub physical_used_bytes: u64,
    /// Real OS physical volume available free bytes.
    #[serde(default)]
    pub physical_available_bytes: u64,
    /// Whether file versioning archival (`.umh-versions`) is enabled (`AMB-03`).
    pub versioning_enabled: bool,
    /// Owning federated node ID if this root resides on a remote `StorageNode` (`Subphase 5.2.1`).
    #[serde(default)]
    pub node_id: Option<String>,
    /// Friendly federated node display name (`Subphase 5.2.1`).
    #[serde(default)]
    pub node_name: Option<String>,
    /// True if served via `umh-federation` from a paired remote node rather than local disk.
    #[serde(default)]
    pub is_remote: bool,
    /// Creation timestamp (Unix epoch seconds).
    pub created_at: u64,
    /// Last update timestamp (Unix epoch seconds).
    pub updated_at: u64,
}

/// Request payload to enroll a new storage root (`FR-STR-001`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnrollRootRequest {
    /// Human-friendly display name for the root.
    pub name: String,
    /// Local filesystem directory path on the host.
    pub path: String,
    /// Physical storage medium tier (defaults to `LocalDisk`).
    #[serde(default)]
    pub storage_class: Option<StorageClass>,
    /// Configured access mode (defaults to `ReadWrite`).
    #[serde(default)]
    pub access_mode: Option<StorageAccessMode>,
    /// Optional hard quota cap in bytes.
    pub quota_bytes: Option<u64>,
    /// Whether `.umh-versions` historical tracking is enabled.
    #[serde(default)]
    pub versioning_enabled: Option<bool>,
}

/// Request payload to update an enrolled storage root configuration (`FR-STR-002`, `FR-STR-005`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct UpdateRootRequest {
    /// Updated display name.
    pub name: Option<String>,
    /// Updated access mode (`Physical Root Ceiling`).
    pub access_mode: Option<StorageAccessMode>,
    /// Updated lifecycle status (e.g. suspend or restore).
    pub status: Option<StorageRootStatus>,
    /// Updated quota cap (pass `Some(None)` to remove quota).
    pub quota_bytes: Option<Option<u64>>,
    /// Updated versioning toggle.
    pub versioning_enabled: Option<bool>,
}

/// Result of probing a storage root for health and capacity (`FR-STR-002`, `FR-STR-007`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StorageRootProbeResult {
    /// Storage root identifier.
    pub root_id: String,
    /// Whether the host directory is currently accessible.
    pub accessible: bool,
    /// Current lifecycle status following the probe.
    pub status: StorageRootStatus,
    /// Used storage in bytes.
    pub used_bytes: u64,
    /// Available free storage in bytes.
    pub available_bytes: u64,
    /// Total capacity in bytes.
    pub total_bytes: u64,
    /// Probe round-trip latency in milliseconds.
    pub latency_ms: f64,
    /// Diagnostic probe message.
    pub message: String,
}

/// System-wide aggregated storage telemetry (`FR-STR-002`, `FR-ADM-002`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StorageTelemetrySummary {
    /// Total number of enrolled roots.
    pub total_roots: usize,
    /// Count of active online roots.
    pub active_roots: usize,
    /// Count of offline or unreachable roots.
    pub offline_roots: usize,
    /// Count of degraded roots.
    pub degraded_roots: usize,
    /// Count of read-only roots.
    pub read_only_roots: usize,
    /// Total effective capacity across enrolled roots in bytes (deduplicated per physical OS volume when un-quota'd).
    pub total_capacity_bytes: u64,
    /// Total consumed storage in bytes (deduplicated per physical OS volume when un-quota'd).
    pub total_used_bytes: u64,
    /// Total available free storage in bytes (deduplicated per physical OS volume when un-quota'd).
    pub total_available_bytes: u64,
    /// Count of distinct physical OS volumes backing active roots.
    #[serde(default)]
    pub physical_volumes_count: usize,
    /// Deduplicated physical OS volume total bytes across all mounted drives.
    #[serde(default)]
    pub physical_capacity_bytes: u64,
    /// Deduplicated physical OS volume used bytes across all mounted drives.
    #[serde(default)]
    pub physical_used_bytes: u64,
    /// Deduplicated physical OS volume free bytes across all mounted drives.
    #[serde(default)]
    pub physical_available_bytes: u64,
}

#[derive(Debug, Clone)]
struct EnrolledRootInternal {
    descriptor: StorageRootDescriptor,
    host_device_id: String,
    versioning_enabled: bool,
    updated_at: u64,
    physical_volume: Option<OsDiskVolumeStats>,
}

impl EnrolledRootInternal {
    fn to_view(&self) -> StorageRootView {
        let total = self.descriptor.used_bytes + self.descriptor.available_bytes;
        let usage_pct = if total > 0 {
            (self.descriptor.used_bytes as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        let (phys_key, phys_total, phys_used, phys_avail) = match &self.physical_volume {
            Some(vol) => (
                Some(vol.volume_key.clone()),
                vol.total_bytes,
                vol.used_bytes,
                vol.available_bytes,
            ),
            None => (
                None,
                total,
                self.descriptor.used_bytes,
                self.descriptor.available_bytes,
            ),
        };

        StorageRootView {
            root_id: self.descriptor.id.to_string(),
            name: self.descriptor.name.clone(),
            host_device_id: self.host_device_id.clone(),
            canonical_host_path: self.descriptor.canonical_host_path.clone(),
            storage_class: self.descriptor.storage_class,
            access_mode: self.descriptor.access_mode,
            status: self.descriptor.status,
            quota_bytes: self.descriptor.quota_bytes,
            used_bytes: self.descriptor.used_bytes,
            available_bytes: self.descriptor.available_bytes,
            total_bytes: total,
            usage_percentage: (usage_pct * 100.0).round() / 100.0,
            physical_volume_key: phys_key,
            physical_total_bytes: phys_total,
            physical_used_bytes: phys_used,
            physical_available_bytes: phys_avail,
            versioning_enabled: self.versioning_enabled,
            node_id: None,
            node_name: None,
            is_remote: false,
            created_at: self.descriptor.created_at_epoch_secs,
            updated_at: self.updated_at,
        }
    }
}

/// Thread-safe manager for Storage Studio volume enrollment, containment, and telemetry (`FR-STR-001`..`007`).
#[derive(Debug, Clone)]
pub struct StorageStudioManager {
    roots: Arc<RwLock<HashMap<String, EnrolledRootInternal>>>,
    db: Option<SqliteDb>,
}

impl Default for StorageStudioManager {
    fn default() -> Self {
        Self::new()
    }
}

impl StorageStudioManager {
    /// Creates a new in-memory `StorageStudioManager`.
    pub fn new() -> Self {
        Self {
            roots: Arc::new(RwLock::new(HashMap::new())),
            db: None,
        }
    }

    /// Attaches an initialized SQLite database connection for persistent catalog sync.
    pub fn with_db(mut self, db: SqliteDb) -> Self {
        self.db = Some(db);
        self
    }

    /// Loads persisted storage roots from SQLite into the active runtime registry.
    pub async fn load_persisted_roots(&self, host_device_id: &str) -> Result<usize, UMHError> {
        let Some(ref db) = self.db else {
            return Ok(0);
        };
        let repo = StorageRootRepository::new(db.clone());
        let records = repo.list_all().await?;
        let mut loaded = 0usize;

        for rec in records {
            let Ok(root_id) = StorageRootId::new(&rec.root_id) else {
                continue;
            };
            let storage_class = match rec.storage_class.as_str() {
                "FastNvme" => StorageClass::FastNvme,
                "RemovableUsb" => StorageClass::RemovableUsb,
                "NetworkShare" => StorageClass::NetworkShare,
                "OpticalMedia" => StorageClass::OpticalMedia,
                "EphemeralScratch" => StorageClass::EphemeralScratch,
                _ => StorageClass::LocalDisk,
            };
            let access_mode = match rec.access_mode.as_str() {
                "ReadOnly" => StorageAccessMode::ReadOnly,
                _ => StorageAccessMode::ReadWrite,
            };
            let mut total_bytes = rec.total_bytes.unwrap_or(1_000_000_000_000).max(0) as u64;
            let mut used_bytes = rec.used_bytes.unwrap_or(0).max(0) as u64;
            let created_at = rec
                .created_at
                .parse::<u64>()
                .unwrap_or_else(|_| Self::now_secs());
            let updated_at = rec.updated_at.parse::<u64>().unwrap_or(created_at);
            let rec_path = Path::new(&rec.path);
            let mut physical_volume = None;
            let status = if rec_path.exists() {
                if let Some(vol) = Self::probe_os_disk_volume(rec_path) {
                    total_bytes = vol.total_bytes;
                    used_bytes = vol.used_bytes;
                    physical_volume = Some(vol);
                }
                StorageRootStatus::Active
            } else {
                StorageRootStatus::Offline
            };

            let descriptor = StorageRootDescriptor {
                id: root_id,
                name: rec.name,
                canonical_host_path: rec.path,
                storage_class,
                access_mode,
                status,
                quota_bytes: None,
                used_bytes,
                available_bytes: total_bytes.saturating_sub(used_bytes),
                created_at_epoch_secs: created_at,
                last_health_check_epoch_secs: Self::now_secs(),
            };

            let internal = EnrolledRootInternal {
                descriptor,
                host_device_id: host_device_id.to_string(),
                versioning_enabled: false,
                updated_at,
                physical_volume,
            };

            if let Ok(mut lock) = self.roots.write() {
                lock.insert(rec.root_id, internal);
                loaded += 1;
            }
        }

        if loaded > 0 {
            info!(
                count = loaded,
                "Restored persisted storage roots from SQLite"
            );
        }
        Ok(loaded)
    }

    fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    /// Enrolls a new storage root directory into Storage Studio (`FR-STR-001`, `FR-STR-002`).
    ///
    /// Validates the path using `StorageSandbox` to prevent directory traversal and forbidden system paths (`/etc`, `/proc`, `C:\Windows`, etc.).
    pub async fn enroll_root(
        &self,
        req: EnrollRootRequest,
        host_device_id: &str,
    ) -> Result<StorageRootView, UMHError> {
        let trimmed_name = req.name.trim();
        if trimmed_name.is_empty() {
            return Err(UMHError::Config("Storage root name cannot be empty".into()));
        }

        // 1. Validate physical path and enforce OS containment
        let raw_path = Path::new(&req.path);
        let canonical_path = validate_storage_root_path(raw_path)?;
        let canonical_str = canonical_path.to_string_lossy().to_string();

        // 2. Prevent duplicate path enrollment
        {
            let lock = self
                .roots
                .read()
                .map_err(|e| UMHError::StorageIo(format!("Lock failure: {e}")))?;
            for root in lock.values() {
                if root.descriptor.canonical_host_path == canonical_str {
                    return Err(UMHError::Config(format!(
                        "Storage root path is already enrolled as '{}'",
                        root.descriptor.name
                    )));
                }
            }
        }

        // 3. Derive storage root ID
        let now = Self::now_secs();
        let id_hash =
            hex::encode(blake3::hash(format!("{canonical_str}:{now}").as_bytes()).as_bytes());
        let root_id_str = format!("root_{}", &id_hash[..12]);
        let root_id = StorageRootId::new(&root_id_str)?;

        // 4. Probe real OS disk capacity telemetry (`statvfs`/df on Unix, DriveInfo on Windows),
        // falling back to 1 TB virtual estimate only when OS probe is unavailable.
        let default_capacity = 1_000_000_000_000u64;
        let physical_volume = Self::probe_os_disk_volume(Path::new(&canonical_str));
        let (effective_total, used_bytes, available_bytes) = match &physical_volume {
            Some(vol) if vol.total_bytes > 0 => {
                if let Some(quota) = req.quota_bytes {
                    let avail = quota.min(vol.available_bytes);
                    (quota, quota.saturating_sub(avail), avail)
                } else {
                    (vol.total_bytes, vol.used_bytes, vol.available_bytes)
                }
            }
            _ => {
                let total = req.quota_bytes.unwrap_or(default_capacity);
                (total, 0u64, total)
            }
        };

        let descriptor = StorageRootDescriptor {
            id: root_id,
            name: trimmed_name.to_string(),
            canonical_host_path: canonical_str.clone(),
            storage_class: req.storage_class.unwrap_or(StorageClass::LocalDisk),
            access_mode: req.access_mode.unwrap_or(StorageAccessMode::ReadWrite),
            status: StorageRootStatus::Active,
            quota_bytes: req.quota_bytes,
            used_bytes,
            available_bytes,
            created_at_epoch_secs: now,
            last_health_check_epoch_secs: now,
        };

        let internal = EnrolledRootInternal {
            descriptor: descriptor.clone(),
            host_device_id: host_device_id.to_string(),
            versioning_enabled: req.versioning_enabled.unwrap_or(false),
            updated_at: now,
            physical_volume,
        };

        let view = internal.to_view();

        // 5. Persist in memory
        {
            let mut lock = self
                .roots
                .write()
                .map_err(|e| UMHError::StorageIo(format!("Lock failure: {e}")))?;
            lock.insert(root_id_str.clone(), internal);
        }

        // 6. Persist in database if connected
        if let Some(ref db) = self.db {
            let repo = StorageRootRepository::new(db.clone());
            let record = StorageRootRecord {
                root_id: root_id_str.clone(),
                name: trimmed_name.to_string(),
                path: canonical_str,
                storage_class: format!("{:?}", descriptor.storage_class),
                access_mode: format!("{:?}", descriptor.access_mode),
                status: format!("{:?}", descriptor.status),
                total_bytes: Some(effective_total as i64),
                used_bytes: Some(used_bytes as i64),
                created_at: now.to_string(),
                updated_at: now.to_string(),
            };
            if let Err(e) = repo.create(&record).await {
                warn!(error = %e, "Failed to persist storage root to SQLite; running in-memory");
            }
        }

        info!(root_id = %root_id_str, name = %trimmed_name, "Storage root enrolled successfully");
        Ok(view)
    }

    /// Lists all enrolled storage roots ordered by creation time.
    pub fn list_roots(&self) -> Vec<StorageRootView> {
        let lock = match self.roots.read() {
            Ok(l) => l,
            Err(_) => return Vec::new(),
        };

        let mut views: Vec<StorageRootView> = lock.values().map(|r| r.to_view()).collect();
        views.sort_by_key(|v| v.created_at);
        views
    }

    /// Retrieves an enrolled storage root by its unique ID.
    pub fn get_root(&self, root_id: &str) -> Option<StorageRootView> {
        self.roots
            .read()
            .ok()
            .and_then(|lock| lock.get(root_id).map(|r| r.to_view()))
    }

    /// Updates the configuration or status of an enrolled storage root (`FR-STR-002`, `FR-STR-005`).
    pub async fn update_root(
        &self,
        root_id: &str,
        req: UpdateRootRequest,
    ) -> Result<StorageRootView, UMHError> {
        let now = Self::now_secs();
        let (view, status) = {
            let mut lock = self
                .roots
                .write()
                .map_err(|e| UMHError::StorageIo(format!("Lock failure: {e}")))?;

            let root = lock
                .get_mut(root_id)
                .ok_or_else(|| UMHError::NotFound(format!("Storage root '{root_id}' not found")))?;

            if let Some(new_name) = req.name {
                let trimmed = new_name.trim();
                if !trimmed.is_empty() {
                    root.descriptor.name = trimmed.to_string();
                }
            }

            if let Some(new_mode) = req.access_mode {
                root.descriptor.access_mode = new_mode;
            }

            if let Some(new_status) = req.status {
                root.descriptor.status = new_status;
            }

            if let Some(quota_opt) = req.quota_bytes {
                root.descriptor.quota_bytes = quota_opt;
                if let Some(ref phys) = root.physical_volume {
                    if let Some(quota) = quota_opt {
                        let avail = quota.min(phys.available_bytes);
                        root.descriptor.available_bytes = avail;
                        root.descriptor.used_bytes = quota.saturating_sub(avail);
                    } else {
                        root.descriptor.used_bytes = phys.used_bytes;
                        root.descriptor.available_bytes = phys.available_bytes;
                    }
                }
            }

            if let Some(versioning) = req.versioning_enabled {
                root.versioning_enabled = versioning;
            }

            root.updated_at = now;
            (root.to_view(), root.descriptor.status)
        };

        // Update database if available after lock is dropped
        if let Some(ref db) = self.db {
            let repo = StorageRootRepository::new(db.clone());
            let _ = repo.update_status(root_id, status, &now.to_string()).await;
        }

        Ok(view)
    }

    /// Unenrolls/deletes a storage root from Storage Studio (`FR-STR-001`).
    pub async fn unmount_root(&self, root_id: &str) -> Result<bool, UMHError> {
        let removed = {
            let mut lock = self
                .roots
                .write()
                .map_err(|e| UMHError::StorageIo(format!("Lock failure: {e}")))?;
            lock.remove(root_id).is_some()
        };

        if !removed {
            return Err(UMHError::NotFound(format!(
                "Storage root '{root_id}' not found"
            )));
        }

        if let Some(ref db) = self.db {
            let repo = StorageRootRepository::new(db.clone());
            let _ = repo.delete(root_id).await;
        }

        info!(root_id = %root_id, "Storage root unmounted from Storage Studio");
        Ok(true)
    }

    /// Performs a health check probe on a storage root (`FR-STR-002`, `FR-STR-007`).
    pub fn probe_root(&self, root_id: &str) -> Result<StorageRootProbeResult, UMHError> {
        let start = Instant::now();
        let mut lock = self
            .roots
            .write()
            .map_err(|e| UMHError::StorageIo(format!("Lock failure: {e}")))?;

        let root = lock
            .get_mut(root_id)
            .ok_or_else(|| UMHError::NotFound(format!("Storage root '{root_id}' not found")))?;

        let path = Path::new(&root.descriptor.canonical_host_path);
        let accessible = path.exists() && path.is_dir();
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let now = Self::now_secs();
        root.descriptor.last_health_check_epoch_secs = now;

        if !accessible {
            root.descriptor.status = StorageRootStatus::Offline;
            return Ok(StorageRootProbeResult {
                root_id: root_id.to_string(),
                accessible: false,
                status: StorageRootStatus::Offline,
                used_bytes: root.descriptor.used_bytes,
                available_bytes: root.descriptor.available_bytes,
                total_bytes: root.descriptor.used_bytes + root.descriptor.available_bytes,
                latency_ms: elapsed,
                message: "Storage volume path is unreachable or unmounted".to_string(),
            });
        }

        // If it was offline and is now accessible, return to Active
        if root.descriptor.status == StorageRootStatus::Offline {
            root.descriptor.status = StorageRootStatus::Active;
        }

        if let Some(vol) = Self::probe_os_disk_volume(path) {
            if vol.total_bytes > 0 {
                if let Some(quota) = root.descriptor.quota_bytes {
                    let avail = quota.min(vol.available_bytes);
                    root.descriptor.available_bytes = avail;
                    root.descriptor.used_bytes = quota.saturating_sub(avail);
                } else {
                    root.descriptor.used_bytes = vol.used_bytes;
                    root.descriptor.available_bytes = vol.available_bytes;
                }
                root.physical_volume = Some(vol);
            }
        }

        Ok(StorageRootProbeResult {
            root_id: root_id.to_string(),
            accessible: true,
            status: root.descriptor.status,
            used_bytes: root.descriptor.used_bytes,
            available_bytes: root.descriptor.available_bytes,
            total_bytes: root.descriptor.used_bytes + root.descriptor.available_bytes,
            latency_ms: elapsed,
            message: "Storage volume online and healthy".to_string(),
        })
    }

    /// Queries real OS volume capacity `(total_bytes, available_bytes)` safely (`#[forbid(unsafe_code)]`).
    pub fn probe_os_disk_capacity(path: &Path) -> Option<(u64, u64)> {
        Self::probe_os_disk_volume(path).map(|v| (v.total_bytes, v.available_bytes))
    }

    /// Queries real OS physical volume key + `(total_bytes, used_bytes, available_bytes)` safely.
    ///
    /// Uses `.NET DriveInfo` on Windows and POSIX `df -k -P` (`statvfs`) on Unix platforms.
    pub fn probe_os_disk_volume(path: &Path) -> Option<OsDiskVolumeStats> {
        if !path.exists() {
            return None;
        }

        #[cfg(windows)]
        {
            let output = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "$p=[IO.Path]::GetPathRoot($env:UMH_PROBE_PATH); $d=[IO.DriveInfo]::new($p); $p.ToUpperInvariant(); $d.TotalSize; $d.AvailableFreeSpace",
                ])
                .env("UMH_PROBE_PATH", path)
                .output()
                .ok()?;

            if !output.status.success() {
                return None;
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut lines = stdout.lines().map(|l| l.trim()).filter(|l| !l.is_empty());
            let volume_key = lines.next()?.to_string();
            let total = lines.next()?.parse::<u64>().ok()?;
            let avail = lines.next()?.parse::<u64>().ok()?.min(total);
            if total > 0 {
                return Some(OsDiskVolumeStats {
                    volume_key,
                    total_bytes: total,
                    used_bytes: total.saturating_sub(avail),
                    available_bytes: avail,
                });
            }
            None
        }

        #[cfg(unix)]
        {
            let output = Command::new("df")
                .arg("-k")
                .arg("-P")
                .arg(path)
                .output()
                .ok()?;

            if !output.status.success() {
                return None;
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            let data_line = stdout.lines().nth(1)?;
            let cols: Vec<&str> = data_line.split_whitespace().collect();
            if cols.len() >= 6 {
                let total_kb = cols[1].parse::<u64>().ok()?;
                let avail_kb = cols[3].parse::<u64>().ok()?;
                let mount = cols[5..].join(" ");
                let total = total_kb.saturating_mul(1024);
                let avail = avail_kb.saturating_mul(1024).min(total);
                if total > 0 {
                    return Some(OsDiskVolumeStats {
                        volume_key: mount,
                        total_bytes: total,
                        used_bytes: total.saturating_sub(avail),
                        available_bytes: avail,
                    });
                }
            }
            None
        }

        #[cfg(not(any(windows, unix)))]
        {
            let _ = path;
            None
        }
    }

    /// Computes aggregated storage telemetry across all enrolled storage roots (`FR-STR-002`, `FR-ADM-002`).
    ///
    /// Deduplicates un-quota'd roots residing on the same physical OS volume so capacity and usage
    /// are never double-counted when multiple directories on the same disk are enrolled.
    pub fn get_telemetry(&self) -> StorageTelemetrySummary {
        let lock = match self.roots.read() {
            Ok(l) => l,
            Err(_) => return StorageTelemetrySummary::default(),
        };

        let mut summary = StorageTelemetrySummary {
            total_roots: lock.len(),
            ..Default::default()
        };

        let mut seen_effective_volumes: HashSet<String> = HashSet::new();
        let mut seen_physical_volumes: HashSet<String> = HashSet::new();

        for root in lock.values() {
            match root.descriptor.status {
                StorageRootStatus::Active | StorageRootStatus::Syncing => summary.active_roots += 1,
                StorageRootStatus::Offline | StorageRootStatus::Suspended => {
                    summary.offline_roots += 1
                }
                StorageRootStatus::Degraded => summary.degraded_roots += 1,
                StorageRootStatus::ReadOnlyLocked | StorageRootStatus::Revoked => {
                    summary.read_only_roots += 1
                }
            }

            if root.descriptor.access_mode == StorageAccessMode::ReadOnly
                && !matches!(root.descriptor.status, StorageRootStatus::ReadOnlyLocked)
            {
                summary.read_only_roots += 1;
            }

            if let Some(ref phys) = root.physical_volume {
                if seen_physical_volumes.insert(phys.volume_key.clone()) {
                    summary.physical_volumes_count += 1;
                    summary.physical_capacity_bytes += phys.total_bytes;
                    summary.physical_used_bytes += phys.used_bytes;
                    summary.physical_available_bytes += phys.available_bytes;
                }
            }

            let capacity = root.descriptor.used_bytes + root.descriptor.available_bytes;
            if root.descriptor.quota_bytes.is_some() {
                summary.total_capacity_bytes += capacity;
                summary.total_used_bytes += root.descriptor.used_bytes;
                summary.total_available_bytes += root.descriptor.available_bytes;
            } else {
                let vol_key = root
                    .physical_volume
                    .as_ref()
                    .map(|p| p.volume_key.clone())
                    .unwrap_or_else(|| root.descriptor.id.to_string());
                if seen_effective_volumes.insert(vol_key) {
                    summary.total_capacity_bytes += capacity;
                    summary.total_used_bytes += root.descriptor.used_bytes;
                    summary.total_available_bytes += root.descriptor.available_bytes;
                }
            }
        }

        summary
    }
}
