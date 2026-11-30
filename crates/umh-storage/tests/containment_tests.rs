//! Comprehensive integration test suite for the OS storage containment & path sandboxing engine.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-STO-001`, `FR-STO-002`, `FR-FIL-001`, `NFR-SEC-001`, `ADR-008`).
//!
//! Verifies:
//! 1. Cross-platform forbidden system paths denylist enforcement (Windows, Linux, macOS).
//! 2. Windows reserved device names boundary matrix (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`).
//! 3. Adversarial path traversal, Alternate Data Streams (ADS), null byte, and control character attacks.
//! 4. Real host filesystem sandbox lifecycle, canonical path validation, and non-directory rejection.
//! 5. Symlink & junction escape detection asserting 100% root boundary preservation (`NFR-SEC-001`).
//! 6. Non-destructive physical hardware write-protection probing and cleanup.
//! 7. Sandbox permission assertions across all 7 storage root lifecycle states.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;
use umh_core::error::UMHError;
use umh_storage::{
    is_forbidden_system_path, is_windows_reserved_device_name, probe_hardware_write_protection,
    validate_path_segment_security, validate_storage_root_path, StorageAccessMode, StorageClass,
    StorageRootDescriptor, StorageRootId, StorageRootStatus, StorageSandbox, VfsPath,
};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(100);

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let count = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{now}_{count}"));
    std::fs::create_dir_all(&dir).expect("Failed to create temporary test directory");
    dir
}

// ============================================================================
// 1. Forbidden System Paths Denylist Tests
// ============================================================================

#[test]
fn test_forbidden_system_paths_comprehensive() {
    // Windows core system directories & drive roots
    let windows_forbidden = [
        r"C:\Windows",
        r"C:\Windows\System32",
        r"C:\Windows\SysWOW64",
        r"c:\windows\temp",
        r"C:\Program Files",
        r"C:\Program Files\Common Files",
        r"C:\Program Files (x86)",
        r"C:\ProgramData",
        r"C:\$Recycle.Bin",
        r"C:\System Volume Information",
        r"C:\Recovery",
        r"C:\",
        r"c:\",
        r"D:\",
        r"C:",
    ];

    for path in windows_forbidden {
        assert!(
            is_forbidden_system_path(Path::new(path)),
            "Expected forbidden path rejection for: {path}"
        );
    }

    // Linux core system paths
    let linux_forbidden = [
        "/",
        "/bin",
        "/bin/sh",
        "/sbin",
        "/boot",
        "/dev",
        "/etc",
        "/etc/shadow",
        "/etc/nginx/nginx.conf",
        "/lib",
        "/lib64",
        "/proc",
        "/proc/cpuinfo",
        "/root",
        "/sys",
        "/usr",
        "/usr/bin",
        "/var/run",
        "/run",
    ];

    for path in linux_forbidden {
        assert!(
            is_forbidden_system_path(Path::new(path)),
            "Expected forbidden path rejection for: {path}"
        );
    }

    // macOS system paths
    let macos_forbidden = [
        "/System",
        "/System/Library",
        "/Library",
        "/private",
        "/private/etc",
        "/private/var",
        "/.Spotlight-V100",
    ];

    for path in macos_forbidden {
        assert!(
            is_forbidden_system_path(Path::new(path)),
            "Expected forbidden path rejection for: {path}"
        );
    }

    // Legitimate non-system user directories
    let safe_paths = [
        r"C:\Users\dayan\Videos\Movies",
        r"D:\MediaVault\TV",
        r"E:\ExternalDrive\Photos",
        "/mnt/nas_share/movies",
        "/home/developer/music",
        "/var/media/vault",
    ];

    for path in safe_paths {
        assert!(
            !is_forbidden_system_path(Path::new(path)),
            "Safe path was erroneously rejected: {path}"
        );
    }
}

// ============================================================================
// 2. Windows Reserved Device Names Matrix
// ============================================================================

#[test]
fn test_windows_reserved_device_names_matrix() {
    let reserved_stems = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];

    for name in reserved_stems {
        // Bare exact
        assert!(is_windows_reserved_device_name(name));
        // Lowercase
        assert!(is_windows_reserved_device_name(&name.to_lowercase()));
        // With extensions
        assert!(is_windows_reserved_device_name(&format!("{name}.txt")));
        assert!(is_windows_reserved_device_name(&format!(
            "{}.mp4",
            name.to_lowercase()
        )));
        assert!(is_windows_reserved_device_name(&format!("{name}.tar.gz")));

        // Segment security check must reject
        assert!(validate_path_segment_security(name).is_err());
        assert!(validate_path_segment_security(&format!("{name}.txt")).is_err());
    }

    // Legitimate filenames containing reserved names as substrings
    let safe_names = [
        "console.log",
        "contact.vcf",
        "auxiliary.bin",
        "nullify.json",
        "comedy_series.mkv",
        "lpt_driver.inf",
        "printer_setup.exe",
        "normal_video.mp4",
    ];

    for name in safe_names {
        assert!(!is_windows_reserved_device_name(name));
        assert!(validate_path_segment_security(name).is_ok());
    }
}

// ============================================================================
// 3. Path Security & Attack Vector Validation
// ============================================================================

#[test]
fn test_path_traversal_attack_vectors() {
    // Relative directory traversal
    assert!(validate_path_segment_security("..").is_err());
    assert!(validate_path_segment_security(".").is_err());

    // Null byte injection
    let null_vectors = [
        "video.mp4\0.exe",
        "\0secret",
        "folder\0name",
        "document.pdf\0",
    ];
    for vec in null_vectors {
        assert!(
            validate_path_segment_security(vec).is_err(),
            "Null byte attack vector was not rejected: {vec}"
        );
    }

    // Control characters (ASCII 0..31, 127)
    let control_vectors = [
        "file\x01name",
        "file\x08name",
        "file\x1fname",
        "file\x7fname",
    ];
    for vec in control_vectors {
        assert!(
            validate_path_segment_security(vec).is_err(),
            "Control character attack vector was not rejected: {vec:?}"
        );
    }

    // Windows Alternate Data Streams (ADS)
    let ads_vectors = [
        "movie.mp4:hidden",
        "video.mkv:stream:$DATA",
        "notes.txt::$INDEX_ALLOCATION",
        "folder:zone.identifier",
    ];
    for vec in ads_vectors {
        assert!(
            validate_path_segment_security(vec).is_err(),
            "ADS vector was not rejected: {vec}"
        );
    }
}

// ============================================================================
// 4. Host Filesystem Sandbox Registration & Validation
// ============================================================================

#[test]
fn test_sandbox_host_registration_validation() {
    let temp_dir = unique_temp_dir("umh_sandbox_reg");

    // 1. Valid existing directory succeeds
    let validated = validate_storage_root_path(&temp_dir).expect("Validation succeeds");
    assert!(validated.exists());
    assert!(validated.is_dir());

    // 2. Non-existent path returns NotFound
    let non_existent = temp_dir.join("does_not_exist_xyz");
    let err_not_found = validate_storage_root_path(&non_existent).unwrap_err();
    assert!(matches!(err_not_found, UMHError::NotFound(_)));

    // 3. Regular file path returns Config error (must be a directory)
    let file_path = temp_dir.join("sample.txt");
    std::fs::write(&file_path, b"test content").unwrap();
    let err_not_dir = validate_storage_root_path(&file_path).unwrap_err();
    assert!(matches!(err_not_dir, UMHError::Config(_)));

    // 4. Forbidden system path returns ForbiddenSystemPath
    #[cfg(windows)]
    {
        let win_dir = Path::new(r"C:\Windows");
        if win_dir.exists() {
            let err_forbidden = validate_storage_root_path(win_dir).unwrap_err();
            assert!(matches!(
                err_forbidden,
                UMHError::ForbiddenSystemPath { .. }
            ));
        }
    }

    #[cfg(unix)]
    {
        let etc_dir = Path::new("/etc");
        if etc_dir.exists() {
            let err_forbidden = validate_storage_root_path(etc_dir).unwrap_err();
            assert!(matches!(
                err_forbidden,
                UMHError::ForbiddenSystemPath { .. }
            ));
        }
    }

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_dir);
}

// ============================================================================
// 5. Root Containment & Path Resolution
// ============================================================================

#[test]
fn test_sandbox_containment_and_path_resolution() {
    let temp_root = unique_temp_dir("umh_containment");
    let media_dir = temp_root.join("movies");
    std::fs::create_dir_all(&media_dir).unwrap();

    let movie_file = media_dir.join("inception.mkv");
    std::fs::write(&movie_file, b"sample movie bytes").unwrap();

    let sandbox = StorageSandbox::from_path(
        "root_movies",
        "Movies Vault",
        &temp_root,
        StorageClass::LocalDisk,
        StorageAccessMode::ReadWrite,
    )
    .expect("Sandbox initializes");

    // 1. Root VFS path resolves to canonical root
    let root_vfs = VfsPath::ROOT;
    let resolved_root = sandbox.resolve_vfs_path(&root_vfs).unwrap();
    assert_eq!(resolved_root, sandbox.canonical_root());

    // 2. Existing file resolves to absolute path beneath root
    let movie_vfs = VfsPath::new("/movies/inception.mkv").unwrap();
    let resolved_movie = sandbox.resolve_vfs_path(&movie_vfs).unwrap();
    assert!(resolved_movie.starts_with(sandbox.canonical_root()));
    assert!(resolved_movie.exists());

    // 3. Planned non-existent file in existing subdirectory resolves beneath root
    let planned_vfs = VfsPath::new("/movies/interstellar.mkv").unwrap();
    let resolved_planned = sandbox.resolve_vfs_path(&planned_vfs).unwrap();
    assert!(resolved_planned.starts_with(sandbox.canonical_root()));
    assert!(!resolved_planned.exists());

    // 4. Planned non-existent file in non-existent nested subdirectory resolves beneath root
    let nested_vfs = VfsPath::new("/series/sci-fi/season1/ep1.mp4").unwrap();
    let resolved_nested = sandbox.resolve_vfs_path(&nested_vfs).unwrap();
    assert!(resolved_nested.starts_with(sandbox.canonical_root()));

    // 5. Adversarial traversal attempts via resolve_confined_path
    let attack_vfs_paths = [
        "../etc/passwd",
        "/../../secret.key",
        "movies/../../escape.txt",
        "/movies/CON",
        "/movies/nul.txt",
        "/movies/film.mp4:hidden",
    ];

    for attack in attack_vfs_paths {
        if let Ok(vfs) = VfsPath::new(attack) {
            let res = sandbox.resolve_vfs_path(&vfs);
            assert!(
                matches!(res, Err(UMHError::PathTraversalAttempt { .. })),
                "Expected attack rejection for: {attack}"
            );
        }
    }

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_root);
}

// ============================================================================
// 6. Symlink & Junction Escape Containment (`NFR-SEC-001`)
// ============================================================================

#[test]
fn test_symlink_escape_detection() {
    let temp_root = unique_temp_dir("umh_symlink_root");
    let outside_dir = unique_temp_dir("umh_outside_secret");
    let outside_file = outside_dir.join("secret_keys.txt");
    std::fs::write(&outside_file, b"TOP_SECRET_CREDENTIALS").unwrap();

    let inside_dir = temp_root.join("public_media");
    std::fs::create_dir_all(&inside_dir).unwrap();

    let inside_real_file = inside_dir.join("readme.txt");
    std::fs::write(&inside_real_file, b"public information").unwrap();

    // 1. Intra-root symlink (safe: points to a file within root)
    let intra_symlink = inside_dir.join("readme_link.txt");
    let intra_created = create_symlink(&inside_real_file, &intra_symlink);

    let sandbox = StorageSandbox::from_path(
        "root_symlink",
        "Symlink Test Root",
        &temp_root,
        StorageClass::FastNvme,
        StorageAccessMode::ReadWrite,
    )
    .expect("Sandbox initialized");

    if intra_created {
        let intra_vfs = VfsPath::new("/public_media/readme_link.txt").unwrap();
        let resolved = sandbox.resolve_vfs_path(&intra_vfs);
        assert!(
            resolved.is_ok(),
            "Intra-root symlink within boundary should be accepted"
        );
        let target = resolved.unwrap();
        assert!(target.starts_with(sandbox.canonical_root()));
    }

    // 2. Extra-root symlink escape (malicious: points outside root)
    let escape_symlink = inside_dir.join("escape_link.txt");
    let escape_created = create_symlink(&outside_file, &escape_symlink);

    if escape_created {
        let escape_vfs = VfsPath::new("/public_media/escape_link.txt").unwrap();
        let result = sandbox.resolve_vfs_path(&escape_vfs);
        assert!(
            matches!(result, Err(UMHError::PathTraversalAttempt { .. })),
            "Expected symlink escape rejection for symlink pointing outside root boundary"
        );
    }

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_root);
    let _ = std::fs::remove_dir_all(&outside_dir);
}

/// Helper to create a filesystem symlink cross-platform (returns false if unprivileged OS blocks symlink).
fn create_symlink(original: &Path, link: &Path) -> bool {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(original, link).is_ok()
    }

    #[cfg(windows)]
    {
        if original.is_dir() {
            std::os::windows::fs::symlink_dir(original, link).is_ok()
        } else {
            std::os::windows::fs::symlink_file(original, link).is_ok()
        }
    }
}

// ============================================================================
// 7. Physical Hardware Write-Protection Probe Tests
// ============================================================================

#[test]
fn test_hardware_write_protection_probe_and_cleanup() {
    let temp_root = unique_temp_dir("umh_write_probe");

    // 1. Initial probe on standard directory: should be writable (false)
    let is_locked = probe_hardware_write_protection(&temp_root).expect("Probe succeeds");
    assert!(!is_locked);

    // 2. Verify zero temporary files were left behind
    let mut entries = std::fs::read_dir(&temp_root).unwrap();
    assert!(
        entries.next().is_none(),
        "Probe temporary file was not cleaned up"
    );

    // 3. Probe via StorageSandbox updates status
    let mut sandbox = StorageSandbox::from_path(
        "root_probe",
        "Probe Root",
        &temp_root,
        StorageClass::RemovableUsb,
        StorageAccessMode::ReadWrite,
    )
    .unwrap();

    let status = sandbox.probe_write_protection().unwrap();
    assert_eq!(status, StorageRootStatus::Active);

    // 4. Non-existent path returns StorageRootUnavailable
    let non_existent = temp_root.join("phantom_drive");
    let probe_err = probe_hardware_write_protection(&non_existent).unwrap_err();
    assert!(matches!(probe_err, UMHError::StorageRootUnavailable { .. }));

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_root);
}

// ============================================================================
// 8. Lifecycle Permission Assertions
// ============================================================================

#[test]
fn test_sandbox_permission_assertions() {
    let temp_root = unique_temp_dir("umh_sandbox_perms");

    let mut desc = StorageRootDescriptor {
        id: StorageRootId::new("root_perms").unwrap(),
        name: "Permission Test Root".into(),
        canonical_host_path: temp_root.to_string_lossy().to_string(),
        storage_class: StorageClass::FastNvme,
        access_mode: StorageAccessMode::ReadWrite,
        status: StorageRootStatus::Active,
        quota_bytes: None,
        used_bytes: 0,
        available_bytes: 10_000_000,
        created_at_epoch_secs: 1_700_000_000,
        last_health_check_epoch_secs: 1_700_000_000,
    };

    let mut sandbox = StorageSandbox::new(desc.clone()).unwrap();

    // Active + ReadWrite: readable & writable
    assert!(sandbox.assert_readable().is_ok());
    assert!(sandbox.assert_writable().is_ok());

    // ReadOnlyLocked: readable, NOT writable
    sandbox.root_descriptor_mut().status = StorageRootStatus::ReadOnlyLocked;
    assert!(sandbox.assert_readable().is_ok());
    assert!(matches!(
        sandbox.assert_writable(),
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    // Syncing: readable, NOT writable
    sandbox.root_descriptor_mut().status = StorageRootStatus::Syncing;
    assert!(sandbox.assert_readable().is_ok());
    assert!(matches!(
        sandbox.assert_writable(),
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    // Offline: NOT readable, NOT writable
    sandbox.root_descriptor_mut().status = StorageRootStatus::Offline;
    assert!(matches!(
        sandbox.assert_readable(),
        Err(UMHError::StorageRootUnavailable { .. })
    ));
    assert!(matches!(
        sandbox.assert_writable(),
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    // Suspended: NOT readable, NOT writable
    sandbox.root_descriptor_mut().status = StorageRootStatus::Suspended;
    assert!(matches!(
        sandbox.assert_readable(),
        Err(UMHError::StorageRootUnavailable { .. })
    ));
    assert!(matches!(
        sandbox.assert_writable(),
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    // Configured ReadOnly mode: never writable even if status is Active
    desc.status = StorageRootStatus::Active;
    desc.access_mode = StorageAccessMode::ReadOnly;
    let ro_sandbox = StorageSandbox::new(desc).unwrap();
    assert!(ro_sandbox.assert_readable().is_ok());
    assert!(matches!(
        ro_sandbox.assert_writable(),
        Err(UMHError::HardwareReadOnlyViolation)
    ));

    // Clean up
    let _ = std::fs::remove_dir_all(&temp_root);
}
