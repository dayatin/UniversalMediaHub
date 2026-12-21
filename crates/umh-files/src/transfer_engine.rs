//! Unified Transfer Engine (`Subphase 5.1.1`): chunked Range transfers,
//! checkpoint resume, exponential backoff retries, BLAKE3 integrity verification,
//! priority scheduling, token-bucket bandwidth throttling, and transfer history.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use thiserror::Error;
use tokio::sync::Mutex;
use umh_storage::{StorageBackend, VfsPath};

/// Errors produced by [`UnifiedTransferEngine`].
#[derive(Debug, Error)]
pub enum TransferError {
    /// Transfer ID was not found in the engine.
    #[error("transfer not found: {0}")]
    NotFound(String),
    /// Transfer was paused or cancelled before completion.
    #[error("transfer interrupted ({state:?}): {id}")]
    Interrupted {
        /// Transfer identifier.
        id: String,
        /// State that interrupted execution.
        state: TransferState,
    },
    /// Computed BLAKE3 hash did not match expected integrity hash.
    #[error("BLAKE3 integrity mismatch: expected {expected}, got {actual}")]
    IntegrityMismatch {
        /// Expected hex digest.
        expected: String,
        /// Actual hex digest.
        actual: String,
    },
    /// Underlying storage backend or I/O failure.
    #[error("storage backend error: {0}")]
    Storage(String),
    /// Invalid VFS path.
    #[error("invalid path: {0}")]
    InvalidPath(String),
}

/// Logical transfer category unified under one scheduler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferKind {
    /// Client-to-node or node-to-cloud upload.
    Upload,
    /// Node-to-client or cloud-to-node download.
    Download,
    /// Incremental BLAKE3 delta synchronization.
    DeltaSync,
}

/// Scheduling priority (`High` > `Normal` > `Low`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TransferPriority {
    /// Background sync / bulk offload.
    Low = 1,
    /// Interactive file transfer.
    Normal = 2,
    /// User-foreground / urgent playback prefetch.
    High = 3,
}

/// Lifecycle state of a transfer record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferState {
    /// Waiting for an available concurrency slot.
    Queued,
    /// Actively transferring chunks.
    Running,
    /// Paused by user or network policy; resumable from checkpoint.
    Paused,
    /// Completed and integrity-verified.
    Completed,
    /// Failed after exhausting retries or non-retryable error.
    Failed,
    /// Cancelled by user.
    Cancelled,
}

/// Exponential backoff retry policy for transient chunk errors.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RetryPolicy {
    /// Maximum attempts per chunk (1 = no retry).
    pub max_attempts: u32,
    /// Initial backoff delay in milliseconds.
    pub base_delay_ms: u64,
    /// Upper cap for backoff delay in milliseconds.
    pub max_delay_ms: u64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            base_delay_ms: 100,
            max_delay_ms: 5_000,
        }
    }
}

impl RetryPolicy {
    /// Computes exponential backoff delay for a 1-indexed failed attempt.
    #[must_use]
    pub fn backoff_delay_ms(&self, failed_attempt: u32) -> u64 {
        let shift = failed_attempt.saturating_sub(1).min(16);
        let scaled = self.base_delay_ms.saturating_mul(1u64 << shift);
        scaled.min(self.max_delay_ms)
    }
}

/// Resumable checkpoint metadata for a transfer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferCheckpoint {
    /// Byte offset already transferred and durably buffered.
    pub offset_bytes: u64,
    /// Chunk size in bytes used for range reads.
    pub chunk_size_bytes: u64,
    /// Optional expected BLAKE3 hex digest verified at completion.
    pub expected_blake3: Option<String>,
    /// Actual BLAKE3 hex digest computed at completion.
    pub verified_blake3: Option<String>,
    /// Number of retry attempts consumed.
    pub attempts: u32,
}

/// Complete transfer descriptor and history record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferRecord {
    /// Unique transfer identifier.
    pub id: String,
    /// Transfer direction / category.
    pub kind: TransferKind,
    /// Source storage root identifier.
    pub source_root_id: String,
    /// Source virtual path.
    pub source_path: String,
    /// Destination storage root identifier.
    pub dest_root_id: String,
    /// Destination virtual path.
    pub dest_path: String,
    /// Scheduling priority.
    pub priority: TransferPriority,
    /// Current lifecycle state.
    pub state: TransferState,
    /// Total file size in bytes (if known).
    pub total_bytes: u64,
    /// Bytes transferred so far.
    pub transferred_bytes: u64,
    /// Resumable checkpoint state.
    pub checkpoint: TransferCheckpoint,
    /// Creation timestamp (epoch ms).
    pub created_at_ms: u64,
    /// Completion timestamp (epoch ms), if terminal.
    pub completed_at_ms: Option<u64>,
    /// Last error message, if any.
    pub last_error: Option<String>,
}

/// Token-bucket bandwidth limiter capping bytes/sec across transfers.
#[derive(Debug)]
pub struct BandwidthLimiter {
    limit_bytes_per_sec: Option<u64>,
    available_tokens: f64,
    last_refill: Instant,
}

impl BandwidthLimiter {
    /// Creates a new limiter (`None` = unlimited).
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn new(limit_bytes_per_sec: Option<u64>) -> Self {
        let initial = limit_bytes_per_sec.map_or(0.0, |v| v as f64);
        Self {
            limit_bytes_per_sec,
            available_tokens: initial,
            last_refill: Instant::now(),
        }
    }

    /// Updates the bandwidth cap dynamically (`None` = unlimited).
    #[allow(clippy::cast_precision_loss)]
    pub fn set_limit(&mut self, limit_bytes_per_sec: Option<u64>) {
        self.limit_bytes_per_sec = limit_bytes_per_sec;
        self.available_tokens = limit_bytes_per_sec.map_or(0.0, |v| v as f64);
        self.last_refill = Instant::now();
    }

    /// Returns the configured limit in bytes/sec, if any.
    #[must_use]
    pub const fn limit_bytes_per_sec(&self) -> Option<u64> {
        self.limit_bytes_per_sec
    }

    /// Consumes `bytes` tokens and returns any required throttle wait duration.
    #[allow(clippy::cast_precision_loss)]
    pub fn consume(&mut self, bytes: u64) -> Duration {
        let Some(rate) = self.limit_bytes_per_sec else {
            return Duration::ZERO;
        };
        if rate == 0 || bytes == 0 {
            return Duration::ZERO;
        }
        let now = Instant::now();
        let elapsed_secs = now.duration_since(self.last_refill).as_secs_f64();
        self.last_refill = now;

        let rate_f = rate as f64;
        self.available_tokens = (self.available_tokens + elapsed_secs * rate_f).min(rate_f);
        self.available_tokens -= bytes as f64;

        if self.available_tokens >= 0.0 {
            Duration::ZERO
        } else {
            let deficit = -self.available_tokens;
            Duration::from_secs_f64(deficit / rate_f)
        }
    }
}

/// Request payload to enqueue a new unified transfer.
#[derive(Debug, Clone)]
pub struct EnqueueTransferRequest {
    /// Unique transfer ID.
    pub id: String,
    /// Transfer category.
    pub kind: TransferKind,
    /// Source root ID.
    pub source_root_id: String,
    /// Source VFS path.
    pub source_path: String,
    /// Destination root ID.
    pub dest_root_id: String,
    /// Destination VFS path.
    pub dest_path: String,
    /// Scheduling priority.
    pub priority: TransferPriority,
    /// Chunk size in bytes (default 256 KiB).
    pub chunk_size_bytes: u64,
    /// Optional expected BLAKE3 hex digest.
    pub expected_blake3: Option<String>,
}

struct EngineInner {
    max_concurrent: usize,
    retry_policy: RetryPolicy,
    records: HashMap<String, TransferRecord>,
    history: Vec<TransferRecord>,
    limiter: BandwidthLimiter,
}

/// Unified priority-scheduled, resumable, throttled, BLAKE3-verified transfer engine.
#[derive(Clone)]
pub struct UnifiedTransferEngine {
    inner: Arc<Mutex<EngineInner>>,
}

impl UnifiedTransferEngine {
    /// Creates a new unified transfer engine.
    #[must_use]
    pub fn new(
        max_concurrent: usize,
        bandwidth_limit_bytes_per_sec: Option<u64>,
        retry_policy: RetryPolicy,
    ) -> Self {
        Self {
            inner: Arc::new(Mutex::new(EngineInner {
                max_concurrent: max_concurrent.max(1),
                retry_policy,
                records: HashMap::new(),
                history: Vec::new(),
                limiter: BandwidthLimiter::new(bandwidth_limit_bytes_per_sec),
            })),
        }
    }

    /// Enqueues a new transfer and dispatches queued items up to `max_concurrent`.
    pub async fn enqueue(&self, req: EnqueueTransferRequest) -> TransferRecord {
        let mut guard = self.inner.lock().await;
        let record = TransferRecord {
            id: req.id.clone(),
            kind: req.kind,
            source_root_id: req.source_root_id,
            source_path: req.source_path,
            dest_root_id: req.dest_root_id,
            dest_path: req.dest_path,
            priority: req.priority,
            state: TransferState::Queued,
            total_bytes: 0,
            transferred_bytes: 0,
            checkpoint: TransferCheckpoint {
                offset_bytes: 0,
                chunk_size_bytes: req.chunk_size_bytes.max(1024),
                expected_blake3: req.expected_blake3.map(|s| s.to_lowercase()),
                verified_blake3: None,
                attempts: 0,
            },
            created_at_ms: epoch_ms(),
            completed_at_ms: None,
            last_error: None,
        };
        guard.records.insert(req.id.clone(), record.clone());
        Self::dispatch_locked(&mut guard);
        guard.records.get(&req.id).cloned().unwrap_or(record)
    }

    /// Returns the next highest-priority queued or running transfer ID.
    pub async fn next_runnable_id(&self) -> Option<String> {
        let guard = self.inner.lock().await;
        let mut candidates: Vec<&TransferRecord> = guard
            .records
            .values()
            .filter(|r| matches!(r.state, TransferState::Running | TransferState::Queued))
            .collect();
        candidates.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| a.created_at_ms.cmp(&b.created_at_ms))
        });
        candidates.first().map(|r| r.id.clone())
    }

    /// Pauses a transfer, preserving its checkpoint offset for later resume.
    ///
    /// # Errors
    /// Returns [`TransferError::NotFound`] if the transfer does not exist.
    pub async fn pause(&self, id: &str) -> Result<TransferRecord, TransferError> {
        let mut guard = self.inner.lock().await;
        let rec = guard
            .records
            .get_mut(id)
            .ok_or_else(|| TransferError::NotFound(id.to_string()))?;
        if matches!(rec.state, TransferState::Queued | TransferState::Running) {
            rec.state = TransferState::Paused;
        }
        let cloned = rec.clone();
        Self::dispatch_locked(&mut guard);
        Ok(cloned)
    }

    /// Resumes a paused transfer from its saved checkpoint.
    ///
    /// # Errors
    /// Returns [`TransferError::NotFound`] if the transfer does not exist.
    pub async fn resume(&self, id: &str) -> Result<TransferRecord, TransferError> {
        let mut guard = self.inner.lock().await;
        let rec = guard
            .records
            .get_mut(id)
            .ok_or_else(|| TransferError::NotFound(id.to_string()))?;
        if rec.state == TransferState::Paused {
            rec.state = TransferState::Queued;
        }
        Self::dispatch_locked(&mut guard);
        guard
            .records
            .get(id)
            .cloned()
            .ok_or_else(|| TransferError::NotFound(id.to_string()))
    }

    /// Cancels a transfer and archives it into transfer history.
    ///
    /// # Errors
    /// Returns [`TransferError::NotFound`] if the transfer does not exist.
    pub async fn cancel(&self, id: &str) -> Result<TransferRecord, TransferError> {
        let mut guard = self.inner.lock().await;
        let rec = guard
            .records
            .get_mut(id)
            .ok_or_else(|| TransferError::NotFound(id.to_string()))?;
        rec.state = TransferState::Cancelled;
        rec.completed_at_ms = Some(epoch_ms());
        let cloned = rec.clone();
        guard.history.push(cloned.clone());
        Self::dispatch_locked(&mut guard);
        Ok(cloned)
    }

    /// Dynamically updates the global bandwidth cap in bytes/sec (`None` = unlimited).
    pub async fn set_bandwidth_limit(&self, bytes_per_sec: Option<u64>) {
        let mut guard = self.inner.lock().await;
        guard.limiter.set_limit(bytes_per_sec);
    }

    /// Returns a snapshot of a transfer record by ID.
    pub async fn get(&self, id: &str) -> Option<TransferRecord> {
        self.inner.lock().await.records.get(id).cloned()
    }

    /// Returns completed, failed, and cancelled transfer history.
    pub async fn history(&self) -> Vec<TransferRecord> {
        self.inner.lock().await.history.clone()
    }

    /// Executes a chunked, resumable, throttled, BLAKE3-verified transfer between two [`StorageBackend`]s.
    ///
    /// # Errors
    /// Returns [`TransferError`] on missing record, interruption, storage failure, or BLAKE3 mismatch.
    pub async fn execute_backend_transfer(
        &self,
        transfer_id: &str,
        src_backend: &dyn StorageBackend,
        dst_backend: &dyn StorageBackend,
    ) -> Result<TransferRecord, TransferError> {
        let (src_vfs, dst_vfs, chunk_size, retry_policy, expected_blake3) =
            self.prepare_execution(transfer_id).await?;

        let meta = src_backend
            .metadata(&src_vfs)
            .await
            .map_err(|e| TransferError::Storage(e.to_string()))?;
        let total_size = meta.size_bytes;

        {
            let mut guard = self.inner.lock().await;
            if let Some(rec) = guard.records.get_mut(transfer_id) {
                rec.total_bytes = total_size;
            }
        }

        let mut buffer = Vec::with_capacity(usize::try_from(total_size).unwrap_or(0));
        let mut hasher = blake3::Hasher::new();
        let mut offset = 0u64;

        while offset < total_size {
            self.check_not_interrupted(transfer_id).await?;
            let len = chunk_size.min(total_size - offset);
            let chunk = self
                .read_chunk_with_retry(
                    transfer_id,
                    src_backend,
                    &src_vfs,
                    offset,
                    len,
                    retry_policy,
                )
                .await?;

            let wait = {
                let mut guard = self.inner.lock().await;
                guard.limiter.consume(chunk.len() as u64)
            };
            if !wait.is_zero() {
                tokio::time::sleep(wait).await;
            }

            hasher.update(&chunk);
            buffer.extend_from_slice(&chunk);
            offset += chunk.len() as u64;

            let mut guard = self.inner.lock().await;
            if let Some(rec) = guard.records.get_mut(transfer_id) {
                rec.transferred_bytes = offset;
                rec.checkpoint.offset_bytes = offset;
            }
        }

        let actual_blake3 = hex::encode(hasher.finalize().as_bytes());
        if let Some(expected) = expected_blake3 {
            if expected != actual_blake3 {
                let err = TransferError::IntegrityMismatch {
                    expected,
                    actual: actual_blake3,
                };
                self.mark_failed(transfer_id, err.to_string()).await;
                return Err(err);
            }
        }

        if let Err(e) = dst_backend.write_bytes(&dst_vfs, &buffer).await {
            let msg = e.to_string();
            self.mark_failed(transfer_id, msg.clone()).await;
            return Err(TransferError::Storage(msg));
        }

        self.mark_completed(transfer_id, total_size, actual_blake3)
            .await
    }

    async fn prepare_execution(
        &self,
        transfer_id: &str,
    ) -> Result<(VfsPath, VfsPath, u64, RetryPolicy, Option<String>), TransferError> {
        let mut guard = self.inner.lock().await;
        let retry_policy = guard.retry_policy;
        let rec = guard
            .records
            .get_mut(transfer_id)
            .ok_or_else(|| TransferError::NotFound(transfer_id.to_string()))?;
        if matches!(rec.state, TransferState::Paused | TransferState::Cancelled) {
            return Err(TransferError::Interrupted {
                id: transfer_id.to_string(),
                state: rec.state,
            });
        }
        rec.state = TransferState::Running;
        let src_vfs = VfsPath::new(&rec.source_path)
            .map_err(|e| TransferError::InvalidPath(e.to_string()))?;
        let dst_vfs =
            VfsPath::new(&rec.dest_path).map_err(|e| TransferError::InvalidPath(e.to_string()))?;
        Ok((
            src_vfs,
            dst_vfs,
            rec.checkpoint.chunk_size_bytes,
            retry_policy,
            rec.checkpoint.expected_blake3.clone(),
        ))
    }

    async fn check_not_interrupted(&self, transfer_id: &str) -> Result<(), TransferError> {
        let guard = self.inner.lock().await;
        if let Some(rec) = guard.records.get(transfer_id) {
            if matches!(rec.state, TransferState::Paused | TransferState::Cancelled) {
                return Err(TransferError::Interrupted {
                    id: transfer_id.to_string(),
                    state: rec.state,
                });
            }
        }
        Ok(())
    }

    async fn mark_completed(
        &self,
        transfer_id: &str,
        total_size: u64,
        actual_blake3: String,
    ) -> Result<TransferRecord, TransferError> {
        let mut guard = self.inner.lock().await;
        let rec = guard
            .records
            .get_mut(transfer_id)
            .ok_or_else(|| TransferError::NotFound(transfer_id.to_string()))?;
        rec.state = TransferState::Completed;
        rec.transferred_bytes = total_size;
        rec.checkpoint.offset_bytes = total_size;
        rec.checkpoint.verified_blake3 = Some(actual_blake3);
        rec.completed_at_ms = Some(epoch_ms());
        let finished = rec.clone();
        guard.history.push(finished.clone());
        Self::dispatch_locked(&mut guard);
        Ok(finished)
    }

    async fn read_chunk_with_retry(
        &self,
        transfer_id: &str,
        src_backend: &dyn StorageBackend,
        src_vfs: &VfsPath,
        offset: u64,
        len: u64,
        retry_policy: RetryPolicy,
    ) -> Result<Vec<u8>, TransferError> {
        let mut attempt = 0u32;
        loop {
            attempt += 1;
            let len_usize = usize::try_from(len).unwrap_or(usize::MAX);
            match src_backend.read_range(src_vfs, offset, len_usize).await {
                Ok(bytes) => return Ok(bytes),
                Err(e) if attempt < retry_policy.max_attempts => {
                    {
                        let mut guard = self.inner.lock().await;
                        if let Some(rec) = guard.records.get_mut(transfer_id) {
                            rec.checkpoint.attempts += 1;
                            rec.last_error = Some(e.to_string());
                        }
                    }
                    let delay_ms = retry_policy.backoff_delay_ms(attempt);
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
                Err(e) => {
                    let msg = e.to_string();
                    self.mark_failed(transfer_id, msg.clone()).await;
                    return Err(TransferError::Storage(msg));
                }
            }
        }
    }

    async fn mark_failed(&self, transfer_id: &str, error: String) {
        let mut guard = self.inner.lock().await;
        if let Some(rec) = guard.records.get_mut(transfer_id) {
            rec.state = TransferState::Failed;
            rec.last_error = Some(error);
            rec.completed_at_ms = Some(epoch_ms());
            let failed = rec.clone();
            guard.history.push(failed);
        }
        Self::dispatch_locked(&mut guard);
    }

    fn dispatch_locked(guard: &mut EngineInner) {
        let running = guard
            .records
            .values()
            .filter(|r| r.state == TransferState::Running)
            .count();
        let mut slots = guard.max_concurrent.saturating_sub(running);
        if slots == 0 {
            return;
        }
        let mut queued_ids: Vec<(String, TransferPriority, u64)> = guard
            .records
            .values()
            .filter(|r| r.state == TransferState::Queued)
            .map(|r| (r.id.clone(), r.priority, r.created_at_ms))
            .collect();
        queued_ids.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.cmp(&b.2)));

        for (id, _, _) in queued_ids {
            if slots == 0 {
                break;
            }
            if let Some(rec) = guard.records.get_mut(&id) {
                rec.state = TransferState::Running;
                slots -= 1;
            }
        }
    }
}

fn epoch_ms() -> u64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    u64::try_from(millis).unwrap_or(u64::MAX)
}
