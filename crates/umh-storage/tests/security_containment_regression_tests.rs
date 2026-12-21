//! Security regression tests for path traversal, null-byte injection, and symlink escapes (`Subphase 7.1.1`).

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use umh_storage::{
    StorageAccessMode, StorageClass, StorageRootDescriptor, StorageRootId, StorageRootStatus,
    StorageSandbox, VfsPath,
};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!("umh_sec_{label}_{}_{nanos}", std::process::id()))
}

#[test]
fn vfs_path_and_sandbox_reject_traversal_and_null_bytes() {
    for bad in [
        "/../etc/passwd",
        "/movies/../../secret.txt",
        "/foo/\0bar.mp4",
        "..\\..\\Windows\\System32\\config\\SAM",
    ] {
        assert!(
            VfsPath::new(bad).is_err(),
            "expected VfsPath::new({bad:?}) to reject traversal/null-byte"
        );
    }

    let base = unique_temp_dir("jail");
    let root_dir = base.join("enrolled_root");
    let outside_secret = base.join("outside_secret.txt");
    std::fs::create_dir_all(&root_dir).expect("mkdir root");
    std::fs::write(&outside_secret, b"TOP-SECRET-OUTSIDE").expect("write secret");

    let desc = StorageRootDescriptor {
        id: StorageRootId::new("root_sec_1").expect("id"),
        name: "Security Test Root".to_string(),
        canonical_host_path: root_dir.to_string_lossy().to_string(),
        storage_class: StorageClass::LocalDisk,
        access_mode: StorageAccessMode::ReadOnly,
        status: StorageRootStatus::Active,
        quota_bytes: None,
        used_bytes: 0,
        available_bytes: 0,
        created_at_epoch_secs: 0,
        last_health_check_epoch_secs: 0,
    };
    let sandbox = StorageSandbox::new(desc).expect("sandbox");

    // ReadOnly root must reject write assertions.
    assert!(sandbox.assert_writable().is_err());

    // Symlink escape test (best-effort on platforms/privileges that allow symlink creation)
    let link_path = root_dir.join("escape_link.txt");
    #[cfg(unix)]
    let link_res = std::os::unix::fs::symlink(&outside_secret, &link_path);
    #[cfg(windows)]
    let link_res = std::os::windows::fs::symlink_file(&outside_secret, &link_path);

    if link_res.is_ok() {
        let escape_vfs = VfsPath::new("/escape_link.txt").expect("vfs");
        assert!(
            sandbox.resolve_vfs_path(&escape_vfs).is_err(),
            "StorageSandbox MUST reject symlink pointing outside enrolled root"
        );
    }

    let _ = std::fs::remove_dir_all(&base);
}
