//! Unit and integration test suite for `StorageStudioManager` (`FR-STR-001`, `FR-STR-002`, `FR-STR-005`, `FR-STR-007`).

use std::fs;
use umh_storage::{
    EnrollRootRequest, StorageAccessMode, StorageClass, StorageRootStatus, StorageStudioManager,
    UpdateRootRequest,
};

#[tokio::test]
async fn test_storage_studio_manager_enrollment_and_crud() {
    let temp_base = std::env::temp_dir().join(format!("umh_test_root_{}", std::process::id()));
    let _ = fs::create_dir_all(&temp_base);

    let manager = StorageStudioManager::new();

    // 1. Enroll new storage root
    let req = EnrollRootRequest {
        name: "Test Vault".to_string(),
        path: temp_base.to_string_lossy().to_string(),
        storage_class: Some(StorageClass::FastNvme),
        access_mode: Some(StorageAccessMode::ReadWrite),
        quota_bytes: Some(500_000_000), // 500 MB
        versioning_enabled: Some(true),
    };

    let view = manager
        .enroll_root(req, "dev_host_primary")
        .await
        .expect("enrollment should succeed");

    assert_eq!(view.name, "Test Vault");
    assert_eq!(view.storage_class, StorageClass::FastNvme);
    assert_eq!(view.access_mode, StorageAccessMode::ReadWrite);
    assert_eq!(view.status, StorageRootStatus::Active);
    assert_eq!(view.quota_bytes, Some(500_000_000));
    assert!(view.versioning_enabled);

    // 2. Prevent duplicate path enrollment
    let dup_req = EnrollRootRequest {
        name: "Duplicate Vault".to_string(),
        path: temp_base.to_string_lossy().to_string(),
        storage_class: None,
        access_mode: None,
        quota_bytes: None,
        versioning_enabled: None,
    };
    assert!(manager
        .enroll_root(dup_req, "dev_host_primary")
        .await
        .is_err());

    // 3. List and get root
    let roots = manager.list_roots();
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].root_id, view.root_id);

    let fetched = manager.get_root(&view.root_id).expect("should find root");
    assert_eq!(fetched.root_id, view.root_id);

    // 4. Update root (mode switch to ReadOnly + status update)
    let update_req = UpdateRootRequest {
        name: Some("Renamed Vault".to_string()),
        access_mode: Some(StorageAccessMode::ReadOnly),
        status: None,
        quota_bytes: None,
        versioning_enabled: Some(false),
    };
    let updated = manager
        .update_root(&view.root_id, update_req)
        .await
        .expect("update should succeed");

    assert_eq!(updated.name, "Renamed Vault");
    assert_eq!(updated.access_mode, StorageAccessMode::ReadOnly);
    assert!(!updated.versioning_enabled);

    // 5. Unmount root
    assert!(manager
        .unmount_root(&view.root_id)
        .await
        .expect("unmount should succeed"));
    assert_eq!(manager.list_roots().len(), 0);
    assert!(manager.get_root(&view.root_id).is_none());

    // Cleanup
    let _ = fs::remove_dir_all(&temp_base);
}

#[tokio::test]
async fn test_enrollment_rejects_forbidden_system_paths() {
    let manager = StorageStudioManager::new();

    #[cfg(windows)]
    let forbidden_path = "C:\\Windows";
    #[cfg(not(windows))]
    let forbidden_path = "/etc";

    let req = EnrollRootRequest {
        name: "Forbidden System Directory".to_string(),
        path: forbidden_path.to_string(),
        storage_class: None,
        access_mode: None,
        quota_bytes: None,
        versioning_enabled: None,
    };

    let result = manager.enroll_root(req, "dev_host").await;
    assert!(
        result.is_err(),
        "Enrolling a forbidden system path must be rejected"
    );
}

#[tokio::test]
async fn test_storage_root_probe_and_offline_detection() {
    let temp_probe = std::env::temp_dir().join(format!("umh_test_probe_{}", std::process::id()));
    let _ = fs::create_dir_all(&temp_probe);

    let manager = StorageStudioManager::new();

    let req = EnrollRootRequest {
        name: "Removable USB Drive".to_string(),
        path: temp_probe.to_string_lossy().to_string(),
        storage_class: Some(StorageClass::RemovableUsb),
        access_mode: Some(StorageAccessMode::ReadWrite),
        quota_bytes: None,
        versioning_enabled: None,
    };

    let view = manager
        .enroll_root(req, "dev_host")
        .await
        .expect("enroll should succeed");

    // Initial probe -> accessible & active
    let probe1 = manager
        .probe_root(&view.root_id)
        .expect("probe should succeed");
    assert!(probe1.accessible);
    assert_eq!(probe1.status, StorageRootStatus::Active);

    // Simulate unplugging / unmounting external drive
    let _ = fs::remove_dir_all(&temp_probe);

    let probe2 = manager
        .probe_root(&view.root_id)
        .expect("probe should succeed");
    assert!(!probe2.accessible);
    assert_eq!(probe2.status, StorageRootStatus::Offline);

    // Re-mount / re-plug drive
    let _ = fs::create_dir_all(&temp_probe);

    let probe3 = manager
        .probe_root(&view.root_id)
        .expect("probe should succeed");
    assert!(probe3.accessible);
    assert_eq!(probe3.status, StorageRootStatus::Active);

    // Cleanup
    let _ = fs::remove_dir_all(&temp_probe);
}

#[tokio::test]
async fn test_storage_telemetry_aggregation() {
    let dir1 = std::env::temp_dir().join(format!("umh_telemetry_1_{}", std::process::id()));
    let dir2 = std::env::temp_dir().join(format!("umh_telemetry_2_{}", std::process::id()));
    let _ = fs::create_dir_all(&dir1);
    let _ = fs::create_dir_all(&dir2);

    let manager = StorageStudioManager::new();

    let root1 = manager
        .enroll_root(
            EnrollRootRequest {
                name: "Primary Storage".to_string(),
                path: dir1.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::FastNvme),
                access_mode: Some(StorageAccessMode::ReadWrite),
                quota_bytes: Some(100_000_000),
                versioning_enabled: None,
            },
            "dev_host",
        )
        .await
        .expect("root1");

    let _root2 = manager
        .enroll_root(
            EnrollRootRequest {
                name: "Archive Storage".to_string(),
                path: dir2.to_string_lossy().to_string(),
                storage_class: Some(StorageClass::LocalDisk),
                access_mode: Some(StorageAccessMode::ReadOnly),
                quota_bytes: Some(200_000_000),
                versioning_enabled: None,
            },
            "dev_host",
        )
        .await
        .expect("root2");

    let telemetry = manager.get_telemetry();
    assert_eq!(telemetry.total_roots, 2);
    assert_eq!(telemetry.active_roots, 2);
    assert_eq!(telemetry.offline_roots, 0);
    assert_eq!(telemetry.read_only_roots, 1);
    assert_eq!(telemetry.total_capacity_bytes, 300_000_000);

    // Unmount root1 and check telemetry again
    manager
        .unmount_root(&root1.root_id)
        .await
        .expect("unmount root1");
    let telemetry_after = manager.get_telemetry();
    assert_eq!(telemetry_after.total_roots, 1);
    assert_eq!(telemetry_after.total_capacity_bytes, 200_000_000);

    // Cleanup
    let _ = fs::remove_dir_all(&dir1);
    let _ = fs::remove_dir_all(&dir2);
}
