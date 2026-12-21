//! Background file integrity verification engine and periodic BLAKE3 bit-rot scrubber (`FR-STR-005`, `NFR-REL-001`).

use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, RwLock,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tracing::{error, info, warn};
use umh_core::error::UMHError;

/// Result of an individual file integrity check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntegrityStatus {
    /// File is healthy; calculated BLAKE3 matches expected hash.
    Healthy,
    /// File content has decayed or been altered (bit-rot detected).
    Corrupted {
        /// Expected BLAKE3 hash from catalog/manifest.
        expected_hash: String,
        /// Actual calculated BLAKE3 hash from disk.
        actual_hash: String,
    },
    /// File could not be read or opened.
    ReadError(String),
}

/// Recovery action taken when corruption is detected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealingStatus {
    /// Successfully healed by restoring an identical historical version.
    HealedFromVersion {
        /// Path to the archive version used for recovery.
        version_source: String,
    },
    /// Quarantined to `.umh-corrupt` because no healthy local version exists.
    UnresolvedQuarantined {
        /// Quarantine destination path.
        quarantine_path: String,
    },
    /// File was not corrupted; no healing necessary.
    NotRequired,
}

/// Verification report for an individual file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileIntegrityReport {
    /// Relative path within storage root.
    pub relative_path: String,
    /// Absolute host path.
    pub host_path: String,
    /// Size in bytes.
    pub size_bytes: u64,
    /// Calculated BLAKE3 hash.
    pub calculated_hash: String,
    /// Integrity evaluation.
    pub status: IntegrityStatus,
    /// Healing action performed.
    pub healing: HealingStatus,
    /// Timestamp of inspection in Unix seconds.
    pub inspected_at: u64,
}

/// Real-time progress and telemetry of an ongoing scrub session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScrubProgress {
    /// ID of the storage root being scrubbed.
    pub root_id: String,
    /// Total files discovered for inspection.
    pub total_files: usize,
    /// Files successfully inspected so far.
    pub scanned_files: usize,
    /// Number of healthy files confirmed.
    pub healthy_files: usize,
    /// Number of corrupted files detected.
    pub corrupted_files: usize,
    /// Number of corrupted files successfully healed.
    pub healed_files: usize,
    /// Total bytes scanned.
    pub scanned_bytes: u64,
    /// Total bytes in scope for the session.
    pub total_bytes: u64,
    /// Current file being inspected.
    pub current_file: Option<String>,
    /// Elapsed seconds since scrub start.
    pub elapsed_seconds: f64,
    /// Estimated throughput in MB/s.
    pub throughput_mbps: f64,
    /// Is the scrub currently running.
    pub is_running: bool,
    /// Has the scrub been aborted/cancelled.
    pub is_cancelled: bool,
}

/// Configuration for the bit-rot scrubber.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrubberConfig {
    /// Read buffer size in bytes (default: 64 KB).
    pub buffer_size_bytes: usize,
    /// Maximum scan speed in bytes per second (0 = unlimited).
    pub max_bytes_per_sec: u64,
    /// Automatically quarantine corrupted files to `.umh-corrupt`.
    pub auto_quarantine: bool,
    /// Attempt automatic healing from `.umh-versions`.
    pub auto_heal_from_versions: bool,
}

impl Default for ScrubberConfig {
    fn default() -> Self {
        Self {
            buffer_size_bytes: 64 * 1024,
            max_bytes_per_sec: 50 * 1024 * 1024, // 50 MB/s default rate-limit
            auto_quarantine: true,
            auto_heal_from_versions: true,
        }
    }
}

/// Background file integrity verification engine and bit-rot scrubber.
pub struct BitRotScrubber {
    config: ScrubberConfig,
    cancel_flag: Arc<AtomicBool>,
    throttle_active: Arc<AtomicBool>,
    progress: Arc<RwLock<ScrubProgress>>,
}

impl BitRotScrubber {
    /// Constructs a new bit-rot scrubber with configuration.
    #[must_use]
    pub fn new(config: ScrubberConfig) -> Self {
        let progress = ScrubProgress {
            root_id: String::new(),
            total_files: 0,
            scanned_files: 0,
            healthy_files: 0,
            corrupted_files: 0,
            healed_files: 0,
            scanned_bytes: 0,
            total_bytes: 0,
            current_file: None,
            elapsed_seconds: 0.0,
            throughput_mbps: 0.0,
            is_running: false,
            is_cancelled: false,
        };

        Self {
            config,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            throttle_active: Arc::new(AtomicBool::new(false)),
            progress: Arc::new(RwLock::new(progress)),
        }
    }

    /// Triggers cancellation of an ongoing scrub session.
    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
    }

    /// Sets playback throttling mode (reduces I/O consumption during active streams).
    pub fn set_throttled(&self, throttled: bool) {
        self.throttle_active.store(throttled, Ordering::SeqCst);
    }

    /// Gets current scrub progress telemetry.
    #[must_use]
    pub fn get_progress(&self) -> ScrubProgress {
        self.progress
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Computes streaming BLAKE3 checksum of a file without loading entire payload into RAM.
    ///
    /// # Errors
    /// Returns `UMHError::StorageIo` if read fails.
    pub fn compute_file_hash(
        file_path: &Path,
        buffer_size: usize,
        throttle_bps: Option<u64>,
    ) -> Result<(String, u64), UMHError> {
        let mut file = File::open(file_path).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed to open file for scrubbing {}: {e}",
                file_path.display()
            ))
        })?;

        let mut hasher = blake3::Hasher::new();
        let mut buffer = vec![0u8; buffer_size.max(4096)];
        let mut total_bytes = 0u64;

        loop {
            let n = file.read(&mut buffer).map_err(|e| {
                UMHError::StorageIo(format!(
                    "I/O read error while scrubbing {}: {e}",
                    file_path.display()
                ))
            })?;

            if n == 0 {
                break;
            }

            hasher.update(&buffer[..n]);
            total_bytes += n as u64;

            if let Some(limit) = throttle_bps {
                if limit > 0 {
                    let sleep_ms = (n as f64 / limit as f64 * 1000.0) as u64;
                    if sleep_ms > 0 {
                        std::thread::sleep(Duration::from_millis(sleep_ms.min(50)));
                    }
                }
            }
        }

        let hash_hex = hex::encode(hasher.finalize().as_bytes());
        Ok((hash_hex, total_bytes))
    }

    /// Verifies a single file against its expected baseline BLAKE3 hash.
    ///
    /// Handles quarantine and auto-healing if bit-rot is detected.
    pub fn scrub_file(
        &self,
        root_dir: &Path,
        relative_path: &str,
        expected_hash: &str,
    ) -> FileIntegrityReport {
        let host_path = root_dir.join(relative_path);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        let throttle_bps = if self.throttle_active.load(Ordering::SeqCst) {
            Some(5 * 1024 * 1024) // 5 MB/s during media playback
        } else if self.config.max_bytes_per_sec > 0 {
            Some(self.config.max_bytes_per_sec)
        } else {
            None
        };

        let (calc_hash, size) = match Self::compute_file_hash(
            &host_path,
            self.config.buffer_size_bytes,
            throttle_bps,
        ) {
            Ok(res) => res,
            Err(e) => {
                return FileIntegrityReport {
                    relative_path: relative_path.to_string(),
                    host_path: host_path.to_string_lossy().to_string(),
                    size_bytes: 0,
                    calculated_hash: String::new(),
                    status: IntegrityStatus::ReadError(e.to_string()),
                    healing: HealingStatus::NotRequired,
                    inspected_at: now,
                };
            }
        };

        if calc_hash.eq_ignore_ascii_case(expected_hash) {
            FileIntegrityReport {
                relative_path: relative_path.to_string(),
                host_path: host_path.to_string_lossy().to_string(),
                size_bytes: size,
                calculated_hash: calc_hash,
                status: IntegrityStatus::Healthy,
                healing: HealingStatus::NotRequired,
                inspected_at: now,
            }
        } else {
            warn!(
                file = %relative_path,
                expected = %expected_hash,
                actual = %calc_hash,
                "BIT-ROT CORRUPTION DETECTED"
            );

            let healing = if self.config.auto_quarantine {
                self.handle_corruption(
                    root_dir,
                    relative_path,
                    &host_path,
                    expected_hash,
                    &calc_hash,
                    now,
                )
            } else {
                HealingStatus::NotRequired
            };

            FileIntegrityReport {
                relative_path: relative_path.to_string(),
                host_path: host_path.to_string_lossy().to_string(),
                size_bytes: size,
                calculated_hash: calc_hash.clone(),
                status: IntegrityStatus::Corrupted {
                    expected_hash: expected_hash.to_string(),
                    actual_hash: calc_hash,
                },
                healing,
                inspected_at: now,
            }
        }
    }

    /// Handles corruption by quarantining the bad file and searching for a healthy revision.
    fn handle_corruption(
        &self,
        root_dir: &Path,
        relative_path: &str,
        host_path: &Path,
        expected_hash: &str,
        actual_hash: &str,
        timestamp: u64,
    ) -> HealingStatus {
        let corrupt_dir = root_dir.join(".umh-corrupt");
        let _ = fs::create_dir_all(&corrupt_dir);

        let file_stem = host_path
            .file_name()
            .map_or("file", |s| s.to_str().unwrap_or("file"));
        let quarantine_filename = format!("{timestamp}_{file_stem}_{actual_hash}.corrupt");
        let quarantine_path = corrupt_dir.join(&quarantine_filename);

        // Quarantine the corrupted file
        if let Err(e) = fs::rename(host_path, &quarantine_path) {
            error!(error = %e, "Failed to move corrupted file to quarantine");
            return HealingStatus::UnresolvedQuarantined {
                quarantine_path: quarantine_path.to_string_lossy().to_string(),
            };
        }

        // Attempt healing from .umh-versions if enabled
        if self.config.auto_heal_from_versions {
            let versions_dir = root_dir.join(".umh-versions");
            if versions_dir.is_dir() {
                if let Ok(entries) = fs::read_dir(&versions_dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            if name.starts_with(relative_path) && name.ends_with(".vumh") {
                                // Check if this version matches the expected hash
                                if let Ok((v_hash, _)) = Self::compute_file_hash(
                                    &path,
                                    self.config.buffer_size_bytes,
                                    None,
                                ) {
                                    if v_hash.eq_ignore_ascii_case(expected_hash) {
                                        // Restore from healthy version!
                                        if let Err(e) = fs::copy(&path, host_path) {
                                            error!(error = %e, "Failed to restore file from healthy version");
                                        } else {
                                            info!(
                                                file = %relative_path,
                                                version = %path.display(),
                                                "BIT-ROT AUTO-HEALED FROM HISTORICAL VERSION"
                                            );
                                            return HealingStatus::HealedFromVersion {
                                                version_source: path.to_string_lossy().to_string(),
                                            };
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        HealingStatus::UnresolvedQuarantined {
            quarantine_path: quarantine_path.to_string_lossy().to_string(),
        }
    }

    /// Executes a full scrub over a list of relative paths and their expected hashes.
    pub fn run_scrub_session(
        &self,
        root_id: &str,
        root_dir: &Path,
        files_to_scrub: &[(String, String)], // (relative_path, expected_hash)
    ) -> Vec<FileIntegrityReport> {
        self.cancel_flag.store(false, Ordering::SeqCst);
        let start_time = Instant::now();

        {
            let mut prog = self
                .progress
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            prog.root_id = root_id.to_string();
            prog.total_files = files_to_scrub.len();
            prog.scanned_files = 0;
            prog.healthy_files = 0;
            prog.corrupted_files = 0;
            prog.healed_files = 0;
            prog.scanned_bytes = 0;
            prog.is_running = true;
            prog.is_cancelled = false;
        }

        let mut reports = Vec::with_capacity(files_to_scrub.len());

        for (rel_path, expected_hash) in files_to_scrub {
            if self.cancel_flag.load(Ordering::SeqCst) {
                let mut prog = self
                    .progress
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                prog.is_running = false;
                prog.is_cancelled = true;
                break;
            }

            {
                let mut prog = self
                    .progress
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                prog.current_file = Some(rel_path.clone());
            }

            let report = self.scrub_file(root_dir, rel_path, expected_hash);

            {
                let mut prog = self
                    .progress
                    .write()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                prog.scanned_files += 1;
                prog.scanned_bytes += report.size_bytes;

                match &report.status {
                    IntegrityStatus::Healthy => prog.healthy_files += 1,
                    IntegrityStatus::Corrupted { .. } => {
                        prog.corrupted_files += 1;
                        if matches!(report.healing, HealingStatus::HealedFromVersion { .. }) {
                            prog.healed_files += 1;
                        }
                    }
                    IntegrityStatus::ReadError(_) => {}
                }

                prog.elapsed_seconds = start_time.elapsed().as_secs_f64();
                if prog.elapsed_seconds > 0.0 {
                    let mb = prog.scanned_bytes as f64 / (1024.0 * 1024.0);
                    prog.throughput_mbps = mb / prog.elapsed_seconds;
                }
            }

            reports.push(report);
        }

        {
            let mut prog = self
                .progress
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            prog.is_running = false;
            prog.current_file = None;
            prog.elapsed_seconds = start_time.elapsed().as_secs_f64();
        }

        reports
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_file_hash_and_healthy_scrub() {
        let temp_dir = std::env::temp_dir().join(format!("umh_test_scrub_{}", std::process::id()));
        let _ = fs::create_dir_all(&temp_dir);

        let test_file = temp_dir.join("healthy.txt");
        let content = b"Universal Media Hub Bit-Rot Integrity Test Content";
        let mut f = File::create(&test_file).unwrap();
        f.write_all(content).unwrap();
        drop(f);

        let expected_hash = hex::encode(blake3::hash(content).as_bytes());

        let scrubber = BitRotScrubber::new(ScrubberConfig {
            buffer_size_bytes: 1024,
            max_bytes_per_sec: 0,
            auto_quarantine: true,
            auto_heal_from_versions: true,
        });

        let report = scrubber.scrub_file(&temp_dir, "healthy.txt", &expected_hash);
        assert_eq!(report.status, IntegrityStatus::Healthy);
        assert_eq!(report.healing, HealingStatus::NotRequired);
        assert_eq!(report.calculated_hash, expected_hash);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_bit_rot_detection_quarantine_and_auto_heal() {
        let temp_dir = std::env::temp_dir().join(format!("umh_test_rot_{}", std::process::id()));
        let _ = fs::create_dir_all(&temp_dir);

        let original_content = b"Original pristine file content before decay";
        let expected_hash = hex::encode(blake3::hash(original_content).as_bytes());

        // Setup healthy archive version in .umh-versions
        let versions_dir = temp_dir.join(".umh-versions");
        let _ = fs::create_dir_all(&versions_dir);
        let version_path = versions_dir.join("corrupted.txt.1700000000.vumh");
        let mut v_file = File::create(&version_path).unwrap();
        v_file.write_all(original_content).unwrap();
        drop(v_file);

        // Create file with bit-rot (altered bytes)
        let file_path = temp_dir.join("corrupted.txt");
        let decayed_content = b"Corrupted rotten file content due to bit decay";
        let mut f = File::create(&file_path).unwrap();
        f.write_all(decayed_content).unwrap();
        drop(f);

        let scrubber = BitRotScrubber::new(ScrubberConfig {
            buffer_size_bytes: 1024,
            max_bytes_per_sec: 0,
            auto_quarantine: true,
            auto_heal_from_versions: true,
        });

        let report = scrubber.scrub_file(&temp_dir, "corrupted.txt", &expected_hash);

        // Verify corruption detected
        assert!(matches!(report.status, IntegrityStatus::Corrupted { .. }));

        // Verify healed from version
        assert!(matches!(
            report.healing,
            HealingStatus::HealedFromVersion { .. }
        ));

        // Verify original file restored to pristine content
        let restored_content = fs::read(&file_path).unwrap();
        assert_eq!(restored_content, original_content);

        // Verify corrupted file moved to .umh-corrupt
        let corrupt_dir = temp_dir.join(".umh-corrupt");
        assert!(corrupt_dir.is_dir());
        let corrupt_entries: Vec<_> = fs::read_dir(&corrupt_dir).unwrap().collect();
        assert_eq!(corrupt_entries.len(), 1);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
