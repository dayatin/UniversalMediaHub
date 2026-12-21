//! Multi-root `StorageBackend` indexer & removable-drive replica synchronizer (`Subphase 4.1.1`).
//!
//! Scans both [`umh_storage::LocalFsBackend`] (Windows/Linux/macOS local & removable drives)
//! and [`umh_storage::OpenDalBackend`] (NAS/WebDAV/S3/R2/B2/SFTP) roots into the 6-entity
//! [`MeshMetadataRepository`] (`logical_files`, `physical_replicas`, and Ed25519-signed `metadata_events`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use umh_core::error::UMHError;
use umh_crypto::identity::DeviceIdentityKeypair;
use umh_storage::{
    guess_mime_type, HlcTimestamp, LogicalLibraryRecord, MeshMetadataRepository, MetadataEventOp,
    MetadataEventPayload, MetadataReconciler, PhysicalDeviceRecord, PhysicalReplicaRecord,
    ReconcileOutcome, SignedMetadataEvent, StorageBackend, StorageNodeRecord, StorageSourceRecord,
    VfsFileType, VfsPath,
};

/// Summary returned after indexing a single [`StorageBackend`] root into [`MeshMetadataRepository`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexRootReport {
    /// Storage source ID that was scanned.
    pub source_id: String,
    /// Number of regular files indexed.
    pub files_indexed: usize,
    /// Total bytes indexed across all discovered files.
    pub bytes_indexed: u64,
    /// Number of new signed metadata events emitted and applied.
    pub events_emitted: usize,
}

/// Multi-root indexer bridging any [`StorageBackend`] to the 6-entity distributed metadata store.
pub struct MultiRootIndexer {
    repo: MeshMetadataRepository,
    reconciler: MetadataReconciler,
    keypair: Arc<DeviceIdentityKeypair>,
    node_id: String,
    node_name: String,
    last_hlc: Mutex<Option<HlcTimestamp>>,
}

impl MultiRootIndexer {
    /// Creates a new [`MultiRootIndexer`] for a running `umh-node`.
    #[must_use]
    pub fn new(
        repo: MeshMetadataRepository,
        keypair: Arc<DeviceIdentityKeypair>,
        node_id: impl Into<String>,
        node_name: impl Into<String>,
    ) -> Self {
        let reconciler = MetadataReconciler::new(repo.clone());
        Self {
            repo,
            reconciler,
            keypair,
            node_id: node_id.into(),
            node_name: node_name.into(),
            last_hlc: Mutex::new(None),
        }
    }

    fn now_ms() -> u64 {
        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        u64::try_from(dur.as_millis()).unwrap_or(u64::MAX)
    }

    fn next_hlc(&self) -> HlcTimestamp {
        let now = Self::now_ms();
        let mut guard = self
            .last_hlc
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let next = HlcTimestamp::next_local(now, &self.node_id, guard.as_ref());
        *guard = Some(next.clone());
        next
    }

    /// Registers this physical device, storage node, logical library, and storage source in SQLite.
    ///
    /// # Errors
    /// Returns [`UMHError`] on SQLite failure.
    pub async fn register_source(
        &self,
        source_id: &str,
        library_id: &str,
        backend: &dyn StorageBackend,
    ) -> Result<(), UMHError> {
        let now_i64 = i64::try_from(Self::now_ms()).unwrap_or(i64::MAX);
        let desc = backend.root_descriptor();

        self.repo
            .upsert_physical_device(&PhysicalDeviceRecord {
                device_id: self.keypair.device_id(),
                public_key_hex: hex::encode(self.keypair.signing_public()),
                visual_fingerprint: Some(self.keypair.visual_fingerprint()),
                os_platform: std::env::consts::OS.to_string(),
                display_name: self.node_name.clone(),
                capabilities_json: "{}".to_string(),
                revoked: false,
                created_at_ms: now_i64,
                updated_at_ms: now_i64,
            })
            .await?;

        self.repo
            .upsert_storage_node(&StorageNodeRecord {
                node_id: self.node_id.clone(),
                device_id: self.keypair.device_id(),
                role: "StandaloneNode".to_string(),
                endpoints_json: "{}".to_string(),
                status: "Online".to_string(),
                last_seen_ms: now_i64,
                created_at_ms: now_i64,
            })
            .await?;

        self.repo
            .upsert_logical_library(&LogicalLibraryRecord {
                library_id: library_id.to_string(),
                name: format!("Library {library_id}"),
                profile_type: "Mixed".to_string(),
                acl_json: "{}".to_string(),
                created_at_ms: now_i64,
                updated_at_ms: now_i64,
            })
            .await?;

        self.repo
            .upsert_storage_source(&StorageSourceRecord {
                source_id: source_id.to_string(),
                node_id: self.node_id.clone(),
                legacy_root_id: Some(desc.id.as_str().to_string()),
                backend_kind: backend.backend_kind().to_string(),
                name: desc.name.clone(),
                root_uri: desc.canonical_host_path.clone(),
                access_mode: format!("{:?}", desc.access_mode),
                status: format!("{:?}", desc.status),
                created_at_ms: now_i64,
                updated_at_ms: now_i64,
            })
            .await?;

        Ok(())
    }

    /// Recursively indexes any [`StorageBackend`] (`LocalFsBackend` or `OpenDalBackend`) into
    /// `logical_files`, `physical_replicas` (with BLAKE3 hashes), and signed `metadata_events`.
    ///
    /// # Errors
    /// Returns [`UMHError`] if reading the backend or writing SQLite fails.
    pub async fn index_backend_root(
        &self,
        source_id: &str,
        library_id: &str,
        backend: &dyn StorageBackend,
    ) -> Result<IndexRootReport, UMHError> {
        self.register_source(source_id, library_id, backend).await?;

        let root_path = VfsPath::new("/")?;
        let mut stack = vec![root_path];
        let mut files_indexed = 0usize;
        let mut bytes_indexed = 0u64;
        let mut events_emitted = 0usize;

        while let Some(dir) = stack.pop() {
            let entries = backend.read_dir(&dir).await?;
            for entry in entries {
                if entry.name.starts_with('.')
                    || entry.name == ".umh-staging"
                    || entry.name == ".umh-versions"
                {
                    continue;
                }
                if entry.metadata.file_type == VfsFileType::Directory {
                    stack.push(entry.path);
                    continue;
                }

                let rel_path = entry.path.as_str().to_string();
                let hash_bytes = backend.compute_blake3(&entry.path).await?;
                let blake3_hex = hex::encode(hash_bytes);
                let raw_size = entry.metadata.size_bytes;
                let size_bytes_i64 = i64::try_from(raw_size).unwrap_or(i64::MAX);
                let mtime_i64 = entry
                    .metadata
                    .modified_at_utc_ms
                    .and_then(|ms| i64::try_from(ms).ok())
                    .unwrap_or_else(|| i64::try_from(Self::now_ms()).unwrap_or(i64::MAX));
                let now_i64 = i64::try_from(Self::now_ms()).unwrap_or(i64::MAX);

                // Deterministic logical_file_id decoupled from content hash (preserved across edits!)
                let logical_key = format!("{library_id}:{rel_path}");
                let logical_file_id = format!(
                    "lf_{}",
                    &hex::encode(blake3::hash(logical_key.as_bytes()).as_bytes())[..24]
                );
                let replica_key = format!("{source_id}:{rel_path}");
                let replica_id = format!(
                    "rep_{}",
                    &hex::encode(blake3::hash(replica_key.as_bytes()).as_bytes())[..24]
                );

                let existing = self.repo.get_logical_file(&logical_file_id).await?;
                let (op, base_clock) = match existing {
                    Some(ref cur) => (MetadataEventOp::Update, cur.version_clock),
                    None => (MetadataEventOp::Create, 0),
                };

                let hlc = self.next_hlc();
                let evt = SignedMetadataEvent::build_signed(
                    &self.keypair,
                    &self.node_id,
                    hlc,
                    &logical_file_id,
                    op,
                    MetadataEventPayload {
                        library_id: library_id.to_string(),
                        logical_path: rel_path.clone(),
                        mime_type: guess_mime_type(&entry.name),
                        base_version_clock: base_clock,
                        blake3_hash: Some(blake3_hex.clone()),
                        size_bytes: Some(size_bytes_i64),
                    },
                )?;
                let outcome = self.reconciler.apply_signed_event(&evt).await?;
                if matches!(
                    outcome,
                    ReconcileOutcome::Applied | ReconcileOutcome::ConflictPreserved { .. }
                ) {
                    events_emitted += 1;
                }

                self.repo
                    .upsert_physical_replica(&PhysicalReplicaRecord {
                        replica_id,
                        logical_file_id,
                        source_id: source_id.to_string(),
                        relative_path: rel_path,
                        size_bytes: size_bytes_i64,
                        blake3_hash: blake3_hex,
                        mtime_ms: mtime_i64,
                        availability: "Online".to_string(),
                        last_verified_ms: now_i64,
                    })
                    .await?;

                files_indexed += 1;
                bytes_indexed = bytes_indexed.saturating_add(raw_size);
            }
        }

        Ok(IndexRootReport {
            source_id: source_id.to_string(),
            files_indexed,
            bytes_indexed,
            events_emitted,
        })
    }

    /// Updates availability (`Online` / `Offline`) for all physical replicas on `source_id`
    /// when a removable drive or network share unmounts or reconnects.
    ///
    /// # Errors
    /// Returns [`UMHError`] on SQLite failure.
    pub async fn sync_source_availability(
        &self,
        source_id: &str,
        online: bool,
    ) -> Result<u64, UMHError> {
        let status = if online { "Online" } else { "Offline" };
        self.repo
            .set_source_replicas_availability(source_id, status)
            .await
    }
}
