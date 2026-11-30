//! Automated point-in-time disaster recovery and system snapshot engine.
//!
//! Governed by: FR-ADM-001, FR-HOST-002, FR-HOST-003, NFR-REL-001, NFR-SEC-002, ADR-001, UMH-ARCH-BASELINE-V1.0
//!
//! Generates and verifies immutable, BLAKE3-checksummed `.umh-bundle` disaster recovery archives
//! containing database state, server configurations, cryptographic identities, and plugin registries.

#![forbid(unsafe_code)]

use crate::error::UMHError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use subtle::ConstantTimeEq;

/// 8-byte magic header identifying a valid UMH disaster recovery backup bundle.
pub const BACKUP_CONTAINER_MAGIC: &[u8; 8] = b"UMHBACK1";

/// Trailing BLAKE3 checksum length in bytes.
pub const CHECKSUM_LEN: usize = 32;

/// Manifest describing the artifacts packed inside a disaster recovery snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupManifest {
    /// Unique identifier for this backup bundle.
    pub bundle_id: String,
    /// UTC timestamp of backup creation in epoch milliseconds.
    pub created_at_utc_ms: u64,
    /// ID of the primary hub that generated the snapshot.
    pub primary_hub_id: String,
    /// Software build version running when snapshot was created.
    pub software_version: String,
    /// Catalog of files/components stored inside the payload.
    pub artifacts: Vec<BackupArtifactEntry>,
    /// Aggregate byte size of all stored uncompressed artifacts.
    pub total_uncompressed_bytes: u64,
}

/// Metadata describing an individual artifact stored within the bundle payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupArtifactEntry {
    /// Canonical artifact filename (e.g. "sqlite_main.db", "config.json", "keys.json").
    pub name: String,
    /// Byte offset within the payload block.
    pub offset: u64,
    /// Length of this artifact payload in bytes.
    pub length: u64,
    /// Hex-encoded BLAKE3 hash of this individual artifact's payload.
    pub blake3_hex: String,
}

/// Diagnostic evaluation report returned upon verifying a backup bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreValidationReport {
    /// Whether the container header, manifest, and all artifact BLAKE3 hashes are intact.
    pub is_valid: bool,
    /// Extracted bundle ID.
    pub bundle_id: String,
    /// Creation timestamp in epoch milliseconds.
    pub created_at_utc_ms: u64,
    /// Authoritative Primary Hub ID.
    pub primary_hub_id: String,
    /// Software version that created the bundle.
    pub software_version: String,
    /// List of successfully identified artifact names.
    pub artifacts_found: Vec<String>,
    /// Total aggregate uncompressed bytes of artifacts.
    pub total_bytes: u64,
    /// Any warnings or potential version incompatibilities detected.
    pub warnings: Vec<String>,
    /// Root cause description if validation failed.
    pub failure_reason: Option<String>,
}

/// Point-in-time disaster recovery manager providing packing, validation, and restoration.
#[derive(Debug, Clone, Default)]
pub struct DisasterRecoveryManager;

impl DisasterRecoveryManager {
    /// Creates a new disaster recovery manager instance.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Creates an immutable disaster recovery `.umh-bundle` container from the provided artifacts.
    ///
    /// Container structure:
    /// `[8-byte magic b"UMHBACK1"][4-byte big-endian manifest len][JSON manifest][concatenated payload][32-byte BLAKE3 checksum]`
    ///
    /// # Errors
    /// Returns `UMHError::System` if manifest serialization fails.
    pub fn create_bundle(
        &self,
        bundle_id: &str,
        primary_hub_id: &str,
        software_version: &str,
        artifacts: &[(&str, &[u8])],
        created_at_utc_ms: u64,
    ) -> Result<Vec<u8>, UMHError> {
        let mut artifact_entries = Vec::with_capacity(artifacts.len());
        let mut payload_bytes = Vec::new();
        let mut current_offset: u64 = 0;
        let mut total_uncompressed: u64 = 0;

        for (name, data) in artifacts {
            let length = data.len() as u64;
            let hash = blake3::hash(data);
            let blake3_hex = hash.to_hex().to_string();

            artifact_entries.push(BackupArtifactEntry {
                name: (*name).to_string(),
                offset: current_offset,
                length,
                blake3_hex,
            });

            payload_bytes.extend_from_slice(data);
            current_offset += length;
            total_uncompressed += length;
        }

        let manifest = BackupManifest {
            bundle_id: bundle_id.to_string(),
            created_at_utc_ms,
            primary_hub_id: primary_hub_id.to_string(),
            software_version: software_version.to_string(),
            artifacts: artifact_entries,
            total_uncompressed_bytes: total_uncompressed,
        };

        let manifest_json = serde_json::to_vec(&manifest)
            .map_err(|e| UMHError::Internal(format!("Failed to serialize backup manifest: {e}")))?;

        let manifest_len = manifest_json.len() as u32;

        // Assemble unchecksummed container: magic + manifest_len + manifest_json + payload
        let mut container = Vec::with_capacity(
            BACKUP_CONTAINER_MAGIC.len()
                + 4
                + manifest_json.len()
                + payload_bytes.len()
                + CHECKSUM_LEN,
        );
        container.extend_from_slice(BACKUP_CONTAINER_MAGIC);
        container.extend_from_slice(&manifest_len.to_be_bytes());
        container.extend_from_slice(&manifest_json);
        container.extend_from_slice(&payload_bytes);

        // Compute trailing BLAKE3 checksum over all preceding bytes
        let container_hash = blake3::hash(&container);
        container.extend_from_slice(container_hash.as_bytes());

        Ok(container)
    }

    /// Verifies the structural integrity, header magic, and cryptographic checksums of a backup bundle.
    ///
    /// # Errors
    /// Returns `UMHError::System` if the container is corrupt or truncated.
    pub fn verify_bundle(&self, bundle_bytes: &[u8]) -> Result<RestoreValidationReport, UMHError> {
        let min_len = BACKUP_CONTAINER_MAGIC.len() + 4 + CHECKSUM_LEN;
        if bundle_bytes.len() < min_len {
            return Ok(RestoreValidationReport {
                is_valid: false,
                bundle_id: String::new(),
                created_at_utc_ms: 0,
                primary_hub_id: String::new(),
                software_version: String::new(),
                artifacts_found: Vec::new(),
                total_bytes: 0,
                warnings: Vec::new(),
                failure_reason: Some(format!(
                    "Bundle size ({} bytes) is smaller than minimum required header and checksum ({} bytes)",
                    bundle_bytes.len(), min_len
                )),
            });
        }

        // 1. Verify container magic header
        if &bundle_bytes[0..8] != BACKUP_CONTAINER_MAGIC {
            return Ok(RestoreValidationReport {
                is_valid: false,
                bundle_id: String::new(),
                created_at_utc_ms: 0,
                primary_hub_id: String::new(),
                software_version: String::new(),
                artifacts_found: Vec::new(),
                total_bytes: 0,
                warnings: Vec::new(),
                failure_reason: Some(
                    "Invalid container magic header: expected b\"UMHBACK1\"".to_string(),
                ),
            });
        }

        // 2. Verify container trailing BLAKE3 checksum in constant time
        let content_len = bundle_bytes.len() - CHECKSUM_LEN;
        let expected_hash = blake3::hash(&bundle_bytes[..content_len]);
        let stored_hash = &bundle_bytes[content_len..];

        let hash_match: bool = expected_hash.as_bytes()[..].ct_eq(stored_hash).into();
        if !hash_match {
            return Ok(RestoreValidationReport {
                is_valid: false,
                bundle_id: String::new(),
                created_at_utc_ms: 0,
                primary_hub_id: String::new(),
                software_version: String::new(),
                artifacts_found: Vec::new(),
                total_bytes: 0,
                warnings: Vec::new(),
                failure_reason: Some(format!(
                    "Bundle container BLAKE3 checksum mismatch: stored={}, computed={}",
                    hex::encode(stored_hash),
                    expected_hash.to_hex()
                )),
            });
        }

        // 3. Decode manifest length and JSON
        let manifest_len = u32::from_be_bytes([
            bundle_bytes[8],
            bundle_bytes[9],
            bundle_bytes[10],
            bundle_bytes[11],
        ]) as usize;

        let manifest_start = 12;
        let manifest_end = manifest_start + manifest_len;

        if manifest_end > content_len {
            return Ok(RestoreValidationReport {
                is_valid: false,
                bundle_id: String::new(),
                created_at_utc_ms: 0,
                primary_hub_id: String::new(),
                software_version: String::new(),
                artifacts_found: Vec::new(),
                total_bytes: 0,
                warnings: Vec::new(),
                failure_reason: Some(
                    "Manifest length exceeds container payload boundary".to_string(),
                ),
            });
        }

        let manifest: BackupManifest =
            match serde_json::from_slice(&bundle_bytes[manifest_start..manifest_end]) {
                Ok(m) => m,
                Err(e) => {
                    return Ok(RestoreValidationReport {
                        is_valid: false,
                        bundle_id: String::new(),
                        created_at_utc_ms: 0,
                        primary_hub_id: String::new(),
                        software_version: String::new(),
                        artifacts_found: Vec::new(),
                        total_bytes: 0,
                        warnings: Vec::new(),
                        failure_reason: Some(format!("Failed to parse backup manifest JSON: {e}")),
                    });
                }
            };

        // 4. Verify each artifact's payload offset, length, and individual BLAKE3 hash
        let payload_base = manifest_end;
        let payload_len = content_len - payload_base;

        if manifest.total_uncompressed_bytes as usize != payload_len {
            return Ok(RestoreValidationReport {
                is_valid: false,
                bundle_id: manifest.bundle_id,
                created_at_utc_ms: manifest.created_at_utc_ms,
                primary_hub_id: manifest.primary_hub_id,
                software_version: manifest.software_version,
                artifacts_found: Vec::new(),
                total_bytes: 0,
                warnings: Vec::new(),
                failure_reason: Some(format!(
                    "Payload length mismatch: manifest declared {} bytes, but found {} bytes",
                    manifest.total_uncompressed_bytes, payload_len
                )),
            });
        }

        let mut artifacts_found = Vec::with_capacity(manifest.artifacts.len());
        for entry in &manifest.artifacts {
            let start = payload_base + entry.offset as usize;
            let end = start + entry.length as usize;

            if end > content_len {
                return Ok(RestoreValidationReport {
                    is_valid: false,
                    bundle_id: manifest.bundle_id,
                    created_at_utc_ms: manifest.created_at_utc_ms,
                    primary_hub_id: manifest.primary_hub_id,
                    software_version: manifest.software_version,
                    artifacts_found: Vec::new(),
                    total_bytes: 0,
                    warnings: Vec::new(),
                    failure_reason: Some(format!(
                        "Artifact '{}' bounds (offset {}, length {}) overflow container boundary",
                        entry.name, entry.offset, entry.length
                    )),
                });
            }

            let artifact_slice = &bundle_bytes[start..end];
            let computed_artifact_hash = blake3::hash(artifact_slice).to_hex().to_string();

            if computed_artifact_hash != entry.blake3_hex {
                return Ok(RestoreValidationReport {
                    is_valid: false,
                    bundle_id: manifest.bundle_id,
                    created_at_utc_ms: manifest.created_at_utc_ms,
                    primary_hub_id: manifest.primary_hub_id,
                    software_version: manifest.software_version,
                    artifacts_found: Vec::new(),
                    total_bytes: 0,
                    warnings: Vec::new(),
                    failure_reason: Some(format!(
                        "Artifact '{}' BLAKE3 mismatch: expected {}, computed {}",
                        entry.name, entry.blake3_hex, computed_artifact_hash
                    )),
                });
            }

            artifacts_found.push(entry.name.clone());
        }

        Ok(RestoreValidationReport {
            is_valid: true,
            bundle_id: manifest.bundle_id,
            created_at_utc_ms: manifest.created_at_utc_ms,
            primary_hub_id: manifest.primary_hub_id,
            software_version: manifest.software_version,
            artifacts_found,
            total_bytes: manifest.total_uncompressed_bytes,
            warnings: Vec::new(),
            failure_reason: None,
        })
    }

    /// Extracts all named artifacts from a verified backup container into memory.
    ///
    /// # Errors
    /// Returns `UMHError::System` if validation fails.
    pub fn extract_artifacts(
        &self,
        bundle_bytes: &[u8],
    ) -> Result<Vec<(String, Vec<u8>)>, UMHError> {
        let report = self.verify_bundle(bundle_bytes)?;
        if !report.is_valid {
            return Err(UMHError::Internal(format!(
                "Cannot extract corrupted backup bundle: {}",
                report
                    .failure_reason
                    .unwrap_or_else(|| "Unknown validation error".to_string())
            )));
        }

        let manifest_len = u32::from_be_bytes([
            bundle_bytes[8],
            bundle_bytes[9],
            bundle_bytes[10],
            bundle_bytes[11],
        ]) as usize;

        let manifest_start = 12;
        let manifest_end = manifest_start + manifest_len;
        let manifest: BackupManifest =
            serde_json::from_slice(&bundle_bytes[manifest_start..manifest_end])
                .map_err(|e| UMHError::Internal(format!("Failed to parse manifest: {e}")))?;

        let payload_base = manifest_end;
        let mut extracted = Vec::with_capacity(manifest.artifacts.len());

        for entry in manifest.artifacts {
            let start = payload_base + entry.offset as usize;
            let end = start + entry.length as usize;
            let data = bundle_bytes[start..end].to_vec();
            extracted.push((entry.name, data));
        }

        Ok(extracted)
    }

    /// Atomically restores all backup artifacts to a target directory.
    ///
    /// Writes files to `.restore.tmp` first, and renames only upon 100% extraction success.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` or `UMHError::System` on write or extraction failure.
    pub fn restore_to_directory(
        &self,
        bundle_bytes: &[u8],
        target_dir: &Path,
    ) -> Result<usize, UMHError> {
        let artifacts = self.extract_artifacts(bundle_bytes)?;

        fs::create_dir_all(target_dir).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to create restore target dir {}: {e}",
                target_dir.display()
            ))
        })?;

        let staging_dir = target_dir.join(".umh_restore_staging");
        if staging_dir.exists() {
            let _ = fs::remove_dir_all(&staging_dir);
        }
        fs::create_dir_all(&staging_dir).map_err(|e| {
            UMHError::StorageIo(format!("Failed to create restore staging dir: {e}"))
        })?;

        let mut restored_count = 0;
        for (filename, content) in &artifacts {
            let stage_path = staging_dir.join(filename);
            if let Some(parent) = stage_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::write(&stage_path, content).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed to write restore file {}: {e}",
                    stage_path.display()
                ))
            })?;
        }

        // Atomically move restored files from staging into final target directory
        for (filename, _) in &artifacts {
            let stage_path = staging_dir.join(filename);
            let final_path = target_dir.join(filename);
            if let Some(parent) = final_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            fs::rename(&stage_path, &final_path).map_err(|e| {
                UMHError::StorageIo(format!(
                    "Failed to atomically move {} to {}: {e}",
                    stage_path.display(),
                    final_path.display()
                ))
            })?;
            restored_count += 1;
        }

        let _ = fs::remove_dir_all(&staging_dir);
        Ok(restored_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_disaster_recovery_bundle_lifecycle() {
        let manager = DisasterRecoveryManager::new();
        let created_at_ms = 1700000000000;

        let db_payload = b"SQLite format 3\0MockDatabaseContentsForTesting";
        let config_payload = b"{\"server_name\": \"HomePrimaryHub\", \"port\": 8080}";
        let keys_payload = b"ED25519_SECRET_KEY_MOCK_BYTES";

        let artifacts: &[(&str, &[u8])] = &[
            ("sqlite_main.db", db_payload),
            ("config.json", config_payload),
            ("identity.keys", keys_payload),
        ];

        // 1. Create bundle
        let bundle_bytes = manager
            .create_bundle(
                "bundle_uuid_1234",
                "hub_primary_node_01",
                "0.1.0",
                artifacts,
                created_at_ms,
            )
            .expect("bundle creation should succeed");

        assert!(bundle_bytes.starts_with(BACKUP_CONTAINER_MAGIC));

        // 2. Verify bundle
        let report = manager
            .verify_bundle(&bundle_bytes)
            .expect("bundle verification should return report");

        assert!(report.is_valid);
        assert_eq!(report.bundle_id, "bundle_uuid_1234");
        assert_eq!(report.primary_hub_id, "hub_primary_node_01");
        assert_eq!(report.artifacts_found.len(), 3);
        assert_eq!(
            report.total_bytes,
            db_payload.len() as u64 + config_payload.len() as u64 + keys_payload.len() as u64
        );

        // 3. Extract artifacts
        let extracted = manager
            .extract_artifacts(&bundle_bytes)
            .expect("extraction should succeed");

        assert_eq!(extracted.len(), 3);
        assert_eq!(extracted[0].0, "sqlite_main.db");
        assert_eq!(&extracted[0].1, db_payload);
        assert_eq!(extracted[1].0, "config.json");
        assert_eq!(&extracted[1].1, config_payload);

        // 4. Test corruption detection
        let mut corrupted_bytes = bundle_bytes.clone();
        let last_idx = corrupted_bytes.len() - 1;
        corrupted_bytes[last_idx] ^= 0xFF; // Flip bit in trailing BLAKE3 checksum

        let corrupt_report = manager
            .verify_bundle(&corrupted_bytes)
            .expect("verification should report failure");

        assert!(!corrupt_report.is_valid);
        assert!(corrupt_report
            .failure_reason
            .unwrap()
            .contains("checksum mismatch"));
    }

    #[test]
    fn test_disaster_recovery_atomic_directory_restore() {
        let manager = DisasterRecoveryManager::new();
        let temp_dir = std::env::temp_dir().join(format!(
            "umh_test_restore_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));

        let artifacts: &[(&str, &[u8])] = &[("main.db", b"data1"), ("sub/nested.txt", b"data2")];

        let bundle = manager
            .create_bundle("b_1", "h_1", "0.1.0", artifacts, 1000)
            .expect("bundle should create");

        let count = manager
            .restore_to_directory(&bundle, &temp_dir)
            .expect("restore should succeed");

        assert_eq!(count, 2);
        assert_eq!(fs::read(temp_dir.join("main.db")).unwrap(), b"data1");
        assert_eq!(fs::read(temp_dir.join("sub/nested.txt")).unwrap(), b"data2");

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
