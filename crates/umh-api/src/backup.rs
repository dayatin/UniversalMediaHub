//! Encrypted Disaster Recovery Snapshots, Verified Restoration & Backup Scheduler (`Subphase 7.2.1`).
//!
//! Creates Argon2id + ChaCha20-Poly1305 encrypted `UMHENCB1` archives packing a lock-free
//! `VACUUM INTO` SQLite snapshot of `umh.db`, the host `identity.seed`, and `config.json`,
//! immediately verifies ciphertext decryption + BLAKE3 integrity, and supports atomic bare-metal
//! restore onto a fresh or wiped `UMH_DATA_DIR`.

#![forbid(unsafe_code)]

use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::{error, info, warn};
use umh_core::diagnostics::{DisasterRecoveryManager, RestoreValidationReport};
use umh_core::error::UMHError;
use umh_crypto::{
    decrypt_backup_bundle, encrypt_backup_bundle, is_encrypted_backup_archive, BackupKdfParams,
};
use umh_storage::db::SqliteDb;

static BACKUP_TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Runtime configuration governing automated encrypted backup snapshots.
#[derive(Debug, Clone)]
pub struct BackupScheduleConfig {
    /// Whether periodic background encrypted snapshots are enabled.
    pub enabled: bool,
    /// Interval between scheduled snapshots in seconds (default `86400` = 24h).
    pub interval_secs: u64,
    /// Number of rolling encrypted `.umh-backup.enc` files to retain in `backup_dir`.
    pub retention_count: usize,
    /// Target directory where encrypted snapshot archives are stored.
    pub backup_dir: PathBuf,
    /// Mandatory AEAD passphrase protecting backups (`UMH_BACKUP_PASSPHRASE`).
    pub passphrase: Option<String>,
}

impl BackupScheduleConfig {
    /// Parses scheduled backup settings from environment variables.
    #[must_use]
    pub fn from_env(data_dir: &Path) -> Self {
        let enabled = std::env::var("UMH_BACKUP_ENABLED")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);

        let interval_secs = std::env::var("UMH_BACKUP_INTERVAL_SECS")
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .or_else(|| {
                std::env::var("UMH_BACKUP_INTERVAL_HOURS")
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .map(|h| h.saturating_mul(3600))
            })
            .unwrap_or(86_400)
            .max(60);

        let retention_count = std::env::var("UMH_BACKUP_RETENTION_COUNT")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(7)
            .max(1);

        let backup_dir = std::env::var("UMH_BACKUP_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.join("backups"));

        let passphrase = std::env::var("UMH_BACKUP_PASSPHRASE")
            .ok()
            .map(|s| s.trim_end_matches(['\r', '\n']).to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                std::env::var("UMH_BACKUP_PASSPHRASE_FILE")
                    .ok()
                    .filter(|p| !p.trim().is_empty())
                    .and_then(|p| fs::read_to_string(p.trim()).ok())
                    .map(|s| s.trim_end_matches(['\r', '\n']).to_string())
                    .filter(|s| !s.is_empty())
            });

        Self {
            enabled,
            interval_secs,
            retention_count,
            backup_dir,
            passphrase,
        }
    }
}

/// Summary of an encrypted backup archive on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSnapshotMetadata {
    /// Archive filename (e.g., `umh_backup_17966...umh-backup.enc`).
    pub filename: String,
    /// Full path on disk.
    pub path: String,
    /// Compressed/encrypted archive size in bytes.
    pub size_bytes: u64,
    /// Creation timestamp in Unix epoch seconds.
    pub created_at_utc_secs: u64,
}

/// Result returned when creating and verifying an encrypted host snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedBackupResult {
    /// Unique bundle identifier embedded in the verified manifest.
    pub bundle_id: String,
    /// Optional path written on disk when persisted to a backup directory/file.
    pub archive_path: Option<String>,
    /// Total encrypted archive size in bytes.
    pub size_bytes: u64,
    /// UTC creation timestamp in epoch milliseconds.
    pub created_at_utc_ms: u64,
    /// Artifacts packed inside the encrypted snapshot.
    pub artifacts: Vec<String>,
    /// True after immediate self-decryption & BLAKE3 verification passed.
    pub verified: bool,
    /// Raw encrypted `UMHENCB1` archive bytes (omitted from HTTP JSON unless serialized explicitly).
    #[serde(skip)]
    pub archive_bytes: Vec<u8>,
}

/// Summary report returned after restoring an encrypted `UMHENCB1` backup to a target `UMH_DATA_DIR`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreFromEncryptedReport {
    /// Bundle ID extracted from the decrypted manifest.
    pub bundle_id: String,
    /// Original Primary Hub ID recorded at snapshot time.
    pub primary_hub_id: String,
    /// Files restored into the target directory.
    pub restored_files: Vec<String>,
    /// Result of opening the restored SQLite database and running `PRAGMA quick_check`.
    pub database_integrity_ok: bool,
    /// Target `UMH_DATA_DIR` where files were restored.
    pub restored_data_dir: String,
    /// Snapshot creation timestamp in epoch milliseconds.
    pub created_at_utc_ms: u64,
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn set_owner_only_permissions(_path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(_path, fs::Permissions::from_mode(0o600));
    }
}

fn write_file_atomic(target: &Path, bytes: &[u8], restrict_perms: bool) -> Result<(), UMHError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            UMHError::StorageIo(format!(
                "Failed creating directory {}: {e}",
                parent.display()
            ))
        })?;
    }
    let seq = BACKUP_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(
        ".{}.tmp.{}.{}",
        target
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("umh_backup"),
        std::process::id(),
        seq
    );
    let tmp_path = target.with_file_name(tmp_name);
    fs::write(&tmp_path, bytes).map_err(|e| {
        UMHError::StorageIo(format!(
            "Failed writing temporary file {}: {e}",
            tmp_path.display()
        ))
    })?;
    if restrict_perms {
        set_owner_only_permissions(&tmp_path);
    }
    if target.exists() {
        let _ = fs::remove_file(target);
    }
    fs::rename(&tmp_path, target).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        UMHError::StorageIo(format!(
            "Failed finalizing atomic write {}: {e}",
            target.display()
        ))
    })?;
    if restrict_perms {
        set_owner_only_permissions(target);
    }
    Ok(())
}

/// Captures a live consistent SQLite snapshot byte vector using `VACUUM INTO` if `state.db` is active.
pub async fn capture_live_sqlite_bytes(state: &AppState) -> Result<Option<Vec<u8>>, UMHError> {
    let Some(ref db) = state.db else {
        return Ok(None);
    };

    let seq = BACKUP_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_db =
        std::env::temp_dir().join(format!("umh_vacuum_snap_{}_{}.db", std::process::id(), seq));
    if tmp_db.exists() {
        let _ = fs::remove_file(&tmp_db);
    }

    db.vacuum_into(&tmp_db).await?;
    let bytes = fs::read(&tmp_db).map_err(|e| {
        let _ = fs::remove_file(&tmp_db);
        UMHError::StorageIo(format!(
            "Failed reading SQLite snapshot {}: {e}",
            tmp_db.display()
        ))
    })?;
    let _ = fs::remove_file(&tmp_db);
    Ok(Some(bytes))
}

/// Builds, encrypts (`UMHENCB1`), and verifies a host snapshot archive packing `umh.db`, `identity.seed`, and config.
///
/// # Errors
/// Returns `UMHError` if passphrase is empty, SQLite snapshot fails, encryption fails, or self-verification fails.
pub async fn create_encrypted_host_backup(
    state: &AppState,
    passphrase: &str,
    output_dir: Option<&Path>,
    kdf_params: BackupKdfParams,
    retention_count: usize,
) -> Result<EncryptedBackupResult, UMHError> {
    if passphrase.is_empty() {
        state.telemetry.record_backup_failure();
        return Err(UMHError::Crypto(
            "Mandatory AEAD passphrase missing for encrypted backup".to_string(),
        ));
    }

    let now_ms = now_epoch_ms();
    let seq = BACKUP_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let bundle_id = format!("umh_backup_{now_ms}_{seq}");
    let host_id = state.device_id();

    let config_bytes = serde_json::to_vec_pretty(&state.config)
        .map_err(|e| UMHError::Internal(format!("Failed serializing config snapshot: {e}")))?;
    let identity_meta = serde_json::json!({
        "device_id": host_id,
        "signing_public_hex": hex::encode(state.device_keypair.signing_public()),
        "node_role": state.node_role().as_str(),
    });
    let identity_meta_bytes = serde_json::to_vec_pretty(&identity_meta)
        .map_err(|e| UMHError::Internal(format!("Failed serializing identity meta: {e}")))?;

    let seed_path = state.data_dir.join("identity.seed");
    let seed_bytes = fs::read(&seed_path).ok().filter(|b| b.len() == 32);

    let db_bytes = match capture_live_sqlite_bytes(state).await {
        Ok(Some(b)) => b,
        Ok(None) => {
            state.telemetry.record_backup_failure();
            return Err(UMHError::Database(
                "No initialized SQLite database attached to host state for full snapshot"
                    .to_string(),
            ));
        }
        Err(e) => {
            state.telemetry.record_backup_failure();
            return Err(e);
        }
    };

    let mut artifacts: Vec<(&str, &[u8])> = vec![
        ("umh.db", &db_bytes),
        ("config.json", &config_bytes),
        ("device_identity.json", &identity_meta_bytes),
    ];
    if let Some(ref sb) = seed_bytes {
        artifacts.push(("identity.seed", sb.as_slice()));
    }

    let plaintext_bundle = match state.diagnostics.create_backup(
        &bundle_id,
        &host_id,
        env!("CARGO_PKG_VERSION"),
        &artifacts,
        now_ms,
    ) {
        Ok(b) => b,
        Err(e) => {
            state.telemetry.record_backup_failure();
            return Err(e);
        }
    };

    let encrypted_bytes = match encrypt_backup_bundle(passphrase, &plaintext_bundle, kdf_params) {
        Ok(enc) => enc,
        Err(e) => {
            state.telemetry.record_backup_failure();
            return Err(e);
        }
    };

    // Mandatory post-create verification (decryption + per-artifact BLAKE3) before reporting success.
    let report = match verify_encrypted_backup_archive(&encrypted_bytes, passphrase) {
        Ok(r) if r.is_valid => r,
        Ok(r) => {
            state.telemetry.record_backup_failure();
            return Err(UMHError::Internal(format!(
                "Backup self-verification failed: {}",
                r.failure_reason.unwrap_or_default()
            )));
        }
        Err(e) => {
            state.telemetry.record_backup_failure();
            return Err(e);
        }
    };

    let archive_path = if let Some(dir) = output_dir {
        let file_path = dir.join(format!("{bundle_id}.umh-backup.enc"));
        write_file_atomic(&file_path, &encrypted_bytes, true)?;
        if retention_count > 0 {
            let _ = prune_old_backups(dir, retention_count);
        }
        Some(file_path.display().to_string())
    } else {
        None
    };

    let size_bytes = encrypted_bytes.len() as u64;
    state
        .telemetry
        .record_backup_success(now_ms / 1000, size_bytes);

    Ok(EncryptedBackupResult {
        bundle_id,
        archive_path,
        size_bytes,
        created_at_utc_ms: now_ms,
        artifacts: report.artifacts_found,
        verified: true,
        archive_bytes: encrypted_bytes,
    })
}

/// Decrypts an `UMHENCB1` archive and validates its inner `UMHBACK1` manifest & BLAKE3 checksums.
///
/// # Errors
/// Returns `UMHError` if decryption or BLAKE3 validation fails.
pub fn verify_encrypted_backup_archive(
    archive_bytes: &[u8],
    passphrase: &str,
) -> Result<RestoreValidationReport, UMHError> {
    if !is_encrypted_backup_archive(archive_bytes) {
        return Err(UMHError::Crypto(
            "Archive is not an encrypted UMHENCB1 snapshot".to_string(),
        ));
    }
    let plaintext = decrypt_backup_bundle(passphrase, archive_bytes)?;
    DisasterRecoveryManager::new().verify_bundle(&plaintext)
}

/// Decrypts, validates, checks SQLite integrity, and atomically restores `umh.db`, `identity.seed`,
/// and `config.snapshot.json` into `target_data_dir`.
///
/// # Errors
/// Returns `UMHError` if decryption fails, SQLite quick_check fails, or disk I/O fails.
pub async fn restore_encrypted_host_backup(
    archive_bytes: &[u8],
    passphrase: &str,
    target_data_dir: &Path,
) -> Result<RestoreFromEncryptedReport, UMHError> {
    if !is_encrypted_backup_archive(archive_bytes) {
        return Err(UMHError::Crypto(
            "Restore input must be a passphrase-encrypted UMHENCB1 archive".to_string(),
        ));
    }

    let plaintext = decrypt_backup_bundle(passphrase, archive_bytes)?;
    let dr_mgr = DisasterRecoveryManager::new();
    let report = dr_mgr.verify_bundle(&plaintext)?;
    if !report.is_valid {
        return Err(UMHError::Internal(format!(
            "Decrypted backup bundle failed integrity verification: {}",
            report.failure_reason.unwrap_or_default()
        )));
    }

    let artifacts = dr_mgr.extract_artifacts(&plaintext)?;
    let db_bytes = artifacts
        .iter()
        .find(|(name, _)| name == "umh.db" || name == "database_snapshot.db")
        .map(|(_, data)| data.as_slice())
        .ok_or_else(|| UMHError::Database("Backup archive missing umh.db artifact".to_string()))?;

    // Validate restored SQLite database in an isolated staging file before replacing target_data_dir.
    let seq = BACKUP_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let verify_db_path = std::env::temp_dir().join(format!(
        "umh_restore_verify_{}_{}.db",
        std::process::id(),
        seq
    ));
    write_file_atomic(&verify_db_path, db_bytes, true)?;

    let verify_db = SqliteDb::open_file(&verify_db_path).await?;
    let quick_check_res = verify_db.quick_check().await;
    verify_db.close().await;
    let _ = fs::remove_file(&verify_db_path);
    let _ = fs::remove_file(verify_db_path.with_extension("db-wal"));
    let _ = fs::remove_file(verify_db_path.with_extension("db-shm"));

    let db_ok = quick_check_res?;
    if !db_ok {
        return Err(UMHError::Database(
            "Restored SQLite database failed PRAGMA quick_check integrity validation".to_string(),
        ));
    }

    fs::create_dir_all(target_data_dir).map_err(|e| {
        UMHError::StorageIo(format!(
            "Failed creating restore target directory {}: {e}",
            target_data_dir.display()
        ))
    })?;

    // Remove stale WAL/SHM sidecars so SQLite never replays old WAL frames onto the restored DB.
    let target_db = target_data_dir.join("umh.db");
    for suffix in ["umh.db-wal", "umh.db-shm"] {
        let stale = target_data_dir.join(suffix);
        if stale.exists() {
            let _ = fs::remove_file(stale);
        }
    }

    let mut restored_files = Vec::new();
    write_file_atomic(&target_db, db_bytes, true)?;
    restored_files.push("umh.db".to_string());

    if let Some((_, seed_bytes)) = artifacts.iter().find(|(n, _)| n == "identity.seed") {
        if seed_bytes.len() == 32 {
            let target_seed = target_data_dir.join("identity.seed");
            write_file_atomic(&target_seed, seed_bytes, true)?;
            restored_files.push("identity.seed".to_string());
        }
    }

    if let Some((_, cfg_bytes)) = artifacts.iter().find(|(n, _)| n == "config.json") {
        let target_cfg = target_data_dir.join("config.snapshot.json");
        write_file_atomic(&target_cfg, cfg_bytes, true)?;
        restored_files.push("config.snapshot.json".to_string());
    }

    Ok(RestoreFromEncryptedReport {
        bundle_id: report.bundle_id,
        primary_hub_id: report.primary_hub_id,
        restored_files,
        database_integrity_ok: true,
        restored_data_dir: target_data_dir.display().to_string(),
        created_at_utc_ms: report.created_at_utc_ms,
    })
}

/// Lists encrypted `.umh-backup.enc` snapshots in a directory sorted newest first.
#[must_use]
pub fn list_backup_snapshots(backup_dir: &Path) -> Vec<BackupSnapshotMetadata> {
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("enc") {
            continue;
        }
        let fname = entry.file_name().to_string_lossy().to_string();
        if !fname.ends_with(".umh-backup.enc") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let created_secs = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        list.push(BackupSnapshotMetadata {
            filename: fname,
            path: path.display().to_string(),
            size_bytes: meta.len(),
            created_at_utc_secs: created_secs,
        });
    }
    list.sort_by(|a, b| {
        b.created_at_utc_secs
            .cmp(&a.created_at_utc_secs)
            .then_with(|| b.filename.cmp(&a.filename))
    });
    list
}

/// Deletes oldest `.umh-backup.enc` archives exceeding `retention_count`.
pub fn prune_old_backups(backup_dir: &Path, retention_count: usize) -> usize {
    if retention_count == 0 {
        return 0;
    }
    let snapshots = list_backup_snapshots(backup_dir);
    let mut removed = 0;
    for old in snapshots.into_iter().skip(retention_count) {
        if fs::remove_file(&old.path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Spawns a periodic background task producing verified encrypted backup snapshots on schedule.
pub fn spawn_backup_scheduler(state: AppState, config: BackupScheduleConfig) {
    if !config.enabled {
        return;
    }
    let Some(passphrase) = config.passphrase.clone() else {
        warn!(
            "UMH_BACKUP_ENABLED=true but neither UMH_BACKUP_PASSPHRASE nor UMH_BACKUP_PASSPHRASE_FILE is configured; refusing unencrypted scheduled backups"
        );
        return;
    };

    let backup_dir = config.backup_dir.clone();
    let interval_secs = config.interval_secs;
    let retention = config.retention_count;
    info!(
        interval_secs,
        retention,
        backup_dir = %backup_dir.display(),
        "Starting encrypted backup scheduler (Argon2id + ChaCha20-Poly1305)"
    );

    tokio::spawn(async move {
        // Initial delay avoids adding load spikes right during cold boot.
        tokio::time::sleep(Duration::from_secs(30)).await;
        let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));
        loop {
            ticker.tick().await;
            match create_encrypted_host_backup(
                &state,
                &passphrase,
                Some(&backup_dir),
                BackupKdfParams::default(),
                retention,
            )
            .await
            {
                Ok(res) => {
                    info!(
                        bundle_id = %res.bundle_id,
                        size_bytes = res.size_bytes,
                        path = ?res.archive_path,
                        "Scheduled encrypted backup created and verified"
                    );
                }
                Err(err) => {
                    error!(error = %err, "Scheduled encrypted backup failed");
                }
            }
        }
    });
}
