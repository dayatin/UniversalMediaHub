//! Ed25519-signed distributed `MetadataEvent` reconciliation engine (`Subphase 3.1.3`, `FR-META-002`, `FR-META-003`, `GAP-05`).
//!
//! Guarantees:
//! - Every metadata mutation is signed with the originating node's Ed25519 keypair and verified before persistence.
//! - Offline partitioned nodes reconcile deterministically using Hybrid Logical Clocks (`HlcTimestamp`).
//! - Deletions propagate via signed tombstones (`is_tombstone = 1`).
//! - Concurrent offline edits to the same `logical_file_id` never silently overwrite data; the losing
//!   branch is preserved as an inspectable `.umh-conflict-<node>-<ts>` logical file.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use umh_core::error::UMHError;
use umh_crypto::identity::DeviceIdentityKeypair;

use crate::mesh_metadata::{LogicalFileRecord, MeshMetadataRepository, PersistedMetadataEvent};

/// Lexicographically sortable Hybrid Logical Clock timestamp (`FR-META-002`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct HlcTimestamp {
    /// Wall-clock physical milliseconds (non-decreasing).
    pub physical_ms: u64,
    /// Logical tie-breaker counter within the same millisecond.
    pub counter: u32,
    /// Originating storage node ID for deterministic total ordering.
    pub node_id: String,
}

impl HlcTimestamp {
    /// Creates the next local HLC timestamp given current wall time `now_ms` and optional `previous`.
    #[must_use]
    pub fn next_local(now_ms: u64, node_id: impl Into<String>, previous: Option<&Self>) -> Self {
        let nid = node_id.into();
        match previous {
            Some(prev) if now_ms <= prev.physical_ms => Self {
                physical_ms: prev.physical_ms,
                counter: prev.counter.saturating_add(1),
                node_id: nid,
            },
            _ => Self {
                physical_ms: now_ms,
                counter: 0,
                node_id: nid,
            },
        }
    }

    /// Merges a received remote HLC timestamp into the local clock.
    #[must_use]
    pub fn merge_remote(
        now_ms: u64,
        node_id: impl Into<String>,
        local: Option<&Self>,
        remote: &Self,
    ) -> Self {
        let nid = node_id.into();
        let local_phys = local.map_or(0, |l| l.physical_ms);
        let max_phys = now_ms.max(local_phys).max(remote.physical_ms);
        let counter = if max_phys == local_phys && max_phys == remote.physical_ms {
            local
                .map_or(0, |l| l.counter)
                .max(remote.counter)
                .saturating_add(1)
        } else if max_phys == local_phys {
            local.map_or(0, |l| l.counter).saturating_add(1)
        } else if max_phys == remote.physical_ms {
            remote.counter.saturating_add(1)
        } else {
            0
        };
        Self {
            physical_ms: max_phys,
            counter,
            node_id: nid,
        }
    }

    /// Formats this HLC into a fixed-width lexicographically sortable string for SQLite `ORDER BY`.
    #[must_use]
    pub fn to_lex_string(&self) -> String {
        format!(
            "{:016}-{:06}-{}",
            self.physical_ms, self.counter, self.node_id
        )
    }
}

/// Distributed metadata mutation operation kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetadataEventOp {
    /// Initial creation of a logical file.
    Create,
    /// Content or metadata update preserving `logical_file_id`.
    Update,
    /// Logical path rename/move preserving `logical_file_id`.
    Rename,
    /// Logical deletion propagated via signed tombstone.
    Delete,
    /// Preserved conflict copy materialized during reconciliation.
    ConflictCopy,
    /// Library/file ACL change.
    AclChange,
}

impl MetadataEventOp {
    /// Returns the SQLite `CHECK` constraint string value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "Create",
            Self::Update => "Update",
            Self::Rename => "Rename",
            Self::Delete => "Delete",
            Self::ConflictCopy => "ConflictCopy",
            Self::AclChange => "AclChange",
        }
    }
}

/// Typed mutation payload carried inside a [`SignedMetadataEvent`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetadataEventPayload {
    /// Owning logical library ID.
    pub library_id: String,
    /// Target logical path inside the library.
    pub logical_path: String,
    /// Optional MIME type.
    #[serde(default)]
    pub mime_type: Option<String>,
    /// Version clock observed by the writer before making this mutation (used to detect concurrent offline edits).
    pub base_version_clock: i64,
    /// Optional BLAKE3 content digest of the new version (integrity attribute, never sole identity).
    #[serde(default)]
    pub blake3_hash: Option<String>,
    /// Optional byte length of the new version.
    #[serde(default)]
    pub size_bytes: Option<i64>,
}

/// Ed25519-signed distributed metadata event exchanged between mesh nodes (`FR-META-002`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedMetadataEvent {
    /// Deterministic unique event ID (`evt_<blake3_prefix>`).
    pub event_id: String,
    /// Originating storage node ID.
    pub node_id: String,
    /// Signer Ed25519 public key in lowercase hex.
    pub signer_public_key_hex: String,
    /// Hybrid logical clock timestamp.
    pub hlc: HlcTimestamp,
    /// Target immutable `logical_file_id`.
    pub logical_file_id: String,
    /// Mutation operation.
    pub op: MetadataEventOp,
    /// Structured payload.
    pub payload: MetadataEventPayload,
    /// Hex-encoded Ed25519 signature over canonical event bytes.
    pub signature_hex: String,
}

impl SignedMetadataEvent {
    fn canonical_bytes(
        node_id: &str,
        hlc_lex: &str,
        logical_file_id: &str,
        op: MetadataEventOp,
        payload: &MetadataEventPayload,
    ) -> Result<Vec<u8>, UMHError> {
        serde_json::to_vec(&(
            "UMH_META_EVENT_V1",
            node_id,
            hlc_lex,
            logical_file_id,
            op.as_str(),
            payload,
        ))
        .map_err(|e| UMHError::Internal(format!("Failed serializing metadata event: {e}")))
    }

    /// Constructs and signs a [`SignedMetadataEvent`] using `signer`'s Ed25519 keypair.
    ///
    /// # Errors
    /// Returns [`UMHError::Internal`] if canonical serialization fails.
    pub fn build_signed(
        signer: &DeviceIdentityKeypair,
        node_id: impl Into<String>,
        hlc: HlcTimestamp,
        logical_file_id: impl Into<String>,
        op: MetadataEventOp,
        payload: MetadataEventPayload,
    ) -> Result<Self, UMHError> {
        let nid = node_id.into();
        let lfid = logical_file_id.into();
        let hlc_lex = hlc.to_lex_string();
        let canonical = Self::canonical_bytes(&nid, &hlc_lex, &lfid, op, &payload)?;
        let digest = blake3::hash(&canonical);
        let event_id = format!("evt_{}", &hex::encode(digest.as_bytes())[..24]);
        let sig = signer.sign(&canonical);

        Ok(Self {
            event_id,
            node_id: nid,
            signer_public_key_hex: hex::encode(signer.signing_public()),
            hlc,
            logical_file_id: lfid,
            op,
            payload,
            signature_hex: hex::encode(sig),
        })
    }

    /// Verifies the Ed25519 signature over canonical event bytes.
    ///
    /// # Errors
    /// Returns [`UMHError::PermissionDenied`] if the public key or signature is invalid or tampered.
    pub fn verify(&self) -> Result<(), UMHError> {
        let pk_bytes = hex::decode(self.signer_public_key_hex.trim()).map_err(|e| {
            UMHError::PermissionDenied {
                reason: format!("Invalid signer public key hex: {e}"),
            }
        })?;
        let pk: [u8; 32] = pk_bytes
            .try_into()
            .map_err(|_| UMHError::PermissionDenied {
                reason: "Signer public key must be 32 bytes".to_string(),
            })?;

        let sig_bytes =
            hex::decode(self.signature_hex.trim()).map_err(|e| UMHError::PermissionDenied {
                reason: format!("Invalid event signature hex: {e}"),
            })?;
        let sig: [u8; 64] = sig_bytes
            .try_into()
            .map_err(|_| UMHError::PermissionDenied {
                reason: "Ed25519 signature must be 64 bytes".to_string(),
            })?;

        let canonical = Self::canonical_bytes(
            &self.node_id,
            &self.hlc.to_lex_string(),
            &self.logical_file_id,
            self.op,
            &self.payload,
        )?;
        DeviceIdentityKeypair::verify(&pk, &canonical, &sig).map_err(|e| {
            UMHError::PermissionDenied {
                reason: format!("MetadataEvent Ed25519 verification failed: {e}"),
            }
        })
    }
}

/// Outcome of applying a single [`SignedMetadataEvent`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconcileOutcome {
    /// Event applied cleanly as a fast-forward mutation.
    Applied,
    /// Event was already persisted earlier (idempotent no-op).
    AlreadyApplied,
    /// Tombstone deletion applied and recorded.
    TombstoneApplied,
    /// Concurrent offline edit detected; losing branch preserved as a conflict copy.
    ConflictPreserved {
        /// Newly generated `logical_file_id` for the preserved conflict copy.
        conflict_file_id: String,
        /// Inspectable `.umh-conflict-...` logical path.
        conflict_path: String,
    },
}

/// Aggregate counters returned by [`MetadataReconciler::reconcile_batch`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BatchReconcileSummary {
    /// Fast-forward events applied.
    pub applied: usize,
    /// Duplicate events skipped idempotently.
    pub already_applied: usize,
    /// Concurrent edit conflicts preserved without data loss.
    pub conflicts_preserved: usize,
    /// Tombstone deletions applied.
    pub tombstones_applied: usize,
    /// Forged or tampered events rejected before touching SQLite.
    pub rejected_invalid_signatures: usize,
}

/// Deterministic offline-reconciliation engine backed by [`MeshMetadataRepository`].
#[derive(Debug, Clone)]
pub struct MetadataReconciler {
    repo: MeshMetadataRepository,
}

impl MetadataReconciler {
    /// Creates a new [`MetadataReconciler`].
    #[must_use]
    pub fn new(repo: MeshMetadataRepository) -> Self {
        Self { repo }
    }

    /// Formats a deterministic conflict copy path (`.umh-conflict-<node>-<ts>`).
    #[must_use]
    pub fn format_conflict_path(original_path: &str, node_id: &str, ts_ms: u64) -> String {
        let short_node: String = node_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(12)
            .collect();
        let node_tag = if short_node.is_empty() {
            "peer"
        } else {
            &short_node
        };
        if let Some(dot_idx) = original_path.rfind('.') {
            if original_path[dot_idx..].contains('/') {
                format!("{original_path}.umh-conflict-{node_tag}-{ts_ms}")
            } else {
                format!(
                    "{}.umh-conflict-{node_tag}-{ts_ms}{}",
                    &original_path[..dot_idx],
                    &original_path[dot_idx..]
                )
            }
        } else {
            format!("{original_path}.umh-conflict-{node_tag}-{ts_ms}")
        }
    }

    /// Verifies and applies a single [`SignedMetadataEvent`] to the local authoritative SQLite store.
    ///
    /// # Errors
    /// Returns [`UMHError::PermissionDenied`] on invalid signature or [`UMHError::StorageIo`] on DB error.
    pub async fn apply_signed_event(
        &self,
        event: &SignedMetadataEvent,
    ) -> Result<ReconcileOutcome, UMHError> {
        event.verify()?;

        let hlc_lex = event.hlc.to_lex_string();
        let payload_json = serde_json::to_string(&event.payload)
            .map_err(|e| UMHError::Internal(format!("Failed serializing event payload: {e}")))?;
        let now_ms = i64::try_from(event.hlc.physical_ms).unwrap_or(i64::MAX);

        let inserted = self
            .repo
            .append_metadata_event(&PersistedMetadataEvent {
                event_id: event.event_id.clone(),
                node_id: event.node_id.clone(),
                hlc_timestamp: hlc_lex.clone(),
                logical_file_id: event.logical_file_id.clone(),
                op: event.op.as_str().to_string(),
                payload_json,
                signature_hex: event.signature_hex.clone(),
                created_at_ms: now_ms,
            })
            .await?;

        if !inserted {
            return Ok(ReconcileOutcome::AlreadyApplied);
        }

        let existing = self.repo.get_logical_file(&event.logical_file_id).await?;

        match event.op {
            MetadataEventOp::Delete => {
                if existing.is_some() {
                    self.repo
                        .mark_logical_file_tombstone(&event.logical_file_id, &hlc_lex, now_ms)
                        .await?;
                } else {
                    self.repo
                        .upsert_logical_file(&LogicalFileRecord {
                            logical_file_id: event.logical_file_id.clone(),
                            library_id: event.payload.library_id.clone(),
                            logical_path: event.payload.logical_path.clone(),
                            mime_type: event.payload.mime_type.clone(),
                            version_clock: event.payload.base_version_clock.saturating_add(1),
                            hlc_timestamp: hlc_lex,
                            is_tombstone: true,
                            deleted_at_ms: Some(now_ms),
                            created_at_ms: now_ms,
                            updated_at_ms: now_ms,
                        })
                        .await?;
                }
                Ok(ReconcileOutcome::TombstoneApplied)
            }
            MetadataEventOp::Rename => {
                if let Some(mut cur) = existing {
                    cur.logical_path.clone_from(&event.payload.logical_path);
                    cur.version_clock = cur.version_clock.saturating_add(1);
                    cur.hlc_timestamp = hlc_lex;
                    cur.updated_at_ms = now_ms;
                    self.repo.upsert_logical_file(&cur).await?;
                }
                Ok(ReconcileOutcome::Applied)
            }
            MetadataEventOp::Create
            | MetadataEventOp::Update
            | MetadataEventOp::ConflictCopy
            | MetadataEventOp::AclChange => {
                if let Some(cur) = existing {
                    // Concurrent offline edit detection: writer mutated from an older version_clock
                    // than the already-applied local state. Preserve losing branch as a conflict copy!
                    if !cur.is_tombstone && event.payload.base_version_clock < cur.version_clock {
                        let conflict_file_id = format!("conflict_{}", event.event_id);
                        if hlc_lex > cur.hlc_timestamp {
                            // Incoming event wins primary logical_file_id; preserve displaced local copy.
                            let conflict_path = Self::format_conflict_path(
                                &cur.logical_path,
                                &event.node_id,
                                event.hlc.physical_ms,
                            );
                            self.repo
                                .upsert_logical_file(&LogicalFileRecord {
                                    logical_file_id: conflict_file_id.clone(),
                                    library_id: cur.library_id.clone(),
                                    logical_path: conflict_path.clone(),
                                    mime_type: cur.mime_type.clone(),
                                    version_clock: cur.version_clock,
                                    hlc_timestamp: cur.hlc_timestamp.clone(),
                                    is_tombstone: false,
                                    deleted_at_ms: None,
                                    created_at_ms: cur.created_at_ms,
                                    updated_at_ms: now_ms,
                                })
                                .await?;
                            self.repo
                                .upsert_logical_file(&LogicalFileRecord {
                                    logical_file_id: event.logical_file_id.clone(),
                                    library_id: event.payload.library_id.clone(),
                                    logical_path: event.payload.logical_path.clone(),
                                    mime_type: event.payload.mime_type.clone(),
                                    version_clock: cur.version_clock.saturating_add(1),
                                    hlc_timestamp: hlc_lex,
                                    is_tombstone: false,
                                    deleted_at_ms: None,
                                    created_at_ms: cur.created_at_ms,
                                    updated_at_ms: now_ms,
                                })
                                .await?;
                            return Ok(ReconcileOutcome::ConflictPreserved {
                                conflict_file_id,
                                conflict_path,
                            });
                        }

                        // Existing local version wins primary logical_file_id; preserve incoming edit as conflict copy.
                        let conflict_path = Self::format_conflict_path(
                            &event.payload.logical_path,
                            &event.node_id,
                            event.hlc.physical_ms,
                        );
                        self.repo
                            .upsert_logical_file(&LogicalFileRecord {
                                logical_file_id: conflict_file_id.clone(),
                                library_id: event.payload.library_id.clone(),
                                logical_path: conflict_path.clone(),
                                mime_type: event.payload.mime_type.clone(),
                                version_clock: 1,
                                hlc_timestamp: hlc_lex,
                                is_tombstone: false,
                                deleted_at_ms: None,
                                created_at_ms: now_ms,
                                updated_at_ms: now_ms,
                            })
                            .await?;
                        return Ok(ReconcileOutcome::ConflictPreserved {
                            conflict_file_id,
                            conflict_path,
                        });
                    }

                    // Causal fast-forward update
                    self.repo
                        .upsert_logical_file(&LogicalFileRecord {
                            logical_file_id: event.logical_file_id.clone(),
                            library_id: event.payload.library_id.clone(),
                            logical_path: event.payload.logical_path.clone(),
                            mime_type: event.payload.mime_type.clone().or(cur.mime_type),
                            version_clock: cur.version_clock.saturating_add(1),
                            hlc_timestamp: hlc_lex,
                            is_tombstone: false,
                            deleted_at_ms: None,
                            created_at_ms: cur.created_at_ms,
                            updated_at_ms: now_ms,
                        })
                        .await?;
                    Ok(ReconcileOutcome::Applied)
                } else {
                    self.repo
                        .upsert_logical_file(&LogicalFileRecord {
                            logical_file_id: event.logical_file_id.clone(),
                            library_id: event.payload.library_id.clone(),
                            logical_path: event.payload.logical_path.clone(),
                            mime_type: event.payload.mime_type.clone(),
                            version_clock: 1,
                            hlc_timestamp: hlc_lex,
                            is_tombstone: false,
                            deleted_at_ms: None,
                            created_at_ms: now_ms,
                            updated_at_ms: now_ms,
                        })
                        .await?;
                    Ok(ReconcileOutcome::Applied)
                }
            }
        }
    }

    /// Reconciles a batch of remote events in deterministic HLC order, rejecting invalid signatures
    /// without aborting valid events in the batch.
    ///
    /// # Errors
    /// Returns [`UMHError::StorageIo`] if SQLite persistence fails.
    pub async fn reconcile_batch(
        &self,
        events: &[SignedMetadataEvent],
    ) -> Result<BatchReconcileSummary, UMHError> {
        let mut sorted: Vec<&SignedMetadataEvent> = events.iter().collect();
        sorted.sort_by(|a, b| a.hlc.cmp(&b.hlc).then_with(|| a.event_id.cmp(&b.event_id)));

        let mut summary = BatchReconcileSummary::default();
        for evt in sorted {
            match self.apply_signed_event(evt).await {
                Ok(ReconcileOutcome::Applied) => summary.applied += 1,
                Ok(ReconcileOutcome::AlreadyApplied) => summary.already_applied += 1,
                Ok(ReconcileOutcome::TombstoneApplied) => summary.tombstones_applied += 1,
                Ok(ReconcileOutcome::ConflictPreserved { .. }) => {
                    summary.conflicts_preserved += 1;
                }
                Err(UMHError::PermissionDenied { .. }) => {
                    summary.rejected_invalid_signatures += 1;
                }
                Err(other) => return Err(other),
            }
        }
        Ok(summary)
    }
}
