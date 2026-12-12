//! OS storage containment and multi-OS path sandboxing engine.
//!
//! Conforms to `UMH-REQ-BASELINE-V1.0` (`FR-STO-001`, `FR-STO-002`, `FR-FIL-001`, `NFR-SEC-001`, `ADR-008`).
//!
//! Provides:
//! 1. Multi-OS forbidden system paths denylist enforcement (Windows, Linux, macOS).
//! 2. Path security validation (null bytes, control characters, Alternate Data Streams, Windows device names).
//! 3. Symlink and junction escape defense with strict canonical prefix boundary assertion.
//! 4. Non-destructive physical hardware write-protection probing.
//! 5. `StorageSandbox` container wrapping an enrolled storage root descriptor.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;
use tracing::{debug, warn};
use umh_core::error::UMHError;

use crate::metadata::{
    StorageAccessMode, StorageClass, StorageRootDescriptor, StorageRootId, VfsPath,
};
use crate::StorageRootStatus;

static PROBE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Windows reserved device names that cannot be used as filenames or directories.
const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Forbidden Windows directory names and roots (`ADR-008`).
const WINDOWS_FORBIDDEN_DIRECTORIES: &[&str] = &[
    "windows",
    "winnt",
    "program files",
    "program files (x86)",
    "programdata",
    "system volume information",
    "$recycle.bin",
    "recovery",
];

/// Forbidden Linux root system paths (`ADR-008`).
const LINUX_FORBIDDEN_ROOTS: &[&str] = &[
    "/", "/bin", "/sbin", "/boot", "/dev", "/etc", "/lib", "/lib32", "/lib64", "/libx32", "/proc",
    "/root", "/sys", "/usr", "/var/run", "/run",
];

/// Forbidden macOS root system paths (`ADR-008`).
const MACOS_FORBIDDEN_ROOTS: &[&str] = &[
    "/System",
    "/Library",
    "/bin",
    "/sbin",
    "/usr",
    "/private",
    "/private/etc",
    "/private/var",
    "/.Spotlight-V100",
];

/// Canonicalizes a path and strips the Windows `\\?\` verbatim prefix if present for clean comparison.
pub fn clean_canonicalize(path: &Path) -> std::io::Result<PathBuf> {
    let canonical = std::fs::canonicalize(path)?;
    #[cfg(windows)]
    {
        let s = canonical.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\UNC\") {
            return Ok(PathBuf::from(format!(r"\\{stripped}")));
        } else if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return Ok(PathBuf::from(stripped));
        }
    }
    Ok(canonical)
}

/// Compares whether `target` starts with `prefix`, respecting platform case-sensitivity rules.
#[must_use]
pub fn paths_match_prefix(target: &Path, prefix: &Path) -> bool {
    #[cfg(windows)]
    {
        let target_components: Vec<_> = target.components().collect();
        let prefix_components: Vec<_> = prefix.components().collect();

        if target_components.len() < prefix_components.len() {
            return false;
        }

        for (t, p) in target_components.iter().zip(prefix_components.iter()) {
            let t_str = t.as_os_str().to_string_lossy().to_lowercase();
            let p_str = p.as_os_str().to_string_lossy().to_lowercase();
            if t_str != p_str {
                return false;
            }
        }
        true
    }

    #[cfg(not(windows))]
    {
        target.starts_with(prefix)
    }
}

/// Checks if a filename or path segment is a Windows reserved device name (e.g. `CON`, `NUL.txt`, `aux.mp4`).
#[must_use]
pub fn is_windows_reserved_device_name(segment: &str) -> bool {
    let stem = match segment.find('.') {
        Some(idx) => &segment[..idx],
        None => segment,
    };
    for &reserved in WINDOWS_RESERVED_NAMES {
        if stem.eq_ignore_ascii_case(reserved) {
            return true;
        }
    }
    false
}

/// Validates that a path segment contains no forbidden characters (null bytes, control characters, Windows ADS).
///
/// # Errors
/// Returns `UMHError::PathTraversalAttempt` if forbidden characters or Windows device names are detected.
pub fn validate_path_segment_security(segment: &str) -> Result<(), UMHError> {
    if segment.is_empty() {
        return Ok(());
    }

    // 1. Directory traversal tokens
    if segment == "." || segment == ".." {
        return Err(UMHError::PathTraversalAttempt {
            attempted_path: segment.to_string(),
        });
    }

    // 2. Null bytes and control characters (ASCII 0..31 and DEL 127)
    if segment
        .chars()
        .any(|c| c == '\0' || (c as u32) < 32 || c == '\u{7f}')
    {
        return Err(UMHError::PathTraversalAttempt {
            attempted_path: segment.to_string(),
        });
    }

    // 3. Alternate Data Streams (ADS) - colon in relative segment
    if segment.contains(':') {
        return Err(UMHError::PathTraversalAttempt {
            attempted_path: segment.to_string(),
        });
    }

    // 4. Windows reserved device names
    if is_windows_reserved_device_name(segment) {
        return Err(UMHError::PathTraversalAttempt {
            attempted_path: segment.to_string(),
        });
    }

    Ok(())
}

/// Checks whether a canonical host path falls within or encompasses forbidden OS system directories.
#[must_use]
pub fn is_forbidden_system_path(canonical_path: &Path) -> bool {
    let path_str = canonical_path.to_string_lossy();
    let normalized = path_str.replace('\\', "/");
    let lower = normalized.to_lowercase();

    // 1. Linux forbidden roots check
    for &forbidden in LINUX_FORBIDDEN_ROOTS {
        let f_lower = forbidden.to_lowercase();
        if lower == f_lower {
            return true;
        }
        if forbidden != "/" && lower.starts_with(&format!("{f_lower}/")) {
            return true;
        }
    }

    // 2. macOS forbidden roots check (allow canonical macOS temp directories
    //    such as `/private/var/folders/...` and `/private/tmp/...` while blocking `/private`,
    //    `/private/etc`, `/private/var`, and other system subtrees).
    let is_macos_temp_dir = lower == "/private/tmp"
        || lower.starts_with("/private/tmp/")
        || lower.starts_with("/private/var/folders/");
    if !is_macos_temp_dir {
        for &forbidden in MACOS_FORBIDDEN_ROOTS {
            let f_lower = forbidden.to_lowercase();
            if lower == f_lower || lower.starts_with(&format!("{f_lower}/")) {
                return true;
            }
        }
    }

    // 3. Windows system paths and root drives
    // Check if the path is a bare drive root (e.g. "C:/" or "C:")
    let trimmed = lower.trim_end_matches('/');
    if (trimmed.len() == 2 && trimmed.ends_with(':'))
        || (trimmed.len() == 3 && trimmed.ends_with(":/"))
    {
        // Enrolling entire C: drive root is forbidden as it encompasses Windows and Program Files
        return true;
    }

    // Check Windows system directories by path segment (splitting `/` and `\` uniformly across OSes)
    for segment in lower.split('/').filter(|s| !s.is_empty()) {
        if WINDOWS_FORBIDDEN_DIRECTORIES.contains(&segment) {
            return true;
        }
    }

    false
}

/// Validates that a host filesystem path exists, is a directory, and is not within forbidden system paths.
///
/// Returns the clean canonicalized `PathBuf`.
///
/// # Errors
/// Returns `UMHError::NotFound` if the path does not exist,
/// `UMHError::Config` if the path is not a directory,
/// or `UMHError::ForbiddenSystemPath` if the path overlaps forbidden system locations.
pub fn validate_storage_root_path(host_path: &Path) -> Result<PathBuf, UMHError> {
    if !host_path.exists() {
        return Err(UMHError::NotFound(format!(
            "Storage root path does not exist on host: {}",
            host_path.display()
        )));
    }

    if !host_path.is_dir() {
        return Err(UMHError::Config(format!(
            "Storage root path is not a directory: {}",
            host_path.display()
        )));
    }

    let canonical = clean_canonicalize(host_path).map_err(|err| {
        UMHError::StorageIo(format!(
            "Failed to canonicalize storage root path {}: {err}",
            host_path.display()
        ))
    })?;

    if is_forbidden_system_path(&canonical) {
        warn!(
            path = %canonical.display(),
            "Rejected storage root registration: Path overlaps forbidden system directory"
        );
        return Err(UMHError::ForbiddenSystemPath {
            path: host_path.display().to_string(),
        });
    }

    Ok(canonical)
}

/// Resolves a `VfsPath` into an absolute host `PathBuf` while guaranteeing strict root containment.
///
/// Resolves symlinks and junctions, asserting that the target canonical path is strictly
/// beneath `canonical_root` (`ADR-008`, `NFR-SEC-001`).
///
/// # Errors
/// Returns `UMHError::PathTraversalAttempt` if any directory traversal, symlink escape,
/// junction escape, ADS colon, or Windows reserved device name is detected.
pub fn resolve_confined_path(
    canonical_root: &Path,
    vfs_path: &VfsPath,
) -> Result<PathBuf, UMHError> {
    if vfs_path.is_root() {
        return Ok(canonical_root.to_path_buf());
    }

    let raw = vfs_path.as_str().trim_start_matches('/');
    let mut clean_segments = Vec::new();

    for segment in raw.split('/') {
        if segment.is_empty() {
            continue;
        }
        validate_path_segment_security(segment)?;
        clean_segments.push(segment);
    }

    if clean_segments.is_empty() {
        return Ok(canonical_root.to_path_buf());
    }

    // Build uncanonicalized target path beneath root
    let mut candidate = canonical_root.to_path_buf();
    for seg in &clean_segments {
        candidate.push(seg);
    }

    // Case 1: Target path currently exists on disk
    if candidate.exists() {
        let canonical_target = clean_canonicalize(&candidate).map_err(|err| {
            UMHError::StorageIo(format!(
                "Failed to canonicalize target path {}: {err}",
                candidate.display()
            ))
        })?;

        if !paths_match_prefix(&canonical_target, canonical_root) {
            warn!(
                target = %canonical_target.display(),
                root = %canonical_root.display(),
                "Containment breach detected: Path escapes storage root boundary via symlink or junction"
            );
            return Err(UMHError::PathTraversalAttempt {
                attempted_path: vfs_path.to_string(),
            });
        }

        return Ok(canonical_target);
    }

    // Case 2: Target path does not exist yet (e.g. creating new file or directory)
    // Find nearest ancestor that exists
    let mut current_ancestor = candidate.clone();
    let mut missing_segments = Vec::new();

    while !current_ancestor.exists() {
        if let Some(file_name) = current_ancestor.file_name() {
            missing_segments.push(file_name.to_string_lossy().to_string());
        }
        match current_ancestor.parent() {
            Some(parent) => current_ancestor = parent.to_path_buf(),
            None => break,
        }
    }

    missing_segments.reverse();

    let canonical_ancestor = clean_canonicalize(&current_ancestor).map_err(|err| {
        UMHError::StorageIo(format!(
            "Failed to canonicalize ancestor path {}: {err}",
            current_ancestor.display()
        ))
    })?;

    if !paths_match_prefix(&canonical_ancestor, canonical_root) {
        warn!(
            ancestor = %canonical_ancestor.display(),
            root = %canonical_root.display(),
            "Containment breach detected: Parent directory escapes storage root boundary"
        );
        return Err(UMHError::PathTraversalAttempt {
            attempted_path: vfs_path.to_string(),
        });
    }

    // Reconstruct target path with canonical ancestor and validated missing segments
    let mut planned = canonical_ancestor;
    for seg in missing_segments {
        planned.push(seg);
    }

    if !paths_match_prefix(&planned, canonical_root) {
        return Err(UMHError::PathTraversalAttempt {
            attempted_path: vfs_path.to_string(),
        });
    }

    Ok(planned)
}

/// Probes whether a storage medium is physically write-protected without destructive modification.
///
/// Conforms to `FR-STO-002`.
///
/// # Returns
/// - `Ok(true)` if the filesystem is write-protected or read-only locked.
/// - `Ok(false)` if the filesystem permits write operations.
///
/// # Errors
/// Returns `UMHError::StorageRootUnavailable` if the root does not exist,
/// or `UMHError::StorageIo` on unexpected disk failure.
pub fn probe_hardware_write_protection(canonical_root: &Path) -> Result<bool, UMHError> {
    if !canonical_root.exists() {
        return Err(UMHError::StorageRootUnavailable {
            root_id: canonical_root.display().to_string(),
            status: "Offline".to_string(),
        });
    }

    let count = PROBE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let test_filename = format!(".umh_wprobe_{pid}_{now}_{count}.tmp");
    let test_path = canonical_root.join(test_filename);

    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&test_path)
    {
        Ok(file) => {
            drop(file);
            let _ = std::fs::remove_file(&test_path);
            debug!(
                root = %canonical_root.display(),
                "Hardware write-probe succeeded: storage root is writable"
            );
            Ok(false)
        }
        Err(err) => {
            match err.kind() {
                std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
                    debug!(
                        root = %canonical_root.display(),
                        error = %err,
                        "Hardware write-probe detected read-only locked filesystem"
                    );
                    Ok(true)
                }
                _ => {
                    #[cfg(windows)]
                    if let Some(19) = err.raw_os_error() {
                        // ERROR_WRITE_PROTECT = 19
                        return Ok(true);
                    }
                    Err(UMHError::StorageIo(format!(
                        "Hardware write probe failed on {}: {err}",
                        canonical_root.display()
                    )))
                }
            }
        }
    }
}

/// Sandboxed storage root manager enforcing OS-level containment invariants (`ADR-008`).
#[derive(Debug, Clone)]
pub struct StorageSandbox {
    descriptor: StorageRootDescriptor,
    canonical_root: PathBuf,
}

impl StorageSandbox {
    /// Creates a new `StorageSandbox` by validating and canonicalizing the root descriptor's host path.
    ///
    /// # Errors
    /// Returns `UMHError::NotFound`, `UMHError::Config`, or `UMHError::ForbiddenSystemPath`
    /// if the path fails containment checks.
    pub fn new(descriptor: StorageRootDescriptor) -> Result<Self, UMHError> {
        let host_path = Path::new(&descriptor.canonical_host_path);
        let canonical_root = validate_storage_root_path(host_path)?;

        Ok(Self {
            descriptor,
            canonical_root,
        })
    }

    /// Convenience constructor creating a standard `StorageSandbox` from an ID and host directory path.
    ///
    /// # Errors
    /// Returns `UMHError` if path validation fails or descriptor attributes are invalid.
    pub fn from_path(
        id: &str,
        name: &str,
        host_path: &Path,
        storage_class: StorageClass,
        access_mode: StorageAccessMode,
    ) -> Result<Self, UMHError> {
        let canonical_root = validate_storage_root_path(host_path)?;
        let descriptor = StorageRootDescriptor {
            id: StorageRootId::new(id)?,
            name: name.to_string(),
            canonical_host_path: canonical_root.to_string_lossy().to_string(),
            storage_class,
            access_mode,
            status: StorageRootStatus::Active,
            quota_bytes: None,
            used_bytes: 0,
            available_bytes: 0,
            created_at_epoch_secs: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            last_health_check_epoch_secs: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        };

        Ok(Self {
            descriptor,
            canonical_root,
        })
    }

    /// Returns the storage root descriptor.
    #[must_use]
    pub fn root_descriptor(&self) -> &StorageRootDescriptor {
        &self.descriptor
    }

    /// Returns a mutable reference to the storage root descriptor.
    pub fn root_descriptor_mut(&mut self) -> &mut StorageRootDescriptor {
        &mut self.descriptor
    }

    /// Returns the verified canonical host root path.
    #[must_use]
    pub fn canonical_root(&self) -> &Path {
        &self.canonical_root
    }

    /// Resolves a `VfsPath` into a verified, confined host `PathBuf`.
    ///
    /// # Errors
    /// Returns `UMHError::PathTraversalAttempt` if the path escapes root containment.
    pub fn resolve_vfs_path(&self, vfs_path: &VfsPath) -> Result<PathBuf, UMHError> {
        resolve_confined_path(&self.canonical_root, vfs_path)
    }

    /// Asserts that the storage root is currently in a state permitting read operations.
    ///
    /// # Errors
    /// Returns `UMHError::StorageRootUnavailable` if the root is offline or suspended.
    pub fn assert_readable(&self) -> Result<(), UMHError> {
        if !self.descriptor.is_readable() {
            return Err(UMHError::StorageRootUnavailable {
                root_id: self.descriptor.id.to_string(),
                status: format!("{:?}", self.descriptor.status),
            });
        }
        Ok(())
    }

    /// Asserts that the storage root is currently in a state permitting write mutations.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if root is configured `ReadOnly` or `ReadOnlyLocked`.
    pub fn assert_writable(&self) -> Result<(), UMHError> {
        if !self.descriptor.is_writable() {
            return Err(UMHError::HardwareReadOnlyViolation);
        }
        Ok(())
    }

    /// Executes an active hardware write-protection probe, updating the descriptor's status.
    ///
    /// # Errors
    /// Returns `UMHError` on I/O failure or if root is disconnected.
    pub fn probe_write_protection(&mut self) -> Result<StorageRootStatus, UMHError> {
        let is_locked = probe_hardware_write_protection(&self.canonical_root)?;
        if is_locked {
            self.descriptor.status = StorageRootStatus::ReadOnlyLocked;
        } else if self.descriptor.status == StorageRootStatus::ReadOnlyLocked {
            self.descriptor.status = StorageRootStatus::Active;
        }
        self.descriptor.last_health_check_epoch_secs = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        Ok(self.descriptor.status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_forbidden_system_paths_rejection() {
        // Windows system directories
        assert!(is_forbidden_system_path(Path::new(r"C:\Windows")));
        assert!(is_forbidden_system_path(Path::new(r"C:\Windows\System32")));
        assert!(is_forbidden_system_path(Path::new(r"C:\Program Files")));
        assert!(is_forbidden_system_path(Path::new(
            r"C:\Program Files (x86)"
        )));
        assert!(is_forbidden_system_path(Path::new(r"C:\ProgramData")));
        assert!(is_forbidden_system_path(Path::new(r"C:\$Recycle.Bin")));
        assert!(is_forbidden_system_path(Path::new(
            r"C:\System Volume Information"
        )));
        assert!(is_forbidden_system_path(Path::new(r"C:\")));
        assert!(is_forbidden_system_path(Path::new(r"c:\windows")));

        // Linux forbidden paths
        assert!(is_forbidden_system_path(Path::new("/etc")));
        assert!(is_forbidden_system_path(Path::new("/etc/nginx")));
        assert!(is_forbidden_system_path(Path::new("/var/run")));
        assert!(is_forbidden_system_path(Path::new("/proc")));
        assert!(is_forbidden_system_path(Path::new("/sys")));
        assert!(is_forbidden_system_path(Path::new("/")));

        // macOS forbidden paths
        assert!(is_forbidden_system_path(Path::new("/System")));
        assert!(is_forbidden_system_path(Path::new("/Library")));
        assert!(is_forbidden_system_path(Path::new("/private")));
        assert!(is_forbidden_system_path(Path::new("/private/etc")));
        assert!(is_forbidden_system_path(Path::new("/private/var")));
        assert!(is_forbidden_system_path(Path::new("/private/var/db")));

        // Canonical macOS temp directories must remain enrollable for test/runtime temp storage
        assert!(!is_forbidden_system_path(Path::new(
            "/private/var/folders/ab/cd1234/T/umh_test"
        )));
        assert!(!is_forbidden_system_path(Path::new(
            "/private/tmp/umh_test"
        )));

        // Safe non-system directories
        assert!(!is_forbidden_system_path(Path::new(
            r"C:\Users\Alex\Videos"
        )));
        assert!(!is_forbidden_system_path(Path::new(r"D:\MediaLibrary")));
        assert!(!is_forbidden_system_path(Path::new("/mnt/storage/movies")));
        assert!(!is_forbidden_system_path(Path::new("/home/user/music")));
    }

    #[test]
    fn test_windows_reserved_device_names() {
        assert!(is_windows_reserved_device_name("CON"));
        assert!(is_windows_reserved_device_name("con.txt"));
        assert!(is_windows_reserved_device_name("NUL"));
        assert!(is_windows_reserved_device_name("nul.mp4"));
        assert!(is_windows_reserved_device_name("AUX.mkv"));
        assert!(is_windows_reserved_device_name("prn.dat"));
        assert!(is_windows_reserved_device_name("com1"));
        assert!(is_windows_reserved_device_name("lpt9.log"));

        // Safe names that contain reserved prefixes as substrings
        assert!(!is_windows_reserved_device_name("constant.txt"));
        assert!(!is_windows_reserved_device_name("contact.vcf"));
        assert!(!is_windows_reserved_device_name("auxiliary.bin"));
        assert!(!is_windows_reserved_device_name("null.json"));
        assert!(!is_windows_reserved_device_name("normal_movie.mkv"));
    }

    #[test]
    fn test_path_segment_security_validation() {
        // Safe segments
        assert!(validate_path_segment_security("movies").is_ok());
        assert!(validate_path_segment_security("dune_2021.mp4").is_ok());
        assert!(validate_path_segment_security("Season 01").is_ok());

        // Traversal tokens
        assert!(validate_path_segment_security("..").is_err());
        assert!(validate_path_segment_security(".").is_err());

        // Null bytes & control characters
        assert!(validate_path_segment_security("file\0name").is_err());
        assert!(validate_path_segment_security("file\x01name").is_err());
        assert!(validate_path_segment_security("file\x1fname").is_err());

        // Alternate Data Streams (ADS)
        assert!(validate_path_segment_security("video.mp4:hidden").is_err());
        assert!(validate_path_segment_security("file.txt::$DATA").is_err());

        // Reserved Windows names
        assert!(validate_path_segment_security("CON").is_err());
        assert!(validate_path_segment_security("nul.txt").is_err());
    }

    #[test]
    fn test_storage_sandbox_lifecycle() {
        let temp_dir = std::env::temp_dir().join(format!("umh_test_sandbox_{}", rand_id()));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let sandbox = StorageSandbox::from_path(
            "root_temp",
            "Temp Sandbox",
            &temp_dir,
            StorageClass::EphemeralScratch,
            StorageAccessMode::ReadWrite,
        )
        .expect("Sandbox creation succeeds");

        assert_eq!(sandbox.root_descriptor().id.as_str(), "root_temp");
        assert!(sandbox.assert_readable().is_ok());
        assert!(sandbox.assert_writable().is_ok());

        // Resolve virtual root
        let root_vfs = VfsPath::ROOT;
        let host_root = sandbox.resolve_vfs_path(&root_vfs).unwrap();
        assert_eq!(host_root, sandbox.canonical_root());

        // Resolve planned non-existent file
        let new_file_vfs = VfsPath::new("/media/photos/vacation.jpg").unwrap();
        let host_file = sandbox.resolve_vfs_path(&new_file_vfs).unwrap();
        assert!(host_file.starts_with(sandbox.canonical_root()));

        // Hardware write probe
        let mut mutable_sandbox = sandbox;
        let status = mutable_sandbox.probe_write_protection().unwrap();
        assert_eq!(status, StorageRootStatus::Active);

        // Clean up
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    fn rand_id() -> u64 {
        PROBE_COUNTER.fetch_add(1, Ordering::Relaxed)
    }
}
