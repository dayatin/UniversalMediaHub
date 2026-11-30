//! End-to-end multi-root storage governance simulation drills (`FR-STR-001`, `FR-STR-005`, `FR-STR-007`, `NFR-REL-001`).

use std::fs;

use umh_storage::governance::{
    archive::ArchivePackager,
    coordinator::StorageGovernanceCoordinator,
    dedup::{DedupAction, DedupConfig, DeduplicationEngine},
    health::{DriveHealthMonitor, SmartHealthStatus, VolumeHealthRating},
    scrubber::{BitRotScrubber, HealingStatus, IntegrityStatus, ScrubberConfig},
    tiering::{StorageTier, TieringCandidate, TieringEngine, TieringPolicy},
};

fn create_temp_subpath(prefix: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "umh_drill_{prefix}_{}_{}",
        std::process::id(),
        fastrand()
    ));
    let _ = fs::create_dir_all(&path);
    path
}

fn fastrand() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64
}

#[test]
fn test_drill_bit_rot_scrubber_quarantine_and_healing() {
    let root_dir = create_temp_subpath("scrub");

    let pristine_data = b"Universal Media Hub pristine master copy 2026";
    let pristine_hash = hex::encode(blake3::hash(pristine_data).as_bytes());

    // 1. Create original healthy file
    let file_path = root_dir.join("season_finale.mkv");
    fs::write(&file_path, pristine_data).unwrap();

    // 2. Put healthy archive version in .umh-versions/
    let versions_dir = root_dir.join(".umh-versions");
    fs::create_dir_all(&versions_dir).unwrap();
    let version_file = versions_dir.join("season_finale.mkv.1700000000.vumh");
    fs::write(version_file, pristine_data).unwrap();

    // 3. Inject bit-rot corruption into on-disk file
    let rotten_data = b"Corrupted broken bytes due to mechanical bit-rot";
    fs::write(&file_path, rotten_data).unwrap();

    // 4. Run scrubber session
    let scrubber = BitRotScrubber::new(ScrubberConfig {
        buffer_size_bytes: 4096,
        max_bytes_per_sec: 0,
        auto_quarantine: true,
        auto_heal_from_versions: true,
    });

    let files = vec![("season_finale.mkv".to_string(), pristine_hash)];
    let reports = scrubber.run_scrub_session("root_alpha", &root_dir, &files);

    assert_eq!(reports.len(), 1);
    let r = &reports[0];

    // Corrupted status confirmed
    assert!(matches!(r.status, IntegrityStatus::Corrupted { .. }));

    // Healed from version confirmed
    assert!(matches!(r.healing, HealingStatus::HealedFromVersion { .. }));

    // Content restored to pristine
    assert_eq!(fs::read(&file_path).unwrap(), pristine_data);

    // Corrupted file quarantined
    let corrupt_dir = root_dir.join(".umh-corrupt");
    assert!(corrupt_dir.is_dir());
    let quarantined: Vec<_> = fs::read_dir(corrupt_dir).unwrap().collect();
    assert_eq!(quarantined.len(), 1);

    let _ = fs::remove_dir_all(root_dir);
}

#[test]
fn test_drill_cas_deduplication_and_space_reclamation() {
    let root_dir = create_temp_subpath("dedup");

    // 200 KB test payload
    let mut payload = vec![0x55u8; 200 * 1024];
    payload[0..16].copy_from_slice(b"MASTER_RAW_VIDEO");

    let f1 = root_dir.join("camera_take_1.mov");
    let f2 = root_dir.join("camera_take_1_copy.mov");

    fs::write(&f1, &payload).unwrap();
    fs::write(&f2, &payload).unwrap();

    let dedup = DeduplicationEngine::new(DedupConfig {
        min_file_size_bytes: 64 * 1024,
        enable_hardlink_consolidation: true,
    });

    // Ingest file 1 (Unique)
    let act1 = dedup.process_file(&f1, 1000).unwrap();
    assert_eq!(act1, DedupAction::Unique);

    // Ingest file 2 (Duplicate -> consolidated)
    let act2 = dedup.process_file(&f2, 1010).unwrap();
    assert!(matches!(
        act2,
        DedupAction::HardlinkConsolidated { .. } | DedupAction::VirtualCasReferenced { .. }
    ));

    // Verify stats
    let stats = dedup.get_statistics();
    assert_eq!(stats.total_scanned_files, 2);
    assert_eq!(stats.unique_blobs, 1);
    assert_eq!(stats.duplicate_files_count, 1);
    assert_eq!(stats.bytes_saved, 200 * 1024);

    let _ = fs::remove_dir_all(root_dir);
}

#[test]
fn test_drill_tiering_watermark_migration_across_volumes() {
    let base_dir = create_temp_subpath("tiering_drill");
    let nvme_root = base_dir.join("fast_nvme");
    let archive_root = base_dir.join("cold_archive");
    fs::create_dir_all(&nvme_root).unwrap();
    fs::create_dir_all(&archive_root).unwrap();

    // Create 15 MB cold video on NVMe root
    let cold_file = nvme_root.join("old_movie_2015.mkv");
    let payload = vec![0xAAu8; 15 * 1024 * 1024];
    fs::write(&cold_file, &payload).unwrap();

    let policy = TieringPolicy {
        high_watermark_pct: 80.0,
        low_watermark_pct: 50.0,
        cold_inactivity_threshold_sec: 1000,
        min_migration_size_bytes: 1024,
    };
    let engine = TieringEngine::new(policy);

    let candidates = vec![TieringCandidate {
        relative_path: "old_movie_2015.mkv".to_string(),
        size_bytes: 15 * 1024 * 1024,
        last_accessed_sec: 100, // Very cold
    }];

    // Current NVMe used: 18 MB / 20 MB = 90% full (> 80% watermark)
    let actions = engine
        .rebalance_volume(
            "root_nvme",
            &nvme_root,
            StorageTier::Tier0FastNvme,
            "root_archive",
            &archive_root,
            StorageTier::Tier3ColdArchive,
            candidates,
            18 * 1024 * 1024,
            20 * 1024 * 1024,
            1_000_000,
        )
        .unwrap();

    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].relative_path, "old_movie_2015.mkv");

    // File migrated to archive, removed from NVMe
    assert!(!cold_file.exists());
    let target_migrated = archive_root.join("old_movie_2015.mkv");
    assert!(target_migrated.is_file());
    assert_eq!(
        fs::metadata(target_migrated).unwrap().len(),
        15 * 1024 * 1024
    );

    let _ = fs::remove_dir_all(base_dir);
}

#[test]
fn test_drill_quota_enforcement_and_reclamation() {
    let engine = TieringEngine::new(TieringPolicy::default());

    // 50 MB hard quota, 30 MB currently used
    engine.set_root_quota("root_limited", Some(50 * 1024 * 1024), 30 * 1024 * 1024);

    // 1. Authorized write of 12 MB (total 42 MB / 50 MB = 84% -> soft warning triggered)
    assert!(engine
        .verify_write_quota("root_limited", 12 * 1024 * 1024)
        .is_ok());
    engine.record_write("root_limited", 12 * 1024 * 1024);

    let state = engine.get_quota_state("root_limited").unwrap();
    assert!(state.soft_warning_triggered);
    assert!(!state.hard_limit_reached);

    // 2. Reject write of 10 MB (would exceed 50 MB limit)
    assert!(engine
        .verify_write_quota("root_limited", 10 * 1024 * 1024)
        .is_err());

    // 3. Reclaim 20 MB (total 22 MB / 50 MB = 44%)
    engine.record_release("root_limited", 20 * 1024 * 1024);
    let state_after = engine.get_quota_state("root_limited").unwrap();
    assert!(!state_after.soft_warning_triggered);
    assert!(!state_after.hard_limit_reached);

    // 4. Now the 10 MB write succeeds
    assert!(engine
        .verify_write_quota("root_limited", 10 * 1024 * 1024)
        .is_ok());
}

#[test]
fn test_drill_drive_health_and_failure_telemetry() {
    let monitor = DriveHealthMonitor::new();
    let path = std::env::temp_dir();

    // Normal drive
    let normal = monitor.probe_volume_health(
        "root_disk",
        &path,
        1_000_000,
        800_000,
        false,
        Some(SmartHealthStatus::Passed),
        Some(0),
        1000,
    );
    assert_eq!(normal.rating, VolumeHealthRating::Healthy);

    // Drive reports I/O error
    monitor.record_io_error("root_disk");
    let cautioned = monitor.probe_volume_health(
        "root_disk",
        &path,
        1_000_000,
        800_000,
        false,
        Some(SmartHealthStatus::Passed),
        Some(0),
        1010,
    );
    assert_eq!(cautioned.rating, VolumeHealthRating::Caution);

    // Drive reports S.M.A.R.T. failure
    let critical = monitor.probe_volume_health(
        "root_disk",
        &path,
        1_000_000,
        800_000,
        false,
        Some(SmartHealthStatus::Failing),
        Some(500),
        1020,
    );
    assert_eq!(critical.rating, VolumeHealthRating::Critical);
}

#[test]
fn test_drill_cold_archive_bundle_integrity_and_restore() {
    let base_dir = create_temp_subpath("archive_drill");
    let src = base_dir.join("src");
    let dst = base_dir.join("dst");
    let archive = base_dir.join("bundle.umh-archive");
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&dst).unwrap();

    let doc_content = b"Cold storage document content for historical preserve";
    fs::write(src.join("manifesto.txt"), doc_content).unwrap();

    let files = vec!["manifesto.txt".to_string()];

    // 1. Package
    let manifest = ArchivePackager::create_archive(
        &src,
        &files,
        &archive,
        "Historical Archive",
        1_700_000_000,
    )
    .unwrap();
    assert_eq!(manifest.total_files, 1);

    // 2. Verify
    let verified = ArchivePackager::verify_archive(&archive).unwrap();
    assert_eq!(verified.archive_id, manifest.archive_id);

    // 3. Extract
    let count = ArchivePackager::extract_archive(&archive, &dst).unwrap();
    assert_eq!(count, 1);
    assert_eq!(fs::read(dst.join("manifesto.txt")).unwrap(), doc_content);

    let _ = fs::remove_dir_all(base_dir);
}

#[test]
fn test_drill_playback_aware_throttling_lifecycle() {
    let coordinator = StorageGovernanceCoordinator::default();

    assert!(!coordinator.is_throttled());

    coordinator.notify_playback_started();
    assert!(coordinator.is_throttled());

    coordinator.notify_playback_stopped();
    assert!(!coordinator.is_throttled());
}
