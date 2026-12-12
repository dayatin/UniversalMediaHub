//! Unified Asynchronous Storage Backend Abstraction (`StorageBackend`) & Apache OpenDAL Adapter (`Subphase 3.2.1`).
//!
//! Refactors storage providers behind [`StorageBackend`] supporting:
//! - [`LocalFsBackend`]: Local/NAS filesystem operations strictly jailed by [`StorageSandbox`].
//! - [`OpenDalBackend`]: Native S3, Cloudflare R2, Backblaze B2, WebDAV, and SFTP access via
//!   Apache `opendal` without requiring OS FUSE or `rclone` mounts.
//!
//! Both backends implement both [`StorageBackend`] and [`VirtualFileSystem`], guaranteeing uniform
//! `ReadOnly` enforcement, canonical `VfsPath` traversal rejection, bounded range reads, and streaming BLAKE3 hashing.

#![forbid(unsafe_code)]

use async_trait::async_trait;
use opendal::{services, EntryMode, Operator};
use serde::{Deserialize, Serialize};
use std::fmt;
use umh_core::error::UMHError;

use crate::containment::StorageSandbox;
use crate::local_provider::{guess_mime_type, LocalFileSystemVfs};
use crate::metadata::{
    StorageAccessMode, StorageCapabilities, StorageRootDescriptor, VfsDirEntry, VfsFileType,
    VfsMetadata, VfsPath,
};
use crate::vfs::VirtualFileSystem;
use crate::StorageRootStatus;

/// Default streaming chunk size used when hashing OpenDAL objects with BLAKE3 (`256 KiB`).
const OPENDAL_HASH_CHUNK_BYTES: usize = 256 * 1024;

/// Backend driver classification for an enrolled storage root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageBackendKind {
    /// Local or OS-mounted directory contained via [`StorageSandbox`].
    LocalFs,
    /// Amazon S3 or S3-compatible object storage.
    S3,
    /// Cloudflare R2 zero-egress object storage (S3 API with `region = "auto"`).
    CloudflareR2,
    /// Backblaze B2 cloud object storage (native B2 or S3-compatible endpoint).
    BackblazeB2,
    /// Remote WebDAV HTTP/HTTPS share (Nextcloud, Synology, Apache/Nginx DAV).
    WebDav,
    /// Remote SSH/SFTP file server via pure-Rust `russh`.
    Sftp,
    /// Ephemeral OpenDAL in-memory operator for deterministic testing.
    Memory,
}

impl fmt::Display for StorageBackendKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LocalFs => write!(f, "local_fs"),
            Self::S3 => write!(f, "s3"),
            Self::CloudflareR2 => write!(f, "cloudflare_r2"),
            Self::BackblazeB2 => write!(f, "backblaze_b2"),
            Self::WebDav => write!(f, "webdav"),
            Self::Sftp => write!(f, "sftp"),
            Self::Memory => write!(f, "memory"),
        }
    }
}

/// Declarative provider configuration for [`OpenDalBackend`].
///
/// Secrets (`secret_access_key`, `application_key`, `password`) are redacted in `Debug` output
/// so credentials never appear in crash traces or structured logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum OpenDalProviderConfig {
    /// Generic AWS S3 or S3-compatible storage (MinIO, Ceph RGW, Wasabi).
    S3 {
        /// Optional custom endpoint URL (e.g. `https://s3.us-east-1.amazonaws.com` or MinIO URL).
        endpoint: Option<String>,
        /// Target bucket name.
        bucket: String,
        /// S3 signing region (e.g. `us-east-1`).
        region: String,
        /// Access key ID.
        access_key_id: String,
        /// Secret access key.
        secret_access_key: String,
        /// Sub-prefix path inside the bucket (`"/"` for bucket root).
        #[serde(default)]
        root: String,
    },
    /// Cloudflare R2 bucket via S3-compatible API (`https://<account_id>.r2.cloudflarestorage.com`).
    CloudflareR2 {
        /// Cloudflare 32-char account ID.
        account_id: String,
        /// Target R2 bucket name.
        bucket: String,
        /// R2 S3 access key ID.
        access_key_id: String,
        /// R2 S3 secret access key.
        secret_access_key: String,
        /// Optional sub-prefix inside the bucket.
        #[serde(default)]
        root: String,
        /// Optional custom S3 API endpoint override (primarily for local/mock testing).
        #[serde(default)]
        endpoint_override: Option<String>,
    },
    /// Backblaze B2 object storage using S3-compatible endpoint when `endpoint` is provided,
    /// or native B2 API via `bucket_id` + `application_key_id` + `application_key`.
    BackblazeB2 {
        /// Bucket name.
        bucket: String,
        /// Backblaze B2 key ID (`applicationKeyId`).
        application_key_id: String,
        /// Backblaze B2 secret application key.
        application_key: String,
        /// Native B2 `bucketId` (optional when using S3-compatible endpoint).
        #[serde(default)]
        bucket_id: Option<String>,
        /// Optional B2 S3-compatible endpoint (`https://s3.<region>.backblazeb2.com`).
        #[serde(default)]
        endpoint: Option<String>,
        /// Optional S3 region (`us-west-004`, etc.).
        #[serde(default)]
        region: Option<String>,
        /// Optional sub-prefix path inside the bucket.
        #[serde(default)]
        root: String,
    },
    /// Remote WebDAV HTTP/HTTPS directory share.
    WebDav {
        /// WebDAV root endpoint URL (e.g. `https://nas.local/remote.php/dav/files/user`).
        endpoint: String,
        /// Optional HTTP Basic/Digest username.
        #[serde(default)]
        username: Option<String>,
        /// Optional HTTP password / app token.
        #[serde(default)]
        password: Option<String>,
        /// Subdirectory root prefix (`"/"` for endpoint root).
        #[serde(default)]
        root: String,
    },
    /// Remote SFTP/SSH endpoint (`host[:port]`).
    Sftp {
        /// SSH server endpoint (`host:22`).
        endpoint: String,
        /// SSH login username.
        #[serde(default)]
        user: Option<String>,
        /// Optional path to OpenSSH private key file on the Hub host.
        #[serde(default)]
        key_path: Option<String>,
        /// Optional known hosts strategy (`"Accept"`, `"Strict"`, or `"Add"`).
        #[serde(default)]
        known_hosts_strategy: Option<String>,
        /// Remote directory root path.
        #[serde(default)]
        root: String,
    },
    /// Local filesystem directory accessed via OpenDAL (`services::Fs`).
    Fs {
        /// Directory path on disk.
        root: String,
    },
    /// In-memory OpenDAL operator for zero-I/O unit verification.
    Memory {
        /// Virtual root path (`"/"` default).
        #[serde(default)]
        root: String,
    },
}

impl fmt::Debug for OpenDalProviderConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::S3 {
                endpoint,
                bucket,
                region,
                access_key_id,
                root,
                ..
            } => f
                .debug_struct("S3")
                .field("endpoint", endpoint)
                .field("bucket", bucket)
                .field("region", region)
                .field("access_key_id", access_key_id)
                .field("secret_access_key", &"[REDACTED]")
                .field("root", root)
                .finish(),
            Self::CloudflareR2 {
                account_id,
                bucket,
                access_key_id,
                root,
                endpoint_override,
                ..
            } => f
                .debug_struct("CloudflareR2")
                .field("account_id", account_id)
                .field("bucket", bucket)
                .field("access_key_id", access_key_id)
                .field("secret_access_key", &"[REDACTED]")
                .field("root", root)
                .field("endpoint_override", endpoint_override)
                .finish(),
            Self::BackblazeB2 {
                bucket,
                application_key_id,
                bucket_id,
                endpoint,
                region,
                root,
                ..
            } => f
                .debug_struct("BackblazeB2")
                .field("bucket", bucket)
                .field("application_key_id", application_key_id)
                .field("application_key", &"[REDACTED]")
                .field("bucket_id", bucket_id)
                .field("endpoint", endpoint)
                .field("region", region)
                .field("root", root)
                .finish(),
            Self::WebDav {
                endpoint,
                username,
                root,
                ..
            } => f
                .debug_struct("WebDav")
                .field("endpoint", endpoint)
                .field("username", username)
                .field("password", &"[REDACTED]")
                .field("root", root)
                .finish(),
            Self::Sftp {
                endpoint,
                user,
                key_path,
                known_hosts_strategy,
                root,
            } => f
                .debug_struct("Sftp")
                .field("endpoint", endpoint)
                .field("user", user)
                .field("key_path", key_path)
                .field("known_hosts_strategy", known_hosts_strategy)
                .field("root", root)
                .finish(),
            Self::Fs { root } => f.debug_struct("Fs").field("root", root).finish(),
            Self::Memory { root } => f.debug_struct("Memory").field("root", root).finish(),
        }
    }
}

impl OpenDalProviderConfig {
    /// Returns the logical [`StorageBackendKind`] for this provider configuration.
    #[must_use]
    pub fn kind(&self) -> StorageBackendKind {
        match self {
            Self::S3 { .. } | Self::Fs { .. } => StorageBackendKind::S3,
            Self::CloudflareR2 { .. } => StorageBackendKind::CloudflareR2,
            Self::BackblazeB2 { .. } => StorageBackendKind::BackblazeB2,
            Self::WebDav { .. } => StorageBackendKind::WebDav,
            Self::Sftp { .. } => StorageBackendKind::Sftp,
            Self::Memory { .. } => StorageBackendKind::Memory,
        }
    }

    /// Validates fields and builds the corresponding [`opendal::Operator`].
    ///
    /// # Errors
    /// Returns `UMHError::Config` if required connection fields are empty or OpenDAL initialization fails.
    pub fn build_operator(&self) -> Result<Operator, UMHError> {
        match self {
            Self::S3 {
                endpoint,
                bucket,
                region,
                access_key_id,
                secret_access_key,
                root,
            } => {
                if bucket.trim().is_empty()
                    || access_key_id.trim().is_empty()
                    || secret_access_key.trim().is_empty()
                {
                    return Err(UMHError::Config(
                        "S3 backend requires non-empty bucket, access_key_id, and secret_access_key"
                            .to_string(),
                    ));
                }
                let mut builder = services::S3::default()
                    .bucket(bucket.trim())
                    .region(if region.trim().is_empty() {
                        "us-east-1"
                    } else {
                        region.trim()
                    })
                    .access_key_id(access_key_id.trim())
                    .secret_access_key(secret_access_key.trim())
                    .root(normalize_root_prefix(root));
                if let Some(ep) = endpoint.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    builder = builder.endpoint(ep);
                }
                Operator::new(builder).map_err(|e| {
                    UMHError::Config(format!("Failed initializing S3 OpenDAL operator: {e}"))
                })
            }
            Self::CloudflareR2 {
                account_id,
                bucket,
                access_key_id,
                secret_access_key,
                root,
                endpoint_override,
            } => {
                if bucket.trim().is_empty()
                    || access_key_id.trim().is_empty()
                    || secret_access_key.trim().is_empty()
                    || (account_id.trim().is_empty()
                        && endpoint_override
                            .as_deref()
                            .is_none_or(|s| s.trim().is_empty()))
                {
                    return Err(UMHError::Config(
                        "Cloudflare R2 backend requires account_id (or endpoint_override), bucket, access_key_id, and secret_access_key"
                            .to_string(),
                    ));
                }
                let ep = endpoint_override
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| {
                        format!("https://{}.r2.cloudflarestorage.com", account_id.trim())
                    });
                let builder = services::S3::default()
                    .bucket(bucket.trim())
                    .region("auto")
                    .endpoint(&ep)
                    .access_key_id(access_key_id.trim())
                    .secret_access_key(secret_access_key.trim())
                    .root(normalize_root_prefix(root));
                Operator::new(builder).map_err(|e| {
                    UMHError::Config(format!(
                        "Failed initializing Cloudflare R2 OpenDAL operator: {e}"
                    ))
                })
            }
            Self::BackblazeB2 {
                bucket,
                application_key_id,
                application_key,
                bucket_id,
                endpoint,
                region,
                root,
            } => {
                if bucket.trim().is_empty()
                    || application_key_id.trim().is_empty()
                    || application_key.trim().is_empty()
                {
                    return Err(UMHError::Config(
                        "Backblaze B2 backend requires bucket, application_key_id, and application_key"
                            .to_string(),
                    ));
                }
                if let Some(ep) = endpoint.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    let builder = services::S3::default()
                        .bucket(bucket.trim())
                        .region(
                            region
                                .as_deref()
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .unwrap_or("us-west-004"),
                        )
                        .endpoint(ep)
                        .access_key_id(application_key_id.trim())
                        .secret_access_key(application_key.trim())
                        .root(normalize_root_prefix(root));
                    return Operator::new(builder).map_err(|e| {
                        UMHError::Config(format!("Failed initializing B2-S3 OpenDAL operator: {e}"))
                    });
                }
                let b_id = bucket_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        UMHError::Config(
                            "Native Backblaze B2 backend requires bucket_id when S3 endpoint is omitted"
                                .to_string(),
                        )
                    })?;
                let builder = services::B2::default()
                    .bucket(bucket.trim())
                    .bucket_id(b_id)
                    .application_key_id(application_key_id.trim())
                    .application_key(application_key.trim())
                    .root(normalize_root_prefix(root));
                Operator::new(builder).map_err(|e| {
                    UMHError::Config(format!(
                        "Failed initializing native B2 OpenDAL operator: {e}"
                    ))
                })
            }
            Self::WebDav {
                endpoint,
                username,
                password,
                root,
            } => {
                if endpoint.trim().is_empty() {
                    return Err(UMHError::Config(
                        "WebDAV backend requires non-empty endpoint URL".to_string(),
                    ));
                }
                let mut builder = services::Webdav::default()
                    .endpoint(endpoint.trim())
                    .root(normalize_root_prefix(root));
                if let Some(u) = username.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    builder = builder.username(u);
                }
                if let Some(p) = password.as_deref().filter(|s| !s.is_empty()) {
                    builder = builder.password(p);
                }
                Operator::new(builder).map_err(|e| {
                    UMHError::Config(format!("Failed initializing WebDAV OpenDAL operator: {e}"))
                })
            }
            Self::Sftp {
                endpoint,
                user,
                key_path,
                known_hosts_strategy,
                root,
            } => {
                if endpoint.trim().is_empty() {
                    return Err(UMHError::Config(
                        "SFTP backend requires non-empty endpoint (host:port)".to_string(),
                    ));
                }
                let mut builder = services::Sftp::default()
                    .endpoint(endpoint.trim())
                    .root(normalize_root_prefix(root));
                if let Some(u) = user.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    builder = builder.user(u);
                }
                if let Some(kp) = key_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    builder = builder.key(kp);
                }
                if let Some(kh) = known_hosts_strategy
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    builder = builder.known_hosts_strategy(kh);
                }
                Operator::new(builder).map_err(|e| {
                    UMHError::Config(format!("Failed initializing SFTP OpenDAL operator: {e}"))
                })
            }
            Self::Fs { root } => {
                if root.trim().is_empty() {
                    return Err(UMHError::Config(
                        "OpenDAL Fs backend requires non-empty root directory".to_string(),
                    ));
                }
                let builder = services::Fs::default().root(root.trim());
                Operator::new(builder).map_err(|e| {
                    UMHError::Config(format!("Failed initializing Fs OpenDAL operator: {e}"))
                })
            }
            Self::Memory { root } => {
                let builder = services::Memory::default().root(normalize_root_prefix(root));
                Operator::new(builder).map_err(|e| {
                    UMHError::Config(format!("Failed initializing Memory OpenDAL operator: {e}"))
                })
            }
        }
    }
}

fn normalize_root_prefix(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        "/"
    } else {
        trimmed
    }
}

/// Canonical asynchronous storage backend trait unifying local sandboxed filesystems
/// and Apache OpenDAL cloud/NAS backends (`Subphase 3.2.1`).
#[async_trait]
pub trait StorageBackend: Send + Sync {
    /// Returns the concrete backend driver type.
    fn backend_kind(&self) -> StorageBackendKind;

    /// Returns the storage root descriptor associated with this backend.
    fn root_descriptor(&self) -> &StorageRootDescriptor;

    /// Returns the protocol capability matrix advertised by this backend.
    fn capabilities(&self) -> StorageCapabilities;

    /// Probes backend connectivity and returns current lifecycle status.
    ///
    /// # Errors
    /// Returns `UMHError::StorageRootUnavailable` if offline or unreachable.
    async fn probe(&self) -> Result<StorageRootStatus, UMHError>;

    /// Fetches file or directory metadata at `path`.
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` or `UMHError::StorageIo`.
    async fn metadata(&self, path: &VfsPath) -> Result<VfsMetadata, UMHError>;

    /// Lists direct children of directory `path`.
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` or `UMHError::StorageIo`.
    async fn read_dir(&self, path: &VfsPath) -> Result<Vec<VfsDirEntry>, UMHError>;

    /// Reads an exact byte slice `[offset .. offset + length)` from `path`.
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` or `UMHError::StorageIo`.
    async fn read_range(
        &self,
        path: &VfsPath,
        offset: u64,
        length: usize,
    ) -> Result<Vec<u8>, UMHError>;

    /// Computes streaming BLAKE3-256 digest of `path`.
    ///
    /// # Errors
    /// Returns `UMHError::NotFound` or `UMHError::StorageIo`.
    async fn compute_blake3(&self, path: &VfsPath) -> Result<[u8; 32], UMHError>;

    /// Creates a directory at `path`.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if read-only locked.
    async fn create_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError>;

    /// Writes `data` atomically as a complete object/file at `path`.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if read-only locked.
    async fn write_bytes(&self, path: &VfsPath, data: &[u8]) -> Result<(), UMHError>;

    /// Writes `data` at byte `offset` in `path`.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if read-only locked.
    async fn write_chunk(
        &self,
        path: &VfsPath,
        offset: u64,
        data: &[u8],
    ) -> Result<usize, UMHError>;

    /// Moves/renames an entry from `from` to `to`.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if read-only locked.
    async fn rename(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError>;

    /// Copies an object/file from `from` to `to`.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if read-only locked.
    async fn copy(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError>;

    /// Deletes a regular file/object at `path`.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if read-only locked.
    async fn delete_file(&self, path: &VfsPath) -> Result<(), UMHError>;

    /// Deletes a directory at `path`.
    ///
    /// # Errors
    /// Returns `UMHError::HardwareReadOnlyViolation` if read-only locked.
    async fn delete_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError>;
}

/// Local filesystem backend strictly jailed by [`StorageSandbox`] via [`LocalFileSystemVfs`].
pub struct LocalFsBackend {
    vfs: LocalFileSystemVfs,
}

impl LocalFsBackend {
    /// Constructs a sandbox-jailed local filesystem backend.
    #[must_use]
    pub fn new(sandbox: StorageSandbox, capabilities: StorageCapabilities) -> Self {
        Self {
            vfs: LocalFileSystemVfs::new(sandbox, capabilities),
        }
    }

    /// Wraps an existing [`LocalFileSystemVfs`].
    #[must_use]
    pub fn from_vfs(vfs: LocalFileSystemVfs) -> Self {
        Self { vfs }
    }

    /// Returns a reference to the underlying [`LocalFileSystemVfs`].
    #[must_use]
    pub fn vfs(&self) -> &LocalFileSystemVfs {
        &self.vfs
    }
}

#[async_trait]
impl StorageBackend for LocalFsBackend {
    fn backend_kind(&self) -> StorageBackendKind {
        StorageBackendKind::LocalFs
    }

    fn root_descriptor(&self) -> &StorageRootDescriptor {
        self.vfs.root_descriptor()
    }

    fn capabilities(&self) -> StorageCapabilities {
        self.vfs.capabilities()
    }

    async fn probe(&self) -> Result<StorageRootStatus, UMHError> {
        let mut vfs = self.vfs.clone();
        vfs.check_health().await
    }

    async fn metadata(&self, path: &VfsPath) -> Result<VfsMetadata, UMHError> {
        self.vfs.metadata(path).await
    }

    async fn read_dir(&self, path: &VfsPath) -> Result<Vec<VfsDirEntry>, UMHError> {
        self.vfs.read_dir(path).await
    }

    async fn read_range(
        &self,
        path: &VfsPath,
        offset: u64,
        length: usize,
    ) -> Result<Vec<u8>, UMHError> {
        self.vfs.read_range(path, offset, length).await
    }

    async fn compute_blake3(&self, path: &VfsPath) -> Result<[u8; 32], UMHError> {
        self.vfs.compute_blake3(path).await
    }

    async fn create_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError> {
        self.vfs.create_dir(path, recursive).await
    }

    async fn write_bytes(&self, path: &VfsPath, data: &[u8]) -> Result<(), UMHError> {
        self.vfs.write_chunk(path, 0, data).await?;
        Ok(())
    }

    async fn write_chunk(
        &self,
        path: &VfsPath,
        offset: u64,
        data: &[u8],
    ) -> Result<usize, UMHError> {
        self.vfs.write_chunk(path, offset, data).await
    }

    async fn rename(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        self.vfs.rename(from, to).await
    }

    async fn copy(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        self.vfs.copy(from, to).await
    }

    async fn delete_file(&self, path: &VfsPath) -> Result<(), UMHError> {
        self.vfs.delete_file(path).await
    }

    async fn delete_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError> {
        self.vfs.delete_dir(path, recursive).await
    }
}

/// Apache OpenDAL cloud/NAS backend supporting S3, Cloudflare R2, Backblaze B2, WebDAV, and SFTP.
#[derive(Clone)]
pub struct OpenDalBackend {
    kind: StorageBackendKind,
    descriptor: StorageRootDescriptor,
    operator: Operator,
}

impl OpenDalBackend {
    /// Initializes an [`OpenDalBackend`] from declarative [`OpenDalProviderConfig`].
    ///
    /// # Errors
    /// Returns `UMHError::Config` if provider settings are invalid or operator setup fails.
    pub fn from_config(
        config: &OpenDalProviderConfig,
        descriptor: StorageRootDescriptor,
    ) -> Result<Self, UMHError> {
        let operator = config.build_operator()?;
        Ok(Self {
            kind: config.kind(),
            descriptor,
            operator,
        })
    }

    /// Constructs an [`OpenDalBackend`] directly from an already configured [`opendal::Operator`].
    #[must_use]
    pub fn from_operator(
        kind: StorageBackendKind,
        descriptor: StorageRootDescriptor,
        operator: Operator,
    ) -> Self {
        Self {
            kind,
            descriptor,
            operator,
        }
    }

    /// Returns a reference to the underlying [`opendal::Operator`].
    #[must_use]
    pub fn operator(&self) -> &Operator {
        &self.operator
    }

    fn ensure_writable(&self) -> Result<(), UMHError> {
        if self.descriptor.access_mode == StorageAccessMode::ReadOnly
            || self.descriptor.status == StorageRootStatus::ReadOnlyLocked
        {
            return Err(UMHError::HardwareReadOnlyViolation);
        }
        Ok(())
    }

    fn opendal_key(path: &VfsPath, is_dir: bool) -> String {
        let trimmed = path.as_str().trim_start_matches('/');
        if trimmed.is_empty() {
            if is_dir {
                "/".to_string()
            } else {
                String::new()
            }
        } else if is_dir && !trimmed.ends_with('/') {
            format!("{trimmed}/")
        } else {
            trimmed.to_string()
        }
    }

    fn map_opendal_err(err: opendal::Error, path_hint: &str) -> UMHError {
        match err.kind() {
            opendal::ErrorKind::NotFound => {
                UMHError::NotFound(format!("Remote path not found: '{path_hint}'"))
            }
            opendal::ErrorKind::PermissionDenied => UMHError::PermissionDenied {
                reason: format!("Remote storage permission denied for '{path_hint}': {err}"),
            },
            _ => UMHError::StorageIo(format!("OpenDAL I/O error for '{path_hint}': {err}")),
        }
    }

    fn map_meta(path: &VfsPath, meta: &opendal::Metadata) -> VfsMetadata {
        let file_type = match meta.mode() {
            EntryMode::DIR => VfsFileType::Directory,
            _ => VfsFileType::File,
        };
        let modified_at_utc_ms = meta
            .last_modified()
            .and_then(|ts| u64::try_from(ts.into_inner().as_millisecond()).ok());
        VfsMetadata {
            file_type,
            size_bytes: meta.content_length(),
            modified_at_utc_ms,
            created_at_utc_ms: None,
            accessed_at_utc_ms: None,
            is_readonly: false,
            mime_type: if file_type == VfsFileType::Directory {
                None
            } else {
                path.file_name().and_then(guess_mime_type)
            },
            blake3_hash: None,
        }
    }
}

#[async_trait]
impl StorageBackend for OpenDalBackend {
    fn backend_kind(&self) -> StorageBackendKind {
        self.kind
    }

    fn root_descriptor(&self) -> &StorageRootDescriptor {
        &self.descriptor
    }

    fn capabilities(&self) -> StorageCapabilities {
        let info = self.operator.info();
        let cap = info.capability();
        StorageCapabilities {
            supports_streaming_reads: cap.read(),
            supports_atomic_rename: cap.rename(),
            supports_versioning: false,
            supports_symlinks: false,
            is_network_remote: !matches!(
                self.kind,
                StorageBackendKind::LocalFs | StorageBackendKind::Memory
            ),
            is_hardware_write_protected: self.descriptor.access_mode == StorageAccessMode::ReadOnly,
        }
    }

    async fn probe(&self) -> Result<StorageRootStatus, UMHError> {
        self.operator
            .check()
            .await
            .map_err(|e| UMHError::StorageRootUnavailable {
                root_id: self.descriptor.id.to_string(),
                status: format!("Offline ({e})"),
            })?;
        Ok(StorageRootStatus::Active)
    }

    async fn metadata(&self, path: &VfsPath) -> Result<VfsMetadata, UMHError> {
        if path.is_root() {
            return Ok(VfsMetadata {
                file_type: VfsFileType::Directory,
                size_bytes: 0,
                modified_at_utc_ms: None,
                created_at_utc_ms: None,
                accessed_at_utc_ms: None,
                is_readonly: self.descriptor.access_mode == StorageAccessMode::ReadOnly,
                mime_type: None,
                blake3_hash: None,
            });
        }
        let key = Self::opendal_key(path, false);
        match self.operator.stat(&key).await {
            Ok(meta) => Ok(Self::map_meta(path, &meta)),
            Err(err) if err.kind() == opendal::ErrorKind::NotFound => {
                let dir_key = Self::opendal_key(path, true);
                let meta = self
                    .operator
                    .stat(&dir_key)
                    .await
                    .map_err(|e| Self::map_opendal_err(e, path.as_str()))?;
                Ok(Self::map_meta(path, &meta))
            }
            Err(err) => Err(Self::map_opendal_err(err, path.as_str())),
        }
    }

    async fn read_dir(&self, path: &VfsPath) -> Result<Vec<VfsDirEntry>, UMHError> {
        let dir_key = Self::opendal_key(path, true);
        let listed = self
            .operator
            .list(&dir_key)
            .await
            .map_err(|e| Self::map_opendal_err(e, path.as_str()))?;

        let mut entries = Vec::new();
        for entry in listed {
            let rel_path = entry.path().trim_matches('/');
            let normalized_dir = dir_key.trim_matches('/');
            if rel_path == normalized_dir || rel_path.is_empty() {
                continue;
            }
            let name = entry.name().trim_end_matches('/').to_string();
            if name.is_empty() {
                continue;
            }
            let Ok(child_vfs) = VfsPath::new(&format!("/{rel_path}")) else {
                continue;
            };
            let meta = Self::map_meta(&child_vfs, entry.metadata());
            entries.push(VfsDirEntry {
                name,
                path: child_vfs,
                metadata: meta,
            });
        }
        Ok(entries)
    }

    async fn read_range(
        &self,
        path: &VfsPath,
        offset: u64,
        length: usize,
    ) -> Result<Vec<u8>, UMHError> {
        if length == 0 {
            return Ok(Vec::new());
        }
        let key = Self::opendal_key(path, false);
        let end = offset.saturating_add(length as u64);
        let buf = self
            .operator
            .read_with(&key)
            .range(offset..end)
            .await
            .map_err(|e| Self::map_opendal_err(e, path.as_str()))?;
        Ok(buf.to_vec())
    }

    async fn compute_blake3(&self, path: &VfsPath) -> Result<[u8; 32], UMHError> {
        let meta = self.metadata(path).await?;
        let mut hasher = blake3::Hasher::new();
        let mut offset = 0u64;
        while offset < meta.size_bytes {
            let to_read = (meta.size_bytes - offset).min(OPENDAL_HASH_CHUNK_BYTES as u64) as usize;
            let chunk = self.read_range(path, offset, to_read).await?;
            if chunk.is_empty() {
                break;
            }
            hasher.update(&chunk);
            offset = offset.saturating_add(chunk.len() as u64);
        }
        Ok(*hasher.finalize().as_bytes())
    }

    async fn create_dir(&self, path: &VfsPath, _recursive: bool) -> Result<(), UMHError> {
        self.ensure_writable()?;
        if path.is_root() {
            return Ok(());
        }
        let key = Self::opendal_key(path, true);
        self.operator
            .create_dir(&key)
            .await
            .map_err(|e| Self::map_opendal_err(e, path.as_str()))
    }

    async fn write_bytes(&self, path: &VfsPath, data: &[u8]) -> Result<(), UMHError> {
        self.ensure_writable()?;
        if let Some(quota) = self.descriptor.quota_bytes {
            if (data.len() as u64) > quota {
                return Err(UMHError::QuotaExceeded {
                    current_bytes: data.len() as u64,
                    max_bytes: quota,
                });
            }
        }
        let key = Self::opendal_key(path, false);
        self.operator
            .write(&key, data.to_vec())
            .await
            .map(|_| ())
            .map_err(|e| Self::map_opendal_err(e, path.as_str()))
    }

    async fn write_chunk(
        &self,
        path: &VfsPath,
        offset: u64,
        data: &[u8],
    ) -> Result<usize, UMHError> {
        self.ensure_writable()?;
        if offset == 0 {
            self.write_bytes(path, data).await?;
            return Ok(data.len());
        }
        // Object stores do not generally allow random mid-object mutation in place;
        // assemble cleanly from existing prefix up to `offset`.
        let key = Self::opendal_key(path, false);
        let mut combined = match self.operator.read(&key).await {
            Ok(existing) => existing.to_vec(),
            Err(err) if err.kind() == opendal::ErrorKind::NotFound => Vec::new(),
            Err(err) => return Err(Self::map_opendal_err(err, path.as_str())),
        };
        let end = (offset as usize).saturating_add(data.len());
        if combined.len() < end {
            combined.resize(end, 0);
        }
        combined[(offset as usize)..end].copy_from_slice(data);
        self.write_bytes(path, &combined).await?;
        Ok(data.len())
    }

    async fn rename(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        self.ensure_writable()?;
        let src = Self::opendal_key(from, false);
        let dst = Self::opendal_key(to, false);
        if self.operator.info().capability().rename() {
            self.operator
                .rename(&src, &dst)
                .await
                .map_err(|e| Self::map_opendal_err(e, from.as_str()))
        } else {
            self.operator
                .copy(&src, &dst)
                .await
                .map(|_| ())
                .map_err(|e| Self::map_opendal_err(e, from.as_str()))?;
            self.operator
                .delete(&src)
                .await
                .map_err(|e| Self::map_opendal_err(e, from.as_str()))
        }
    }

    async fn copy(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        self.ensure_writable()?;
        let src = Self::opendal_key(from, false);
        let dst = Self::opendal_key(to, false);
        if self.operator.info().capability().copy() {
            self.operator
                .copy(&src, &dst)
                .await
                .map(|_| ())
                .map_err(|e| Self::map_opendal_err(e, from.as_str()))
        } else {
            let bytes = self
                .operator
                .read(&src)
                .await
                .map_err(|e| Self::map_opendal_err(e, from.as_str()))?;
            self.write_bytes(to, &bytes.to_vec()).await
        }
    }

    async fn delete_file(&self, path: &VfsPath) -> Result<(), UMHError> {
        self.ensure_writable()?;
        let key = Self::opendal_key(path, false);
        self.operator
            .delete(&key)
            .await
            .map_err(|e| Self::map_opendal_err(e, path.as_str()))
    }

    async fn delete_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError> {
        self.ensure_writable()?;
        if path.is_root() {
            return Err(UMHError::PermissionDenied {
                reason: "Refusing to delete storage root '/'".to_string(),
            });
        }
        let dir_key = Self::opendal_key(path, true);
        if recursive {
            self.operator
                .delete_with(&dir_key)
                .recursive(true)
                .await
                .map_err(|e| Self::map_opendal_err(e, path.as_str()))
        } else {
            self.operator
                .delete(&dir_key)
                .await
                .map_err(|e| Self::map_opendal_err(e, path.as_str()))
        }
    }
}

/// Adapter exposing any [`OpenDalBackend`] through the synchronous-health [`VirtualFileSystem`] trait.
#[derive(Clone)]
pub struct OpenDalVfsAdapter(pub OpenDalBackend);

impl OpenDalBackend {
    /// Returns a [`VirtualFileSystem`]-compatible adapter view of this backend.
    #[must_use]
    pub fn into_vfs(self) -> OpenDalVfsAdapter {
        OpenDalVfsAdapter(self)
    }
}

#[async_trait]
impl VirtualFileSystem for OpenDalVfsAdapter {
    fn root_descriptor(&self) -> &StorageRootDescriptor {
        &self.0.descriptor
    }

    fn capabilities(&self) -> StorageCapabilities {
        StorageBackend::capabilities(&self.0)
    }

    async fn metadata(&self, path: &VfsPath) -> Result<VfsMetadata, UMHError> {
        StorageBackend::metadata(&self.0, path).await
    }

    async fn read_dir(&self, path: &VfsPath) -> Result<Vec<VfsDirEntry>, UMHError> {
        StorageBackend::read_dir(&self.0, path).await
    }

    async fn read_range(
        &self,
        path: &VfsPath,
        offset: u64,
        length: usize,
    ) -> Result<Vec<u8>, UMHError> {
        StorageBackend::read_range(&self.0, path, offset, length).await
    }

    async fn compute_blake3(&self, path: &VfsPath) -> Result<[u8; 32], UMHError> {
        StorageBackend::compute_blake3(&self.0, path).await
    }

    async fn create_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError> {
        StorageBackend::create_dir(&self.0, path, recursive).await
    }

    async fn write_chunk(
        &self,
        path: &VfsPath,
        offset: u64,
        data: &[u8],
    ) -> Result<usize, UMHError> {
        StorageBackend::write_chunk(&self.0, path, offset, data).await
    }

    async fn rename(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        StorageBackend::rename(&self.0, from, to).await
    }

    async fn copy(&self, from: &VfsPath, to: &VfsPath) -> Result<(), UMHError> {
        StorageBackend::copy(&self.0, from, to).await
    }

    async fn truncate(&self, path: &VfsPath, size: u64) -> Result<(), UMHError> {
        self.0.ensure_writable()?;
        let key = OpenDalBackend::opendal_key(path, false);
        let mut bytes = self
            .0
            .operator
            .read(&key)
            .await
            .map_err(|e| OpenDalBackend::map_opendal_err(e, path.as_str()))?
            .to_vec();
        bytes.resize(size as usize, 0);
        self.0.write_bytes(path, &bytes).await
    }

    async fn delete_file(&self, path: &VfsPath) -> Result<(), UMHError> {
        StorageBackend::delete_file(&self.0, path).await
    }

    async fn delete_dir(&self, path: &VfsPath, recursive: bool) -> Result<(), UMHError> {
        StorageBackend::delete_dir(&self.0, path, recursive).await
    }

    async fn check_health(&mut self) -> Result<StorageRootStatus, UMHError> {
        let status = StorageBackend::probe(&self.0).await?;
        self.0.descriptor.status = status;
        Ok(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::{StorageClass, StorageRootId};

    fn test_descriptor(id: &str, access_mode: StorageAccessMode) -> StorageRootDescriptor {
        StorageRootDescriptor {
            id: StorageRootId::new(id).expect("valid root id"),
            name: "Cloud Test Bucket".to_string(),
            canonical_host_path: "opendal://test".to_string(),
            storage_class: StorageClass::NetworkShare,
            access_mode,
            status: StorageRootStatus::Active,
            quota_bytes: Some(1_048_576),
            used_bytes: 0,
            available_bytes: 1_048_576,
            created_at_epoch_secs: 1_750_000_000,
            last_health_check_epoch_secs: 1_750_000_000,
        }
    }

    #[tokio::test]
    async fn opendal_memory_and_fs_backends_support_rw_range_blake3_and_readonly_guard() {
        let mem_cfg = OpenDalProviderConfig::Memory {
            root: "/".to_string(),
        };
        let backend = OpenDalBackend::from_config(
            &mem_cfg,
            test_descriptor("root_mem_cloud", StorageAccessMode::ReadWrite),
        )
        .expect("build opendal memory backend");

        assert_eq!(
            backend.probe().await.expect("probe"),
            StorageRootStatus::Active
        );

        let dir_path = VfsPath::new("/movies").expect("dir");
        backend.create_dir(&dir_path, true).await.expect("mkdir");

        let file_path = VfsPath::new("/movies/trailer.mp4").expect("file");
        let payload = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        backend
            .write_bytes(&file_path, payload)
            .await
            .expect("write object");

        let meta = backend.metadata(&file_path).await.expect("stat");
        assert_eq!(meta.file_type, VfsFileType::File);
        assert_eq!(meta.size_bytes, payload.len() as u64);

        let slice = backend
            .read_range(&file_path, 10, 6)
            .await
            .expect("byte range read");
        assert_eq!(&slice, b"ABCDEF");

        let digest = backend.compute_blake3(&file_path).await.expect("blake3");
        assert_eq!(digest, *blake3::hash(payload).as_bytes());

        let copied = VfsPath::new("/movies/trailer-copy.mp4").expect("copy path");
        backend.copy(&file_path, &copied).await.expect("copy");
        let list = backend.read_dir(&dir_path).await.expect("list");
        assert_eq!(list.len(), 2);

        let ro_backend = OpenDalBackend::from_config(
            &mem_cfg,
            test_descriptor("root_mem_ro", StorageAccessMode::ReadOnly),
        )
        .expect("build ro backend");
        assert!(matches!(
            ro_backend.write_bytes(&file_path, b"mutated").await,
            Err(UMHError::HardwareReadOnlyViolation)
        ));
    }

    #[tokio::test]
    async fn local_fs_backend_delegates_through_storage_sandbox() {
        let tmp = std::env::temp_dir().join(format!(
            "umh_local_backend_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&tmp).expect("mkdir");
        let canonical = std::fs::canonicalize(&tmp).expect("canonicalize");
        std::fs::write(canonical.join("sample.txt"), b"sandboxed-hello").expect("write");

        let desc = StorageRootDescriptor {
            id: StorageRootId::new("root_local_sandbox").expect("id"),
            name: "Local Sandbox".to_string(),
            canonical_host_path: canonical.display().to_string(),
            storage_class: StorageClass::LocalDisk,
            access_mode: StorageAccessMode::ReadOnly,
            status: StorageRootStatus::Active,
            quota_bytes: None,
            used_bytes: 15,
            available_bytes: 1024,
            created_at_epoch_secs: 1_750_000_000,
            last_health_check_epoch_secs: 1_750_000_000,
        };
        let sandbox = StorageSandbox::new(desc).expect("sandbox");
        let local = LocalFsBackend::new(sandbox, StorageCapabilities::standard_local());

        assert_eq!(local.backend_kind(), StorageBackendKind::LocalFs);
        let p = VfsPath::new("/sample.txt").expect("path");
        assert_eq!(local.read_range(&p, 10, 5).await.expect("read"), b"hello");
        assert!(matches!(
            local.write_bytes(&p, b"denied").await,
            Err(UMHError::HardwareReadOnlyViolation)
        ));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn provider_configs_construct_operators_and_redact_secrets_in_debug() {
        let r2 = OpenDalProviderConfig::CloudflareR2 {
            account_id: "acct123".to_string(),
            bucket: "umh-bucket".to_string(),
            access_key_id: "AKIA_TEST".to_string(),
            secret_access_key: "SUPER_SECRET_KEY".to_string(),
            root: "/media".to_string(),
            endpoint_override: None,
        };
        assert_eq!(r2.kind(), StorageBackendKind::CloudflareR2);
        let dbg_r2 = format!("{r2:?}");
        assert!(!dbg_r2.contains("SUPER_SECRET_KEY"));
        assert!(dbg_r2.contains("[REDACTED]"));
        assert!(r2.build_operator().is_ok());

        let b2 = OpenDalProviderConfig::BackblazeB2 {
            bucket: "b2-bucket".to_string(),
            application_key_id: "key123".to_string(),
            application_key: "B2_SECRET".to_string(),
            bucket_id: Some("bucket-id-123".to_string()),
            endpoint: None,
            region: None,
            root: "/".to_string(),
        };
        assert!(!format!("{b2:?}").contains("B2_SECRET"));
        assert!(b2.build_operator().is_ok());

        let webdav = OpenDalProviderConfig::WebDav {
            endpoint: "https://nas.example.com/dav".to_string(),
            username: Some("alice".to_string()),
            password: Some("DAV_PASS".to_string()),
            root: "/".to_string(),
        };
        assert!(!format!("{webdav:?}").contains("DAV_PASS"));
        assert!(webdav.build_operator().is_ok());

        let sftp = OpenDalProviderConfig::Sftp {
            endpoint: "nas.example.com:22".to_string(),
            user: Some("media".to_string()),
            key_path: None,
            known_hosts_strategy: Some("Accept".to_string()),
            root: "/srv/media".to_string(),
        };
        assert!(sftp.build_operator().is_ok());
    }
}
